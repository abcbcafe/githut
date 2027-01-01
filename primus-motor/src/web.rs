//! The bridge to the page: a plain C ABI over WebAssembly, no bindings generator.
//!
//! JavaScript calls `pm_step`, then `pm_snapshot`, then reads flat buffers straight out of linear
//! memory through `pm_ptr` / `pm_len` (32-bit floats) and `pm_ground` / `pm_water` / `pm_coat` (bytes,
//! four, four and one per spot, ready to be textures). The strides below are the whole contract; the
//! constants at the top of `web/app.js` mirror them.

use crate::context::Level;
use crate::genome::*;
use crate::mind::*;
use crate::place::*;
use crate::skin::{Skin, RIM};
use crate::world::*;
use std::cell::RefCell;

pub const AGENT: usize = 51;
pub const LIMB: usize = 6;
pub const CELL: usize = 10;
pub const SPECIES_ROW: usize = 20;
/// After the expected value of each sense: three transitions (cell, probability) and visits.
pub const FIELD_TAIL: usize = 7;

/// Genomes that evolved in long headless runs (`lab evolve`, then `lab ark`).
static ARK: &[u8] = include_bytes!("../assets/ark.bin");

#[derive(Default)]
struct Buffers {
    agents: Vec<f32>,
    cells: Vec<f32>,
    organs: Vec<f32>,
    limbs: Vec<f32>,
    species: Vec<f32>,
    detail: Vec<f32>,
    fields: Vec<f32>,
    genome: Vec<f32>,
    stats: Vec<f32>,
    levels: Vec<f32>,
    ground: Vec<u8>,
    water: Vec<u8>,
    skin: Skin,
    frame: Vec<f32>,
    /// Bites since the last snapshot but one, and since the last: who was hurt, and by whom.
    bites: Vec<f32>,
    bitten: Vec<f32>,
}

struct App {
    world: World,
    out: Buffers,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<R: Default>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| a.borrow_mut().as_mut().map(f).unwrap_or_default())
}

/// The genomes in a file written by the lab.
pub fn unpack(bytes: &[u8]) -> Vec<Genome> {
    let v: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let mut at = 0;
    std::iter::from_fn(|| {
        let (g, n) = Genome::decode(&v[at..])?;
        at += n;
        Some(g)
    })
    .collect()
}

/// `from` is what the world starts with: 0 the founders, 1 evolved genomes from the ark, 2 the
/// same with body plans drawn at random.
#[no_mangle]
pub extern "C" fn pm_new(seed: u32, founders: u32, from: u32) {
    let ark = if from > 0 { unpack(ARK) } else { Vec::new() };
    let mut world = World::new(seed as u64, if ark.is_empty() { founders as usize } else { 0 }, Rules::default());
    if !ark.is_empty() {
        for _ in 0..founders {
            let mut g = ark[world.rng.below(ark.len())].clone();
            if from == 2 {
                g = g.reshaped(&mut world.rng);
            }
            world.spore(g);
        }
        let kinds: Vec<_> = world.agents.iter().map(|a| a.mind.genome.clone()).collect();
        world.stock(&kinds);
    }
    APP.with(|a| *a.borrow_mut() = Some(App { world, out: Buffers::default() }));
}

/// Think ahead for so many minds; true when all have decided and the tick is ready to happen.
#[no_mangle]
pub extern "C" fn pm_think(minds: u32) -> bool {
    with(|a| a.world.think_some(minds as usize))
}

#[no_mangle]
pub extern "C" fn pm_step() {
    with(|a| {
        a.world.step();
        a.out.bitten.extend(a.world.bites.iter().flatten().map(|&id| id as f32));
    })
}

/// 0 sunlight, 1 curiosity, 2 growth, 3 breeding, 4 mutation, 5 how many this machine can carry.
#[no_mangle]
pub extern "C" fn pm_rule(which: u32, value: f32) {
    with(|a| {
        let r = &mut a.world.rules;
        match which {
            0 => r.sunlight = value.clamp(0.0, 4.0) as f64,
            1 => r.curiosity = value.clamp(0.0, 5.0) as f64,
            2 => r.growth = value > 0.5,
            3 => r.breeding = value > 0.5,
            4 => r.mutation = value.clamp(0.0, 5.0) as f64,
            _ => r.ceiling = value as usize,
        }
    })
}

