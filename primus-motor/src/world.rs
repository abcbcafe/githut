//! The plate the agents live on. It knows physics and metabolism and nothing about minds: agents
//! hand it an action, it hands them back sensations. Energy is conserved except for sunlight
//! coming in and metabolism going out.

use crate::math::Rng;
use crate::mind::*;

pub const W: usize = 192;
pub const H: usize = 120;
const DAY: f64 = 900.0;

/// Energy a cell is made of, and the part of it that comes back when it dies.
pub const CELL_COST: f64 = 0.15;
const CELL_YIELD: f64 = 0.1;
/// Energy per tick and unit of metabolic mass: what living costs, what a mouthful brings, and how
/// much harder each action is than existing. Chosen so that an agent acting at random starves.
const BURN: f64 = 0.006;
const BITE: f64 = 0.1;
const EFFORT: [f64; U] = [0.6, 1.4, 1.3, 1.3, 1.6, 3.5];
/// Storage a body has before it has any cells to speak of.
const YOLK: f64 = 12.0;

/// Knobs that belong to the experimenter, not to the agents.
#[derive(Clone)]
pub struct Rules {
    pub sunlight: f64,
    /// Weight of epistemic value. 1 is active inference; 0 removes curiosity.
    pub curiosity: f64,
    /// Whether models may add hidden states.
    pub growth: bool,
    pub breeding: bool,
    /// Bodies burn nothing and cannot starve (for measuring growth on its own).
    pub immortal: bool,
    /// Let a new spore drift in when fewer than this many agents are left.
    pub floor: usize,
    /// The priors every spore starts with.
    pub founder: Genome,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { sunlight: 1.0, curiosity: 1.0, growth: true, breeding: true, immortal: false, floor: 6, founder: Genome::founder(0.0) }
    }
}

pub struct Agent {
    pub id: u32,
    pub parent: u32,
    pub lineage: u32,
    pub generation: u32,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub px: f64,
    pub py: f64,
    pub ph: f64,
    pub energy: f64,
    pub born: u64,
    pub action: usize,
    pub rest_until: u64,
    /// Control condition: this agent and its offspring act by dice instead of inference.
    pub dice: bool,
    /// Yardstick: hard-coded forager that follows its nose and eats. No agent is ever born this way.
    pub oracle: bool,
    pub mind: Mind,
    pub percept: Percept,
    /// Slow average of free energy, in nats per tick.
    pub surprise: f64,
    pub sensed: Obs,
    /// Change of the energy fraction caused by the last action.
    flux: f64,
    /// Energy lost to another agent on the last tick, for drawing and for the ledger.
    pub bitten: f64,
    pub fed: f64,
    pub peak: usize,
}

impl Agent {
    pub fn size(&self) -> usize {
        self.mind.size()
    }
    pub fn capacity(&self) -> f64 {
        YOLK + self.size() as f64
    }
    /// Metabolic scaling: living mass to the power 3/4.
    fn mass(&self) -> f64 {
        self.capacity().powf(0.75)
    }
    pub fn fraction(&self) -> f64 {
        self.energy / self.capacity()
    }
    pub fn radius(&self) -> f64 {
        0.34 * (self.size() as f64).sqrt() + 0.35
    }
}

#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub births: u64,
    pub starved: u64,
    pub eaten: u64,
    pub sunlight: f64,
    pub burned: f64,
    pub record_size: usize,
    pub record_depth: usize,
}

pub struct World {
    pub rules: Rules,
    pub rng: Rng,
    pub tick: u64,
    pub food: Vec<f32>,
    pub smell: Vec<f32>,
    fertility: Vec<f32>,
    scratch: Vec<f32>,
    vents: Vec<(f64, f64, f64, f64, f64)>,
    pub agents: Vec<Agent>,
    pub next_id: u32,
    pub tally: Tally,
}

fn wrap(v: f64, n: usize) -> f64 {
    v.rem_euclid(n as f64)
}

/// Shortest signed difference on a ring.
fn ring(d: f64, n: usize) -> f64 {
    let n = n as f64;
    d - n * (d / n).round()
}

fn idx(x: i64, y: i64) -> usize {
    y.rem_euclid(H as i64) as usize * W + x.rem_euclid(W as i64) as usize
}

fn sample(f: &[f32], x: f64, y: f64) -> f64 {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (a, b) = (x - x0, y - y0);
    let (i, j) = (x0 as i64, y0 as i64);
    let g = |dx, dy| f[idx(i + dx, j + dy)] as f64;
    (g(0, 0) * (1.0 - a) + g(1, 0) * a) * (1.0 - b) + (g(0, 1) * (1.0 - a) + g(1, 1) * a) * b
}

