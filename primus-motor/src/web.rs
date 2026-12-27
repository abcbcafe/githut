//! The bridge to the page: a plain C ABI over WebAssembly, no bindings generator.
//!
//! JavaScript calls `pm_step`, then `pm_snapshot`, then reads flat `f32` buffers straight out of
//! linear memory through `pm_ptr` / `pm_len`. The strides below are the whole contract; the
//! constants at the top of `web/app.js` mirror them.

use crate::context::Level;
use crate::mind::*;
use crate::world::*;
use std::cell::RefCell;

pub const AGENT: usize = 24;
pub const CELL: usize = 10;
pub const FIELD: usize = 20;

struct App {
    world: World,
    agents: Vec<f32>,
    cells: Vec<f32>,
    detail: Vec<f32>,
    fields: Vec<f32>,
    stats: Vec<f32>,
    levels: Vec<f32>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<R: Default>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| a.borrow_mut().as_mut().map(f).unwrap_or_default())
}

#[no_mangle]
pub extern "C" fn pm_new(seed: u32, founders: u32) {
    let world = World::new(seed as u64, founders as usize, Rules::default());
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            world,
            agents: vec![],
            cells: vec![],
            detail: vec![],
            fields: vec![],
            stats: vec![],
            levels: vec![],
        })
    });
}

#[no_mangle]
pub extern "C" fn pm_step() {
    with(|a| a.world.step())
}

/// 0 sunlight, 1 curiosity, 2 growth, 3 breeding.
#[no_mangle]
pub extern "C" fn pm_rule(which: u32, value: f32) {
    with(|a| {
        let r = &mut a.world.rules;
        match which {
            0 => r.sunlight = value.clamp(0.0, 4.0) as f64,
            1 => r.curiosity = value.clamp(0.0, 1.0) as f64,
            2 => r.growth = value > 0.5,
            _ => r.breeding = value > 0.5,
        }
    })
}

/// 0 scatter nutrient, 1 settle a naive spore, 2 a rival that acts by dice.
#[no_mangle]
pub extern "C" fn pm_touch(what: u32, x: f32, y: f32) {
    with(|a| {
        if what == 0 {
            a.world.drop_food(x as f64, y as f64, 5.0, 0.35);
        } else {
            a.world.spore();
            let s = a.world.agents.last_mut().unwrap();
            s.x = (x as f64).rem_euclid(W as f64);
            s.y = (y as f64).rem_euclid(H as f64);
            (s.px, s.py) = (s.x, s.y);
            s.dice = what == 2;
        }
    })
}

/// Flatten the world for drawing.
#[no_mangle]
pub extern "C" fn pm_snapshot() {
    with(|app| {
        let App { world: w, agents, cells, stats, .. } = app;
        agents.clear();
        cells.clear();
        let mut total = 0;
        for a in &w.agents {
            let start = (cells.len() / CELL) as f32;
            let m = &a.mind;
            let e = a.fraction();
            // How good each state looks from the present energy, against a typical state.
            let k = ((e * (KN - 1) as f64) as usize).clamp(1, KN - 1);
            let spread = (m.cells.iter().map(|c| (c.value[k] - m.vbar[k]).powi(2)).sum::<f64>() / m.cells.len().max(1) as f64).sqrt() + 0.5;
            let base = cells.len();
            for c in &m.cells {
                let good = ((m.vbar[k] - c.value[k]) / spread).tanh();
                cells.extend([c.x, c.y, c.px, c.py, 0.3, 0.0, good, 0.0].map(|v| v as f32));
                cells.extend([c.id as f32, (w.tick as f32 - c.born as f32).max(0.0)]);
            }
            for &(s, q) in &m.belief {
                cells[base + s * CELL + 5] = q as f32;
            }
            for (l, level) in m.levels.iter().enumerate().filter(|l| l.1.live) {
                for (i, c) in level.cells.iter().enumerate() {
                    let q = level.belief.get(i).copied().unwrap_or(0.0);
                    let r = 0.34 + 0.16 * (l + 1) as f64 + 0.05 * c.visits.sqrt().min(6.0);
                    cells.extend([c.x, c.y, c.px, c.py, r, q, 0.0, (l + 1) as f64].map(|v| v as f32));
                    cells.extend([c.id as f32, (w.tick as f32 - c.born as f32).max(0.0)]);
                }
            }
            total += a.size();
            let flags = (a.percept.grown > 0) as u32 + 2 * a.percept.stunted as u32 + 4 * (a.bitten > 0.0) as u32 + 8 * (a.fed > 0.0) as u32 + 16 * a.dice as u32;
            agents.extend([
                a.id as f32,
                a.x as f32,
                a.y as f32,
                a.heading as f32,
                a.px as f32,
                a.py as f32,
                a.ph as f32,
                a.radius() as f32,
                m.genome.hue as f32,
                e as f32,
                a.size() as f32,
                m.depth() as f32,
                a.surprise as f32,
                a.action as f32,
                start,
                (cells.len() / CELL) as f32 - start,
                flags as f32,
                a.generation as f32,
                a.lineage as f32,
                (w.tick - a.born) as f32,
                a.percept.free_energy as f32,
                a.parent as f32,
                m.cells.len() as f32,
                0.0,
            ]);
        }
        let n = w.agents.len().max(1) as f32;
        stats.clear();
        stats.extend([
            w.tick as f32,
            w.light() as f32,
            w.agents.len() as f32,
            total as f32,
            w.agents.iter().map(|a| a.size()).max().unwrap_or(0) as f32,
            w.agents.iter().map(|a| a.mind.depth()).max().unwrap_or(0) as f32,
            w.agents.iter().map(|a| a.surprise as f32).sum::<f32>() / n,
            w.tally.births as f32,
            w.tally.starved as f32,
            w.tally.eaten as f32,
            w.tally.record_size as f32,
            w.tally.record_depth as f32,
            w.agents.iter().map(|a| a.generation).max().unwrap_or(0) as f32,
            w.agents.iter().filter(|a| a.dice).count() as f32,
        ]);
    })
}