/// 0 scatter food, 1 settle a spore of one of the first kinds, 2 one that acts by dice, 3 pile up rock,
/// 4 clear rock away, 5 open a vent.
#[no_mangle]
pub extern "C" fn pm_touch(what: u32, x: f32, y: f32) {
    with(|a| {
        let w = &mut a.world;
        let (x, y) = (wrap(x as f64, W), wrap(y as f64, H));
        match what {
            0 => w.place.drop_food(0, x, y, 5.0, 0.35),
            3 => w.place.build(x, y, 2.5, true),
            4 => w.place.build(x, y, 3.5, false),
            5 => w.place.vent_at(x, y),
            _ => {
                let g = if what == 2 { Genome::founder() } else { w.rules.founders[w.rng.below(w.rules.founders.len())].clone() };
                let s = w.spore(g);
                (s.x, s.y, s.px, s.py) = (x, y, x, y);
                s.ground = vec![idx(x as i64, y as i64) as u32];
                s.lack = if what == 2 { Lack::Choice } else { Lack::Nothing };
            }
        }
    })
}

/// Is there rock at this point?
#[no_mangle]
pub extern "C" fn pm_rock(x: f32, y: f32) -> u32 {
    with(|a| a.world.place.rock[idx(x.floor() as i64, y.floor() as i64)] as u32)
}