/// Grid cells whose centres lie within `r` of a point.
fn disc(x: f64, y: f64, r: f64, mut f: impl FnMut(usize)) {
    let r = r.max(0.75);
    let (x0, x1) = ((x - r).floor() as i64, (x + r).ceil() as i64);
    let (y0, y1) = ((y - r).floor() as i64, (y + r).ceil() as i64);
    for j in y0..y1 {
        for i in x0..x1 {
            let (dx, dy) = (i as f64 + 0.5 - x, j as f64 + 0.5 - y);
            if dx * dx + dy * dy <= r * r {
                f(idx(i, j));
            }
        }
    }
}

impl World {
    pub fn new(seed: u64, founders: usize, rules: Rules) -> Self {
        let mut rng = Rng::new(seed);
        let vents = (0..7)
            .map(|_| (rng.f() * W as f64, rng.f() * H as f64, 8.0 + 6.0 * rng.f(), rng.f() * std::f64::consts::TAU, 0.004 + 0.008 * rng.f()))
            .collect();
        let mut w = World {
            rules,
            rng,
            tick: 0,
            food: vec![0.0; W * H],
            smell: vec![0.0; W * H],
            fertility: vec![0.0; W * H],
            scratch: vec![0.0; W * H],
            vents,
            agents: Vec::new(),
            next_id: 1,
            tally: Tally::default(),
        };
        w.fertilise();
        for i in 0..W * H {
            w.food[i] = 0.9 * w.fertility[i].min(1.0);
        }
        for _ in 0..400 {
            w.diffuse();
        }
        for _ in 0..founders {
            w.spore();
        }
        w
    }

    pub fn light(&self) -> f64 {
        0.5 - 0.5 * (std::f64::consts::TAU * self.tick as f64 / DAY).cos()
    }

    /// An organism that knows nothing: no cells until its first sensation.
    pub fn spore(&mut self) {
        let hue = self.rng.f();
        // Spores settle where something grows.
        let mut at = (0.0, 0.0);
        for _ in 0..40 {
            at = (self.rng.f() * W as f64, self.rng.f() * H as f64);
            if self.fertility[idx(at.0 as i64, at.1 as i64)] as f64 > 0.5 * self.rng.f() + 0.2 {
                break;
            }
        }
        let id = self.next_id;
        let genome = Genome { hue, ..self.rules.founder.clone() };
        let a = self.hatch(Mind::new(genome), at.0, at.1, 0.9 * YOLK, id, id, 0);
        self.agents.push(a);
    }

    #[allow(clippy::too_many_arguments)]
    fn hatch(&mut self, mind: Mind, x: f64, y: f64, energy: f64, parent: u32, lineage: u32, generation: u32) -> Agent {
        let id = self.next_id;
        self.next_id += 1;
        let heading = self.rng.f() * std::f64::consts::TAU;
        Agent {
            id,
            parent,
            lineage,
            generation,
            x,
            y,
            heading,
            px: x,
            py: y,
            ph: heading,
            energy,
            born: self.tick,
            action: REST,
            rest_until: self.tick + 400,
            dice: false,
            oracle: false,
            peak: mind.size(),
            mind,
            percept: Percept::default(),
            surprise: 0.0,
            sensed: [0.0; D],
            flux: 0.0,
            bitten: 0.0,
            fed: 0.0,
        }
    }

    pub fn drop_food(&mut self, x: f64, y: f64, r: f64, amount: f64) {
        let food = &mut self.food;
        disc(x, y, r, |i| food[i] = (food[i] + amount as f32).min(2.0));
    }

    /// Fertile vents wander, so no map of the world stays true for ever.
    fn fertilise(&mut self) {
        for v in self.vents.iter_mut() {
            v.3 += 0.25 * self.rng.normal();
            v.0 = wrap(v.0 + 20.0 * v.4 * v.3.cos(), W);
            v.1 = wrap(v.1 + 20.0 * v.4 * v.3.sin(), H);
        }
        for y in 0..H {
            for x in 0..W {
                let mut f = 0.0;
                for v in &self.vents {
                    let (dx, dy) = (ring(x as f64 - v.0, W), ring(y as f64 - v.1, H));
                    f += (-(dx * dx + dy * dy) / (2.0 * v.2 * v.2)).exp();
                }
                self.fertility[y * W + x] = f as f32;
            }
        }
    }