/// Lay one mind open. Returns 0 if the agent is gone.
#[no_mangle]
pub extern "C" fn pm_inspect(id: u32) -> u32 {
    with(|app| {
        let App { world: w, detail, fields, levels, .. } = app;
        let Some(a) = w.agents.iter().find(|a| a.id == id) else { return 0 };
        let m = &a.mind;
        let e = a.fraction();
        detail.clear();
        detail.extend([
            a.percept.free_energy as f32,
            a.percept.complexity as f32,
            -a.percept.accuracy as f32,
            a.percept.saved as f32,
            a.surprise as f32,
            e as f32,
            m.genome.setpoint as f32,
            m.levels.last().map_or(0.0, |l: &Level| l.lbf) as f32,
            m.levels.last().map_or(0, |l| l.cells.len()) as f32,
            a.peak as f32,
        ]);
        for p in &m.prospects {
            detail.extend([p.risk, p.salience, p.novelty, p.future, p.total, p.p].map(|v| v as f32));
        }
        detail.extend(a.sensed.map(|v| v as f32));

        levels.clear();
        levels.push(m.cells.len() as f32);
        levels.extend(m.levels.iter().filter(|l| l.live).map(|l| l.cells.len() as f32));

        // Receptive field of every level-0 cell, and the three transitions it expects most.
        fields.clear();
        for c in &m.cells {
            for d in 0..D {
                fields.push(c.centre(&m.prior, d) as f32);
            }
            let mut out: Vec<(usize, f64)> = Vec::new();
            for r in &c.rows {
                for x in &r.next {
                    match out.iter_mut().find(|o| o.0 == x.to) {
                        Some(o) => o.1 += x.n,
                        None => out.push((x.to, x.n)),
                    }
                }
            }
            let z: f64 = out.iter().map(|o| o.1).sum::<f64>().max(1e-9);
            out.sort_by(|a, b| b.1.total_cmp(&a.1));
            for k in 0..3 {
                let (to, n) = out.get(k).copied().unwrap_or((usize::MAX, 0.0));
                fields.push(if n > 0.0 { to as f32 } else { -1.0 });
                fields.push((n / z) as f32);
            }
            fields.push(c.visits as f32);
            while fields.len() % FIELD != 0 {
                fields.push(0.0);
            }
        }
        1
    })
}

/// 0 agents, 1 cells, 2 world statistics, 3 detail, 4 receptive fields, 5 cells per level,
/// 6 nutrient grid.
#[no_mangle]
pub extern "C" fn pm_ptr(which: u32) -> *const f32 {
    APP.with(|a| {
        let a = a.borrow();
        let Some(a) = a.as_ref() else { return std::ptr::null() };
        buffer(a, which).as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn pm_len(which: u32) -> usize {
    with(|a| buffer(a, which).len())
}

fn buffer(a: &App, which: u32) -> &[f32] {
    match which {
        0 => &a.agents,
        1 => &a.cells,
        2 => &a.stats,
        3 => &a.detail,
        4 => &a.fields,
        5 => &a.levels,
        _ => &a.world.food,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_keep_their_strides() {
        pm_new(1, 12);
        for _ in 0..150 {
            pm_step();
        }
        pm_snapshot();
        assert_eq!(pm_len(0) % AGENT, 0);
        assert_eq!(pm_len(1) % CELL, 0);
        assert!(pm_len(0) >= 6 * AGENT);
        let id = with(|a| a.world.agents[0].id);
        assert_eq!(pm_inspect(id), 1);
        assert_eq!(pm_len(3), 10 + U * 6 + D);
        assert_eq!(pm_len(4) % FIELD, 0);
        assert_eq!(pm_inspect(u32::MAX), 0);
        assert_eq!(pm_len(6), W * H);
    }
}