/// Flatten the world for drawing.
#[no_mangle]
pub extern "C" fn pm_snapshot() {
    with(|app| {
        let App { world: w, out } = app;
        let Buffers { agents, cells, organs, limbs, species, stats, ground, water, bites, bitten, .. } = out;
        let now = w.tick();
        bites.clear();
        bites.append(bitten);
        agents.clear();
        cells.clear();
        organs.clear();
        limbs.clear();
        let mut total = 0;
        for a in &w.agents {
            let start = (cells.len() / CELL) as f32;
            let m = &a.mind;
            let e = a.fraction();
            // How good each state looks from the present energy, against a typical state.
            let k = ((e * (KN - 1) as f64) as usize).clamp(1, KN - 1);
            let spread = (m.cells.iter().map(|c| (c.value[k] - m.vbar[k]).powi(2)).sum::<f32>() / m.cells.len().max(1) as f32).sqrt() + 0.5;
            let base = cells.len();
            for c in &m.cells {
                let good = ((m.vbar[k] - c.value[k]) / spread).tanh() as f64;
                cells.extend([c.x, c.y, c.px, c.py, 0.3, 0.0, good, 0.0].map(|v| v as f32));
                cells.extend([c.id as f32, (now as f32 - c.born as f32).max(0.0)]);
            }
            for &(s, q) in &m.belief {
                cells[base + s * CELL + 5] = q as f32;
            }
            for (l, level) in m.levels.iter().enumerate().filter(|l| l.1.live) {
                for (i, c) in level.cells.iter().enumerate() {
                    let q = level.belief.get(i).copied().unwrap_or(0.0);
                    let r = 0.34 + 0.16 * (l + 1) as f64 + 0.05 * c.visits.sqrt().min(6.0);
                    cells.extend([c.x, c.y, c.px, c.py, r, q, 0.0, (l + 1) as f64].map(|v| v as f32));
                    cells.extend([c.id as f32, (now as f32 - c.born as f32).max(0.0)]);
                }
            }
            total += a.size();
            let g = &m.genome;
            let first_organ = (organs.len() / 4) as f32;
            for s in &g.senses {
                organs.extend([s.kind as u8 as f32, s.angle as f32, s.tune as f32, s.reach as f32]);
            }
            // Pieces of limb: start, course, thickness at both ends.
            let first_limb = (limbs.len() / LIMB) as f32;
            let loose = g.t[LOOSE];
            for (l, w) in m.skeleton.lines.iter().zip(&m.skeleton.thick) {
                limbs.extend(l.iter().chain(w).map(|x| (loose * x) as f32));
            }
            // The mouth takes the colour of what the gut digests best.
            let best = g.enzymes.iter().max_by(|a, b| a.share.total_cmp(&b.share)).unwrap();
            let bite = g.acts.iter().map(|a| a.bite).fold(0.0, f64::max);
            let act = a.act();
            let flags = (a.percept.grown > 0) as u32 + 2 * a.percept.stunted as u32 + 4 * (a.bitten > 0.0) as u32 + 8 * (a.fed > 0.0) as u32 + 16 * (a.lack == Lack::Choice) as u32;
            agents.extend([
                a.id as f32,
                a.x as f32,
                a.y as f32,
                a.heading as f32,
                a.px as f32,
                a.py as f32,
                a.ph as f32,
                a.radius() as f32,
                g.t[FLESH] as f32,
                e as f32,
                a.size() as f32,
                m.depth() as f32,
                a.surprise as f32,
                a.action as f32,
                start,
                (cells.len() / CELL) as f32 - start,
                flags as f32,
                a.generation as f32,
                a.species as f32,
                (now - a.born) as f32,
                a.percept.free_energy as f32,
                a.parent as f32,
                m.cells.len() as f32,
                g.t[LEAF] as f32,
                g.t[SHELL] as f32,
                g.t[SPINE] as f32,
                bite.min(1.0) as f32 * (0.4 + 0.6 * g.t[JAW] as f32),
                best.at as f32,
                (act.go.abs() + 0.8 * act.turn.abs()) as f32,
                first_organ,
                g.senses.len() as f32,
                a.children as f32,
                m.form.reach as f32,
                m.form.slip as f32,
                g.t[ROOT] as f32,
                g.t[LOOSE] as f32,
                g.t[BANDS] as f32,
                g.t[DYE] as f32,
                a.tie.map_or(0.0, |t| t.0 as f32),
                a.tie.map_or(0.0, |t| t.1 as f32),
                g.shoots[0].fold.round() as f32,
                first_limb,
                m.skeleton.lines.len() as f32,
                // What it is trying to do with its mouth.
                act.feed as f32,
                act.bite as f32,
            ]);
            agents.extend(a.meals.map(|m| m as f32));
            agents.push(m.whim as f32);
        }

        species.clear();
        for s in w.species.iter() {
            let of = || w.agents.iter().filter(|a| a.species == s.id);
            let largest = of().max_by_key(|a| a.size()).map_or(0, |a| a.id);
            let meals: [f64; 5] = std::array::from_fn(|k| of().map(|a| a.meals[k]).sum());
            let all = meals.iter().sum::<f64>().max(1e-9);
            species.extend([s.id as f32, s.parent as f32, s.born as f32, s.seen as f32, s.count as f32, s.peak as f32, s.genome.t[FLESH] as f32, largest as f32]);
            species.extend(meals.map(|m| (m / all) as f32));
            // The body plan of its type specimen, in short.
            let (first, second) = (s.genome.shoots[0], s.genome.shoots.get(1));
            species.extend([first.fold.round(), first.girth, first.curl, s.genome.shoots.len() as f64, second.map_or(0.0, |s| s.fold.round()), s.genome.t[ROOT], s.genome.t[LEAF]].map(|x| x as f32));
        }

        let p = &w.place;
        let byte = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u8;
        ground.clear();
        water.clear();
        for i in 0..W * H {
            ground.extend([byte(p.food[0][i]), byte(0.8 * p.food[1][i]), byte(p.food[2][i]), byte(0.5 + 0.1 * p.wall[i])]);
        }
        for y in 0..H {
            for x in 0..W {
                let i = y * W + x;
                let f = p.flow[(y / 2) * CW + x / 2];
                water.extend([byte(p.depth[i]), byte(p.warmth[i]), byte(0.5 + 0.7 * f[0]), byte(0.5 + 0.7 * f[1])]);
            }
        }

        let n = w.agents.len().max(1) as f32;
        stats.clear();
        stats.extend([
            now as f32,
            p.season() as f32,
            w.agents.len() as f32,
            total as f32,
            w.agents.iter().map(|a| a.size()).max().unwrap_or(0) as f32,
            w.agents.iter().map(|a| a.mind.depth()).max().unwrap_or(0) as f32,
            w.agents.iter().map(|a| a.surprise as f32).sum::<f32>() / n,
            w.tally.births as f32,
            w.tally.starved as f32,
            w.tally.eaten as f32,
            w.species.iter().filter(|s| s.count > 0).count() as f32,
            w.agents.iter().map(|a| a.generation).max().unwrap_or(0) as f32,
            w.agents.iter().filter(|a| a.lack == Lack::Choice).count() as f32,
            w.agents.iter().map(|a| a.mind.genome.senses.len() as f32).sum::<f32>() / n,
        ]);
        stats.extend(p.locks.map(|l| l as f32));
        stats.push(w.agents.iter().map(|a| a.curious as f32).sum::<f32>() / n);
    })
}