    fn regrow(&mut self) {
        // Nights are lean, not barren.
        let k = (0.0032 * self.rules.sunlight * (0.5 + self.light())) as f32;
        let mut sum = 0.0f64;
        for (f, g) in self.food.iter_mut().zip(&self.fertility) {
            let g = g.min(1.0);
            let d = k * g * (1.0 - *f / g.max(0.05)).max(0.0);
            *f += d;
            sum += d as f64;
        }
        self.tally.sunlight += sum;
    }

    /// Smell: nutrient that leaks into the medium, spreads and fades.
    fn diffuse(&mut self) {
        let s = &self.smell;
        let row = |y: usize| &s[y * W..(y + 1) * W];
        for (y, (out, food)) in self.scratch.chunks_exact_mut(W).zip(self.food.chunks_exact(W)).enumerate() {
            let (up, me, dn) = (row((y + H - 1) % H), row(y), row((y + 1) % H));
            for x in 0..W {
                let (l, r) = (if x == 0 { W - 1 } else { x - 1 }, if x == W - 1 { 0 } else { x + 1 });
                let spread = me[l] + me[r] + up[x] + dn[x] - 4.0 * me[x];
                out[x] = me[x] + 0.24 * spread + 0.003 * (food[x] - me[x]);
            }
        }
        std::mem::swap(&mut self.smell, &mut self.scratch);
    }

    /// What one agent can feel, all of it relative to its own body.
    fn sense(&mut self, i: usize) -> Obs {
        let mut o = [0.0; D];
        let a = &self.agents[i];
        let r = a.radius();
        let (mut sum, mut n) = (0.0, 0.0);
        let food = &self.food;
        disc(a.x, a.y, r, |k| {
            sum += food[k] as f64;
            n += 1.0;
        });
        // Felt intensity grows with the logarithm of density (Weber and Fechner).
        let density: f64 = sum / f64::max(n, 1.0);
        o[FOOD] = (1.0 + density / 0.05).ln() / 21f64.ln();

        let (c, s) = (a.heading.cos(), a.heading.sin());
        let q = r + 2.5;
        let front = sample(&self.smell, a.x + q * c, a.y + q * s);
        let back = sample(&self.smell, a.x - q * c, a.y - q * s);
        let left = sample(&self.smell, a.x - q * s, a.y + q * c);
        let right = sample(&self.smell, a.x + q * s, a.y - q * c);
        // Weber's law: differences are felt relative to the background.
        let weber = |p: f64, m: f64| (3.0 * (p - m) / (p + m + 0.004)).tanh();
        o[SMELL_AHEAD] = weber(front, back);
        o[SMELL_SIDE] = weber(left, right);

        o[SMELL] = (1.0 + sample(&self.smell, a.x, a.y) / 0.01).ln() / 101f64.ln();

        let mut near = (f64::INFINITY, 0.0, 0.0, 0.0);
        for (j, b) in self.agents.iter().enumerate() {
            if j != i {
                let (dx, dy) = (ring(b.x - a.x, W), ring(b.y - a.y, H));
                if dx.abs() < 24.0 + r && dy.abs() < 24.0 + r {
                    let gap = (dx * dx + dy * dy).sqrt() - r - b.radius();
                    if gap < near.0 {
                        near = (gap, dx, dy, b.radius());
                    }
                }
            }
        }
        let close = 1.0 - (near.0 / 7.0).clamp(0.0, 1.0);
        if close > 0.0 {
            let d = (near.1 * near.1 + near.2 * near.2).sqrt().max(1e-6);
            o[OTHER_AHEAD] = close * (near.1 * c + near.2 * s) / d;
            o[OTHER_SIDE] = close * (near.2 * c - near.1 * s) / d;
            o[OTHER_SIZE] = close * (near.3 / r).ln().tanh();
        }
        o[LIGHT] = self.light();
        o[GUT] = (a.flux / 0.02).tanh();
        for x in o.iter_mut() {
            *x += 0.03 * self.rng.normal();
        }
        o
    }

    pub fn step(&mut self) {
        self.tick += 1;
        if self.tick % 20 == 0 {
            self.fertilise();
        }
        self.regrow();
        self.diffuse();

        // 1. Everyone senses the same moment, then infers, grows and decides on its own.
        let sensed: Vec<Obs> = (0..self.agents.len()).map(|i| self.sense(i)).collect();
        let tick = self.tick as u32;
        for (a, o) in self.agents.iter_mut().zip(&sensed) {
            think(a, o, &self.rules, tick, &mut self.rng);
        }

        // 2. Actions meet the world.
        for i in 0..self.agents.len() {
            self.act(i);
        }
        self.jostle();

        // 3. Bodies settle their accounts.
        self.metabolise();
        for a in self.agents.iter_mut() {
            a.mind.settle_body();
            let size = a.size();
            a.peak = a.peak.max(size);
            self.tally.record_size = self.tally.record_size.max(size);
            self.tally.record_depth = self.tally.record_depth.max(a.mind.depth());
        }
        while self.agents.len() < self.rules.floor {
            self.spore();
        }
    }

    fn act(&mut self, i: usize) {
        let a = &mut self.agents[i];
        (a.px, a.py, a.ph) = (a.x, a.y, a.heading);
        a.fed = 0.0;
        let (turn, go) = match a.action {
            FORWARD => (0.0, 1.5),
            LEFT => (0.7, 0.7),
            RIGHT => (-0.7, 0.7),
            DASH => (0.0, 3.0),
            _ => (0.0, 0.0),
        };
        a.heading = wrap_angle(a.heading + turn);
        a.x = wrap(a.x + go * a.heading.cos(), W);
        a.y = wrap(a.y + go * a.heading.sin(), H);
        if a.action == FEED {
            self.feed(i);
        }
    }

    /// Eat what is underneath. If the ground is nearly bare and another body is right in front of
    /// the mouth, eat that instead.
    fn feed(&mut self, i: usize) {
        let a = &self.agents[i];
        let (x, y, r) = (a.x, a.y, a.radius());
        let want = (BITE * a.mass()).min(a.capacity() - a.energy).max(0.0);
        let (mut sum, food) = (0.0, &mut self.food);
        disc(x, y, r, |k| sum += food[k] as f64);
        let mut got = want.min(0.6 * sum);
        if got < 0.3 * want {
            let (mx, my) = (x + (r + 0.3) * a.heading.cos(), y + (r + 0.3) * a.heading.sin());
            let prey = (0..self.agents.len()).find(|&j| {
                let b = &self.agents[j];
                let (dx, dy) = (ring(b.x - mx, W), ring(b.y - my, H));
                j != i && (dx * dx + dy * dy).sqrt() < b.radius() + 0.3
            });
            if let Some(j) = prey {
                let b = &mut self.agents[j];
                let bite = want.min(b.energy);
                b.energy -= bite;
                b.bitten += bite;
                self.agents[i].energy += 0.7 * bite;
                self.agents[i].fed = 0.7 * bite;
                return;
            }
        }
        if sum > 1e-9 {
            let k = (1.0 - got / sum) as f32;
            disc(x, y, r, |c| food[c] *= k);
        } else {
            got = 0.0;
        }
        self.agents[i].energy += got;
        self.agents[i].fed = got;
    }

    /// Bodies are soft but they do not pass through each other.
    fn jostle(&mut self) {
        for i in 0..self.agents.len() {
            for j in i + 1..self.agents.len() {
                let (a, b) = (&self.agents[i], &self.agents[j]);
                let (dx, dy) = (ring(b.x - a.x, W), ring(b.y - a.y, H));
                let reach = a.radius() + b.radius();
                if dx.abs() < reach && dy.abs() < reach {
                    let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                    if d < reach {
                        let push = 0.35 * (reach - d) / d;
                        let (ma, mb) = (a.size() as f64, b.size() as f64);
                        let (ka, kb) = (mb / (ma + mb), ma / (ma + mb));
                        let a = &mut self.agents[i];
                        a.x = wrap(a.x - push * ka * dx, W);
                        a.y = wrap(a.y - push * ka * dy, H);
                        let b = &mut self.agents[j];
                        b.x = wrap(b.x + push * kb * dx, W);
                        b.y = wrap(b.y + push * kb * dy, H);
                    }
                }
            }
        }
    }