/// Wrap a membrane around a body as it was at the last snapshot: buffer 10 gets its depth, 11 its
/// outline, 12 its size in points, where the first point is and the distance between them.
#[no_mangle]
pub extern "C" fn pm_skin(index: u32) -> u32 {
    with(|app| {
        let out = &mut app.out;
        let Some(a) = out.agents.chunks_exact(AGENT).nth(index as usize) else { return 0 };
        let (from, n, states, loose) = (a[14] as usize, a[15], a[22], a[35]);
        // Contexts are tissue too: a body that carries them is swollen.
        let flesh = 0.2 * (n / states.max(1.0)).sqrt().min(1.15) + 0.3 * (loose - 1.0) + 0.07 + 0.13 * a[24];
        let mut discs: Vec<_> = (out.cells.chunks_exact(CELL).skip(from).take(states as usize))
            .map(|c| [c[0], c[1], 0.3 * (0.35 + c[9] / 12.0).min(1.0) + flesh])
            .collect();
        if discs.is_empty() {
            discs.push([0.0, 0.0, 0.57]);
        }
        let rind = 0.17 + 0.13 * a[24];
        let cones: Vec<_> = (out.limbs.chunks_exact(LIMB).skip(a[41] as usize).take(a[42] as usize))
            .map(|l| [l[0], l[1], l[2], l[3], rind + 0.5 * l[4].min(0.9), rind + 0.5 * l[5].min(0.9)])
            .collect();
        out.skin = Skin::around(&discs, &cones);
        let s = &out.skin;
        out.frame = vec![s.wide as f32, s.high as f32, s.x0, s.y0, s.step, (s.rim.len() / RIM) as f32];
        1
    })
}

/// Lay one mind and its genome open. Returns 0 if the agent is gone.
#[no_mangle]
pub extern "C" fn pm_inspect(id: u32) -> u32 {
    with(|app| {
        let App { world: w, out } = app;
        let Buffers { detail, fields, levels, genome, .. } = out;
        let Some(a) = w.agents.iter().find(|a| a.id == id) else { return 0 };
        let m = &a.mind;
        *genome = m.genome.encode();
        genome.extend(a.meals.map(|m| m as f32));
        genome.extend(CHEM.map(|c| m.genome.digests(c) as f32));
        genome.extend([m.genome.digests(MEAT) as f32, m.genome.upkeep() as f32]);
        detail.clear();
        detail.extend([
            a.percept.free_energy as f32,
            a.percept.complexity as f32,
            -a.percept.accuracy as f32,
            a.percept.saved as f32,
            a.surprise as f32,
            a.fraction() as f32,
            m.genome.t[SETPOINT] as f32,
            m.levels.last().map_or(0.0, |l: &Level| l.lbf) as f32,
            m.levels.last().map_or(0, |l| l.cells.len()) as f32,
            a.peak as f32,
            a.deft as f32,
            w.place.coat(a.x, a.y) as f32,
            a.curious as f32,
        ]);
        for p in &m.prospects {
            detail.extend([p.risk, p.salience, p.novelty, p.future, p.total, p.p, p.sober].map(|v| v as f32));
        }

        levels.clear();
        levels.push(m.cells.len() as f32);
        levels.extend(m.levels.iter().filter(|l| l.live).map(|l| l.cells.len() as f32));

        // Receptive field of every level-0 cell, and the three transitions it expects most.
        fields.clear();
        for c in &m.cells {
            for d in 0..m.senses() {
                fields.push(c.centre(&m.prior, d) as f32);
            }
            let mut to: Vec<(usize, f64)> = Vec::new();
            for r in &c.rows {
                for x in &r.next {
                    match to.iter_mut().find(|o| o.0 == x.to) {
                        Some(o) => o.1 += x.n,
                        None => to.push((x.to, x.n)),
                    }
                }
            }
            let z: f64 = to.iter().map(|o| o.1).sum::<f64>().max(1e-9);
            to.sort_by(|a, b| b.1.total_cmp(&a.1));
            for k in 0..3 {
                let (to, n) = to.get(k).copied().unwrap_or((usize::MAX, 0.0));
                fields.push(if n > 0.0 { to as f32 } else { -1.0 });
                fields.push((n / z) as f32);
            }
            fields.push(c.visits as f32);
        }
        1
    })
}