    fn metabolise(&mut self) {
        let mut children = Vec::new();
        for i in 0..self.agents.len() {
            let a = &mut self.agents[i];
            let effort = EFFORT[a.action];
            let burn = if self.rules.immortal { 0.0 } else { BURN * a.mass() * effort };
            a.energy -= burn;
            self.tally.burned += burn;
            // The consequence of the action, as the body feels it.
            a.flux = (a.fed - burn - a.bitten) / a.capacity();
            if self.rules.immortal {
                a.energy = a.energy.max(0.6 * a.capacity());
            }
            if a.fraction() < 0.08 && self.tick % 3 == 0 && 2 * a.size() > a.peak {
                a.mind.shed();
                a.energy += CELL_YIELD;
            }
            let ready = self.rules.breeding && a.fraction() > 0.85 && a.size() >= 24 && self.tick >= a.rest_until;
            if ready {
                if let Some(c) = self.reproduce(i) {
                    children.push(c);
                }
            }
        }
        self.agents.append(&mut children);

        // Death is running out of energy; the body returns to the plate.
        let mut dead = Vec::new();
        self.agents.retain_mut(|a| {
            let alive = a.energy > 0.0;
            if !alive {
                dead.push((a.x, a.y, a.radius(), CELL_YIELD * a.size() as f64, a.bitten > 0.0));
            }
            a.bitten = 0.0;
            alive
        });
        for (x, y, r, mass, eaten) in dead {
            let mut n = 0.0;
            disc(x, y, r + 0.5, |_| n += 1.0);
            self.drop_food(x, y, r + 0.5, mass / f64::max(n, 1.0));
            if eaten {
                self.tally.eaten += 1;
            } else {
                self.tally.starved += 1;
            }
        }
    }

    /// A body with energy to spare buds off a small copy of what it knows best.
    fn reproduce(&mut self, i: usize) -> Option<Agent> {
        let a = &self.agents[i];
        let keep = ((2.2 * (a.mind.cells.len() as f64).sqrt()) as usize).max(4);
        let energy = 0.6 * (YOLK + keep as f64);
        let cost = energy + CELL_COST * keep as f64;
        if cost > 0.6 * a.energy {
            return None;
        }
        let mind = a.mind.bud(keep, self.tick as u32, &mut self.rng);
        let away = a.heading + std::f64::consts::PI + 0.8 * self.rng.normal();
        let d = a.radius() + 3.0;
        let (x, y) = (wrap(a.x + d * away.cos(), W), wrap(a.y + d * away.sin(), H));
        let (parent, lineage, generation) = (a.id, a.lineage, a.generation + 1);
        self.agents[i].energy -= cost;
        self.agents[i].rest_until = self.tick + 500;
        self.tally.births += 1;
        let mut child = self.hatch(mind, x, y, energy, parent, lineage, generation);
        child.dice = self.agents[i].dice;
        child.heading = away;
        child.ph = away;
        Some(child)
    }
}

fn wrap_angle(a: f64) -> f64 {
    a - std::f64::consts::TAU * (a / std::f64::consts::TAU).round()
}

/// One turn of the loop that the whole simulator exists for:
/// sense, minimise free energy (infer, learn, grow, simplify), then choose the action with the
/// least expected free energy.
fn think(a: &mut Agent, o: &Obs, rules: &Rules, tick: u32, rng: &mut Rng) {
    // Growing is paid for in energy; a body will not spend its last reserves on it.
    let purse = |a: &Agent| {
        if rules.growth {
            ((a.energy - 0.25 * a.capacity()) / CELL_COST).max(0.0) as usize
        } else {
            0
        }
    };
    let afford = purse(a);
    a.sensed = *o;
    a.percept = a.mind.perceive(o, a.action, a.flux, afford, tick);
    if a.mind.cells.len() > 1 || a.percept.grown > 1 {
        a.energy -= CELL_COST * a.percept.grown as f64;
    }
    if purse(a) > 0 && a.mind.divide(tick, rng) {
        a.energy -= CELL_COST;
        a.percept.grown += 1;
    }
    // Simplify: one candidate pair per tick, and twice as many while resting.
    for _ in 0..if a.action == REST { 2 } else { 1 } {
        if a.mind.reduce(rng) {
            a.energy += CELL_YIELD;
        }
    }
    a.energy = a.energy.min(a.capacity());
    // A running mean over the last hundred ticks, or over the whole life if that is shorter.
    a.surprise += (a.percept.free_energy - a.surprise) / (tick as f64 + 1.0 - a.born as f64).clamp(1.0, 100.0);
    a.action = if a.oracle {
        if o[FOOD] > 0.45 && a.fraction() < 0.95 {
            FEED
        } else if o[SMELL_AHEAD] > o[SMELL_SIDE].abs() {
            FORWARD
        } else if o[SMELL_SIDE] > 0.0 {
            LEFT
        } else {
            RIGHT
        }
    } else if a.dice { rng.below(U) } else { a.mind.act(a.fraction(), rules.curiosity, rng) };
}