/// 0 agents, 1 cells, 2 world statistics, 3 detail, 4 receptive fields, 5 cells per level,
/// 6 species, 7 genome of the inspected agent, 8 organs, 9 limbs, 10 to 12 the last skin, 13 bites.
#[no_mangle]
pub extern "C" fn pm_ptr(which: u32) -> *const f32 {
    APP.with(|a| {
        let a = a.borrow();
        let Some(a) = a.as_ref() else { return std::ptr::null() };
        buffer(&a.out, which).as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn pm_len(which: u32) -> usize {
    with(|a| buffer(&a.out, which).len())
}

/// Algae, detritus, mats, distance to rock.
#[no_mangle]
pub extern "C" fn pm_ground() -> *const u8 {
    APP.with(|a| a.borrow().as_ref().map_or(std::ptr::null(), |a| a.out.ground.as_ptr()))
}

/// Depth, warmth, current.
#[no_mangle]
pub extern "C" fn pm_water() -> *const u8 {
    APP.with(|a| a.borrow().as_ref().map_or(std::ptr::null(), |a| a.out.water.as_ptr()))
}

/// Which coat food wears where. It never changes; the grips that open them are the last of the world
/// statistics.
#[no_mangle]
pub extern "C" fn pm_coat() -> *const u8 {
    APP.with(|a| a.borrow().as_ref().map_or(std::ptr::null(), |a| a.world.place.coat.as_ptr()))
}

fn buffer(b: &Buffers, which: u32) -> &[f32] {
    match which {
        0 => &b.agents,
        1 => &b.cells,
        2 => &b.stats,
        3 => &b.detail,
        4 => &b.fields,
        5 => &b.levels,
        6 => &b.species,
        7 => &b.genome,
        8 => &b.organs,
        9 => &b.limbs,
        10 => &b.skin.depth,
        11 => &b.skin.rim,
        12 => &b.frame,
        _ => &b.bites,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_keep_their_strides() {
        pm_new(1, 20, 0);
        for what in 0..6 {
            pm_touch(what, 40.0 * what as f32, 30.0);
        }
        for _ in 0..150 {
            pm_step();
        }
        pm_snapshot();
        assert_eq!(pm_len(0) % AGENT, 0);
        assert_eq!(pm_len(1) % CELL, 0);
        assert_eq!(pm_len(6) % SPECIES_ROW, 0);
        assert_eq!(pm_len(9) % LIMB, 0);
        assert!(pm_len(0) >= 6 * AGENT);
        let (id, senses, acts, cells) = with(|a| {
            let a = &a.world.agents[0];
            (a.id, a.mind.senses(), a.mind.acts(), a.mind.cells.len())
        });
        assert_eq!(pm_inspect(id), 1);
        assert_eq!(pm_len(3), 13 + acts * 7);
        assert_eq!(pm_len(4), cells * (senses + FIELD_TAIL));
        assert_eq!(pm_inspect(u32::MAX), 0);
        // Every living body gets a skin that covers the middle of each of its cells.
        for i in 0..pm_len(0) / AGENT {
            assert_eq!(pm_skin(i as u32), 1);
            with(|a| {
                let (row, skin) = (&a.out.agents[i * AGENT..], &a.out.skin);
                assert_eq!(skin.depth.len(), (a.out.frame[0] * a.out.frame[1]) as usize);
                assert!(!skin.rim.is_empty() && skin.rim.len() % RIM == 0);
                for c in a.out.cells.chunks(CELL).skip(row[14] as usize).take(row[22] as usize) {
                    assert!(skin.at(c[0], c[1]) > 0.1, "a cell at depth {}", skin.at(c[0], c[1]));
                }
            });
        }
        assert_eq!(pm_skin(u32::MAX), 0);
        assert_eq!(with(|a| (a.out.ground.len(), a.out.water.len())), (4 * W * H, 4 * W * H));
    }

    #[test]
    fn the_page_hears_of_every_kill() {
        pm_new(7, 44, 1);
        let (mut eaten, mut named) = (0, 0);
        for _ in 0..900 {
            let before: Vec<u32> = with(|a| a.world.agents.iter().map(|a| a.id).collect());
            pm_step();
            pm_snapshot();
            with(|a| {
                let gone = |id: &&u32| !a.world.agents.iter().any(|b| b.id == **id);
                named += before.iter().filter(gone).filter(|&&id| a.out.bites.chunks(2).any(|b| b[0] == id as f32)).count();
                eaten = a.world.tally.eaten as usize;
            });
        }
        assert!(eaten > 10 && named == eaten, "{named} of {eaten}");
    }

    #[test]
    fn the_ark_holds_living_genomes() {
        let ark = unpack(ARK);
        assert!(ark.len() >= 20, "{} genomes", ark.len());
        for from in [1, 2] {
            pm_new(2, 40, from);
            for _ in 0..300 {
                pm_step();
            }
            assert!(with(|a| a.world.agents.len()) > 15);
        }
    }
}
