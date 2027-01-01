//! Bodies in a place. The world knows physics, metabolism and heredity and nothing about minds:
//! agents hand it an act, it hands them back sensations. Energy comes in as light and heat and goes
//! out as metabolism; everything in between is somebody's food.

use crate::genome::*;
use crate::math::{length, Rng};
use crate::mind::*;
use crate::place::*;
use std::collections::BTreeMap;

/// Energy a cell is made of, and the part of it that comes back when it dies.
pub const CELL_COST: f64 = 0.15;
const CELL_YIELD: f64 = 0.1;
/// Energy per tick and unit of metabolic mass: what living costs, what a mouthful brings, what a
/// bite takes, what a leaf catches in full sun. Acts multiply the first by their effort.
const BURN: f64 = 0.006;
const MOUTHFUL: f64 = 0.15;
/// Energy in each food. Mats grow so dense that what limits their eaters is the mouth, so a wrong grip
/// costs them more than it costs grazers on thin algae. At 1 they died out in most worlds.
const RICH: [f64; 3] = [1.0, 1.0, 1.6];
const BITE: f64 = 0.2;
const LEAF_GAIN: f64 = 0.08;
/// Leaves need what the dead leave behind: detritus used per unit of energy made, and the density
/// at which they work at half speed.
const FERTILISER: f64 = 0.5;
const HALF: f64 = 0.08;
/// How closely a grip has to fit a coat, and what a mouth gets past a coat that it does not open:
/// enough to get by on for a while, a fifth of what somebody gets who knows better.
const FIT: f64 = 0.12;
const LEAK: f64 = 0.2;
/// How much of a meal that the gut cannot use ends up as detritus. The rest is lost as heat. When all
/// of it came back, scavengers could eat the same meal over and over, and a bad gut cost nothing.
const EGESTED: f64 = 0.75;
/// How much less a starving body burns than a full one. Hunters live from one rare meal to the next:
/// this doubled the number of scripted hunters that a world could feed.
const THRIFT: f64 = 0.5;
/// How strongly a body in front of the mouth tastes, as a density of food.
const MORSEL: f64 = 0.5;
/// Teeth do not close on anyone genetically closer than this: mostly one's own young.
const KIN: f64 = 0.35;
/// Storage a body has before it has any cells to speak of.
const YOLK: f64 = 12.0;
/// How far a drifting body goes per unit of current.
const DRAG: f64 = 0.25;
/// How much of the difference in reserves flows between attached bodies per tick.
const SHARING: f64 = 0.03;
/// What throwing a child costs per unit of distance.
const THROW: f64 = 0.02;
/// Genetic distance beyond which two bodies are called different species and no longer mix.
pub const SPECIES: f64 = 0.75;
/// Dormant spores: how many there are, the chance that a newborn's genome replaces one of them, and
/// how often one drifts in and hatches somewhere even in good times.
pub const BANK: usize = 96;
pub const BURIAL: f64 = 0.1;
const HATCHING: u64 = 150;

/// Knobs that belong to the experimenter, not to the agents.
#[derive(Clone)]
pub struct Rules {
    pub sunlight: f64,
    /// Weight of epistemic value. 1 is active inference; 0 removes curiosity.
    pub curiosity: f64,
    /// Whether models may add hidden states.
    pub growth: bool,
    pub breeding: bool,
    /// Multiplies every genome's own mutation rate. 0 breeds true.
    pub mutation: f64,
    /// Bodies burn nothing and cannot starve (for measuring growth on its own).
    pub immortal: bool,
    /// Dormant spores hatch while fewer than this many agents are left. 0 keeps them asleep.
    pub floor: usize,
    /// No births while there are this many. A limit of the computer, not of the world.
    pub ceiling: usize,
    /// What the first spores are, in turn.
    pub founders: Vec<Genome>,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { sunlight: 1.0, curiosity: 1.0, growth: true, breeding: true, mutation: 1.0, immortal: false, floor: 20, ceiling: 240, founders: Genome::founders() }
    }
}

/// Handicaps for control experiments. An agent hands its own on to its young.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lack {
    Nothing,
    /// Expects nothing of finding things out.
    Curiosity,
    /// Never adds a cell. That stunts the body as well: it stores less and never gets to breed.
    Growth,
    /// The body grows, but the mind plans as if all its cells were one.
    Cells,
    /// Both of these at once: one cell, and nothing it wants to know.
    CuriosityAndCells,
    /// Perceives and learns, but acts by dice.
    Choice,
    /// Not a handicap but a yardstick: food gives way to it as if it always used the best of its grips.
    Told,
}

/// How much of what it tugs at a mouth gets.
pub fn opens(grip: f64, lock: f64) -> f64 {
    LEAK + (1.0 - LEAK) * match_(grip, lock, FIT)
}

/// What a genome amounts to in a body, worked out once at birth.
pub struct Organs {
    /// Response of each sense to the scent bins and to the foods.
    receptors: Vec<[f32; BINS]>,
    tastes: Vec<[f64; 3]>,
    /// Response of each sense of taste to reserves.
    meat: Vec<f64>,
    /// Share of each food's energy this gut can use.
    pub diet: [f64; 3],
    pub upkeep: f64,
    efforts: Vec<f64>,
}

impl Organs {
    fn new(g: &Genome) -> Self {
        // Armour, weapons, leaves and tolerance all have to be carried around. A body that holds on
        // to the ground needs less muscle.
        let frame = 1.0 - 0.15 * g.t[ROOT] + 0.25 * g.t[SHELL] + 0.12 * g.t[SPINE] + 0.12 * g.t[JAW] + 0.08 * g.t[LEAF] + 0.3 * (g.t[HARDY] - 0.35);
        Organs {
            receptors: g.senses.iter().map(|s| receptor(s.tune, s.focus)).collect(),
            tastes: g.senses.iter().map(|s| CHEM.map(|c| match_(c, s.tune, s.focus))).collect(),
            meat: g.senses.iter().map(|s| if s.kind == Kind::Taste { match_(MEAT, s.tune, s.focus) } else { 0.0 }).collect(),
            diet: CHEM.map(|c| g.digests(c)),
            upkeep: g.upkeep(),
            efforts: g.acts.iter().map(|a| frame * a.effort()).collect(),
        }
    }
}

pub struct Agent {
    pub id: u32,
    pub parent: u32,
    pub species: u32,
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
    pub lack: Lack,
    /// Slow average of how far it got its food open, when there was any.
    pub deft: f64,
    /// Slow average of how much its acts owe to curiosity.
    pub curious: f64,
    /// Yardstick: hard-coded forager that follows its nose and is told the grip. No agent is ever born this way.
    pub oracle: bool,
    /// Experimenter's label, inherited.
    pub mark: u32,
    pub mind: Mind,
    pub organs: Organs,
    pub percept: Percept,
    /// Slow average of free energy, in nats per tick.
    pub surprise: f64,
    pub sensed: Obs,
    /// Change of the energy fraction caused by the last action.
    flux: f64,
    /// Energy lost to another agent on the last tick, for drawing and for the ledger.
    pub bitten: f64,
    /// Energy gained on the last tick, and over the whole life, from algae, detritus, mats, flesh
    /// and light.
    pub fed: f64,
    pub meals: [f64; 5],
    pub children: u32,
    pub peak: usize,
    /// Patches of ground the body lies on: what it grazes, shades and smells of.
    pub ground: Vec<u32>,
    /// The mother it is still attached to, if any, and where on her, as an angle from her heading.
    pub tie: Option<(u32, f64)>,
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
        let root = self.capacity().sqrt();
        root * root.sqrt()
    }
    pub fn fraction(&self) -> f64 {
        self.energy / self.capacity()
    }
    /// Whether it has got most of its energy from other bodies so far, and more than a bite of it.
    pub fn hunts(&self) -> bool {
        self.meals[3] > 5.0 && self.meals[3] > 0.5 * self.meals.iter().sum::<f64>()
    }
    /// Radius of a round body with as many cells.
    pub fn radius(&self) -> f64 {
        0.34 * (self.size() as f64).sqrt() + 0.35
    }
    /// Where a point of the body is in the world.
    pub fn place_of(&self, x: f64, y: f64) -> (f64, f64) {
        let (c, s) = (self.heading.cos(), self.heading.sin());
        (wrap(self.x + c * x - s * y, W), wrap(self.y + s * x + c * y, H))
    }
    /// How far the body reaches in a direction relative to its heading.
    fn skin(&self, way: f64) -> f64 {
        let (c, s) = (way.cos(), way.sin());
        let near = self.mind.cells.iter().filter(|m| (m.y * c - m.x * s).abs() < 0.5);
        near.map(|m| m.x * c + m.y * s).fold(0.0, f64::max) + 0.3
    }
    fn kin_tied(&self, b: &Agent) -> bool {
        self.tie.is_some_and(|t| t.0 == b.id) || b.tie.is_some_and(|t| t.0 == self.id)
    }
    /// Resistance to being pushed.
    fn weight(&self) -> f64 {
        (self.size() as f64 + 1.0) * (1.0 + 10.0 * self.mind.genome.t[ROOT])
    }
    /// Come to rest clear of rock, limbs included. Narrow bodies fit through gaps that wide ones
    /// do not.
    fn settle_on(&mut self, place: &Place) {
        let form = self.mind.form;
        if sample(&place.wall, self.x, self.y) < (form.reach + 0.5).min(8.0) {
            let (mut px, mut py, mut n) = (0.0, 0.0, 0.0);
            for m in self.mind.cells.iter().step_by(1 + self.mind.cells.len() / 16) {
                let (x, y) = self.place_of(m.x, m.y);
                let deep = 0.4 - sample(&place.wall, x, y);
                if deep > 0.0 {
                    let mut out = place.outward(x, y);
                    if out == (0.0, 0.0) {
                        // Deep inside: back towards the middle of the body.
                        let (dx, dy) = (ring(self.x - x, W), ring(self.y - y, H));
                        let d = length(dx, dy).max(1e-3);
                        out = (dx / d, dy / d);
                    }
                    px += deep * out.0;
                    py += deep * out.1;
                    n += 1.0;
                }
            }
            if n > 0.0 {
                self.x = wrap(self.x + px / n, W);
                self.y = wrap(self.y + py / n, H);
            }
        }
        (self.x, self.y) = place.clear_of_rock(self.x, self.y, self.radius() * form.slip.min(1.0));
    }
    pub fn act(&self) -> Act {
        self.mind.genome.acts[self.action]
    }
    fn gain(&mut self, energy: f64, from: usize) {
        self.energy += energy;
        self.fed += energy;
        self.meals[from] += energy;
    }
}

/// A cluster of related genomes. Its first member is the type specimen.
#[derive(Clone)]
pub struct Species {
    pub id: u32,
    pub parent: u32,
    pub born: u64,
    /// Last tick on which it had a member.
    pub seen: u64,
    pub count: usize,
    pub peak: usize,
    pub total: u64,
    pub genome: Genome,
}

#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub births: u64,
    pub starved: u64,
    pub eaten: u64,
    pub burned: f64,
    pub record_size: usize,
    pub record_depth: usize,
}

pub struct World {
    pub rules: Rules,
    pub rng: Rng,
    pub place: Place,
    pub agents: Vec<Agent>,
    /// Living and recently living species, oldest first.
    pub species: Vec<Species>,
    /// Genomes of recent young, waiting for bad times.
    pub bank: Vec<Genome>,
    next_id: u32,
    next_species: u32,
    pub tally: Tally,
    /// Who was hurt on the last tick, and by whom. For drawing.
    pub bites: Vec<[u32; 2]>,
    /// Which body was last seen on each patch of ground, and in which count.
    trod: Vec<(u32, u32)>,
    count: u32,
    /// What everyone sensed at the start of a tick that is still being thought about, and how many have
    /// made up their minds.
    moment: Vec<Obs>,
    decided: usize,
}

impl World {
    pub fn new(seed: u64, founders: usize, rules: Rules) -> Self {
        let mut w = World {
            rules,
            rng: Rng::new(seed),
            place: Place::new(seed),
            agents: Vec::new(),
            species: Vec::new(),
            bank: Vec::new(),
            next_id: 1,
            next_species: 1,
            tally: Tally::default(),
            bites: Vec::new(),
            trod: vec![(0, 0); W * H],
            count: 0,
            moment: Vec::new(),
            decided: 0,
        };
        for i in 0..founders {
            w.spore(w.rules.founders[i % w.rules.founders.len()].clone());
        }
        if founders > 0 {
            w.stock(&w.rules.founders.clone());
        }
        w
    }

    /// Fill the store of dormant spores with equal numbers of these. Left to itself it would fill up
    /// with whoever breeds first, and the slower kinds would have nothing to come back from.
    pub fn stock(&mut self, genomes: &[Genome]) {
        self.bank = genomes.iter().cycle().take(BANK).cloned().collect();
    }

    pub fn tick(&self) -> u64 {
        self.place.tick
    }

    /// An organism that knows nothing: no cells until its first sensation.
    pub fn spore(&mut self, genome: Genome) -> &mut Agent {
        // Spores settle where there is something they can live on.
        let organs = Organs::new(&genome);
        let mut at = (0.0, 0.0, -1.0);
        for _ in 0..24 {
            let (x, y) = (self.rng.f() * W as f64, self.rng.f() * H as f64);
            let i = idx(x as i64, y as i64);
            if self.place.wall[i] < 3.0 {
                continue;
            }
            let food: f64 = (0..3).map(|k| organs.diet[k] * self.place.food[k][i] as f64).sum();
            let good = food * self.rng.f() + 1e-6;
            if good > at.2 {
                at = (x, y, good);
            }
        }
        let species = self.classify(&genome, 0);
        let mut a = self.hatch(Mind::new(genome), at.0, at.1, 0.9 * YOLK);
        a.parent = a.id;
        a.species = species;
        self.cover(&mut a);
        self.agents.push(a);
        self.agents.last_mut().unwrap()
    }

    /// Work out which patches of ground a body lies on.
    fn cover(&mut self, a: &mut Agent) {
        self.count += 1;
        let (trod, now) = (&mut self.trod, self.count);
        let mut ground = std::mem::take(&mut a.ground);
        ground.clear();
        let mut lie = |k: usize| {
            if trod[k].0 != now {
                trod[k].0 = now;
                ground.push(k as u32);
            }
        };
        lie(idx(a.x as i64, a.y as i64));
        for m in &a.mind.cells {
            let (x, y) = a.place_of(m.x, m.y);
            for (dx, dy) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                lie(idx((x + dx).floor() as i64, (y + dy).floor() as i64));
            }
        }
        for (x, y) in a.mind.limbs(0.9) {
            let (x, y) = a.place_of(x, y);
            lie(idx(x.floor() as i64, y.floor() as i64));
        }
        a.ground = ground;
    }

    fn hatch(&mut self, mind: Mind, x: f64, y: f64, energy: f64) -> Agent {
        let id = self.next_id;
        self.next_id += 1;
        let heading = self.rng.f() * std::f64::consts::TAU;
        Agent {
            id,
            parent: 0,
            species: 0,
            generation: 0,
            x,
            y,
            heading,
            px: x,
            py: y,
            ph: heading,
            energy,
            born: self.tick(),
            action: 0,
            rest_until: self.tick() + (0.9 * mind.genome.t[PAUSE]) as u64,
            lack: Lack::Nothing,
            deft: 0.0,
            curious: 0.0,
            oracle: false,
            mark: 0,
            peak: mind.size(),
            organs: Organs::new(&mind.genome),
            sensed: vec![0.0; mind.senses()],
            mind,
            percept: Percept::default(),
            surprise: 0.0,
            flux: 0.0,
            bitten: 0.0,
            fed: 0.0,
            meals: [0.0; 5],
            children: 0,
            ground: Vec::new(),
            tie: None,
        }
    }

    /// The species a genome belongs to: its mother's if it is close enough to that one's type,
    /// else the closest living one that is, else a new one.
    fn classify(&mut self, g: &Genome, mother: u32) -> u32 {
        let tick = self.place.tick;
        let near = |s: &Species| s.genome.distance(g);
        let own = self.species.iter().position(|s| s.id == mother && near(s) < SPECIES);
        let i = own.or_else(|| {
            let all = self.species.iter().enumerate().filter(|(_, s)| s.count > 0).map(|(i, s)| (i, near(s)));
            all.filter(|x| x.1 < SPECIES).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
        });
        let i = i.unwrap_or_else(|| {
            let id = self.next_species;
            self.next_species += 1;
            self.species.push(Species { id, parent: mother, born: tick, seen: tick, count: 0, peak: 0, total: 0, genome: g.clone() });
            self.species.len() - 1
        });
        let s = &mut self.species[i];
        s.count += 1;
        s.total += 1;
        s.id
    }

    fn census(&mut self) {
        let tick = self.place.tick;
        self.species.iter_mut().for_each(|s| s.count = 0);
        for a in &self.agents {
            if let Some(s) = self.species.iter_mut().find(|s| s.id == a.species) {
                s.count += 1;
            }
        }
        for s in self.species.iter_mut().filter(|s| s.count > 0) {
            s.seen = tick;
            s.peak = s.peak.max(s.count);
        }
        // Forget the ones that never amounted to anything, and the long extinct.
        self.species.retain(|s| s.count > 0 || tick < s.seen + if s.peak < 4 { 0 } else { 3 * DAY as u64 });
    }

    /// What one agent can feel, all of it relative to its own body.
    fn sense(&mut self, i: usize) -> Obs {
        let prey = self.agents[i].organs.meat.iter().any(|&m| m > 0.01) && self.at_mouth(i).is_some();
        let a = &self.agents[i];
        let p = &self.place;
        let r = a.radius();
        let mut under = [0.0f64; 3];
        for (u, f) in under.iter_mut().zip(&p.food) {
            *u = a.ground.iter().map(|&k| f[k as usize] as f64).sum::<f64>() / a.ground.len() as f64;
        }

        // Every body within the longest reach.
        let senses = &a.mind.genome.senses;
        let far = senses.iter().filter(|s| matches!(s.kind, Kind::Body | Kind::Bulk)).map(|s| s.reach).fold(0.0, f64::max);
        let mut near: Vec<(f64, f64, &Agent)> = Vec::new();
        for (j, b) in self.agents.iter().enumerate() {
            let (dx, dy) = (ring(b.x - a.x, W), ring(b.y - a.y, H));
            let gap = far + r + b.radius();
            if j != i && dx.abs() < gap && dy.abs() < gap {
                let d = length(dx, dy);
                if d < gap {
                    near.push((d - r - b.radius(), dy.atan2(dx), b));
                }
            }
        }
        // Weber's law: differences are felt relative to the background.
        let weber = |p: f64, m: f64| (3.0 * (p - m) / (p + m + 0.004)).tanh();
        let mut o: Obs = Vec::with_capacity(senses.len());
        for (d, s) in senses.iter().enumerate() {
            let way = a.heading + s.angle;
            let (c, z) = (way.cos(), way.sin());
            let q = if s.reach > 0.0 { r + s.reach } else { 0.0 };
            let at = |q: f64| (wrap(a.x + q * c, W), wrap(a.y + q * z, H));
            let (x, y) = at(q);
            let nearest = || {
                near.iter()
                    .filter(|b| b.0 < s.reach && match_(b.2.mind.genome.t[FLESH], s.tune, s.focus) > 0.5)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|b| (1.0 - (b.0 / s.reach).max(0.0), b.1, b.2))
            };
            o.push(match s.kind {
                Kind::Taste => {
                    // Felt intensity grows with the logarithm of density (Weber and Fechner).
                    let food: f64 = (0..3).map(|k| a.organs.tastes[d][k] * under[k]).sum();
                    let density = food + if prey { MORSEL * a.organs.meat[d] } else { 0.0 };
                    (1.0 + density / 0.05).ln() / 21f64.ln()
                }
                Kind::Scent => {
                    let back = at(-q);
                    weber(p.smell(x, y, &a.organs.receptors[d]), p.smell(back.0, back.1, &a.organs.receptors[d]))
                }
                Kind::Whiff => (1.0 + p.smell(x, y, &a.organs.receptors[d]) / 0.01).ln() / 101f64.ln(),
                Kind::Body => nearest().map_or(0.0, |(close, way_to, _)| close * (way_to - way).cos()),
                Kind::Bulk => nearest().map_or(0.0, |(close, _, b)| close * (b.radius() / r).ln().tanh()),
                Kind::Light => p.light(x, y),
                Kind::Gut => (a.flux / 0.02).tanh(),
                Kind::Warm => sample(&p.warmth, x, y),
                Kind::Flow => {
                    let (u, v) = p.current(a.x, a.y);
                    (4.0 * (u * c + v * z)).tanh()
                }
                Kind::Wall => 1.0 - (sample(&p.wall, x, y) / 4.0).clamp(0.0, 1.0),
                Kind::Pain => (a.bitten / a.capacity() / 0.02).tanh(),
                Kind::Coat => (std::f64::consts::TAU * (p.coat(a.x, a.y) as f64 / COATS as f64 - s.tune)).cos(),
                Kind::Clock => (std::f64::consts::TAU * p.tick as f64 / (10.0 * (1.0 + s.reach).powf(1.5))).sin(),
            });
        }
        for x in o.iter_mut() {
            *x += 0.03 * self.rng.normal();
        }
        o
    }

    pub fn step(&mut self) {
        // 1. Everyone senses the same moment, then infers, grows and decides on its own.
        self.think_some(usize::MAX);
        self.moment.clear();
        self.decided = 0;
        self.bites.clear();

        // 2. The place goes on, and acts meet it.
        for a in &self.agents {
            self.place.emit(&a.ground, a.mind.genome.t[FLESH]);
        }
        self.place.step(self.rules.sunlight);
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
        let stray = self.rules.floor > 0 && self.rules.breeding && self.place.tick % HATCHING == 0 && self.agents.len() < self.rules.ceiling;
        let hatch = self.rules.floor.saturating_sub(self.agents.len()).max(stray as usize);
        for _ in 0..hatch {
            let from = if self.bank.is_empty() { &self.rules.founders } else { &self.bank };
            let g = from[self.rng.below(from.len())].clone();
            self.spore(g);
        }
        self.census();
    }

    /// Let the next few minds think. Nothing moves before all have, so a tick can be thought out in
    /// pieces, between the frames of a page, without changing its outcome. True once all have decided.
    pub fn think_some(&mut self, minds: usize) -> bool {
        if self.decided == 0 {
            self.moment = (0..self.agents.len()).map(|i| self.sense(i)).collect();
        }
        let tick = self.tick() as u32 + 1;
        let upto = self.moment.len().min(self.decided.saturating_add(minds));
        for i in self.decided..upto {
            let (a, o) = (&mut self.agents[i], std::mem::take(&mut self.moment[i]));
            a.bitten = 0.0;
            think(a, o, &self.rules, tick, &mut self.rng);
            if a.oracle && a.act().feed > 0.5 {
                let lock = self.place.locks[self.place.coat(a.x, a.y)];
                let worth = |u: &usize| a.mind.genome.acts[*u].feed * opens(a.mind.genome.acts[*u].grip, lock);
                a.action = (0..a.mind.acts()).max_by(|u, v| worth(u).total_cmp(&worth(v))).unwrap();
            }
        }
        self.decided = upto;
        upto == self.moment.len()
    }

    fn act(&mut self, i: usize) {
        let mut a = self.agents.swap_remove(i);
        (a.px, a.py, a.ph) = (a.x, a.y, a.heading);
        a.fed = 0.0;
        let act = a.act();
        let (g, form) = (&a.mind.genome, a.mind.form);
        // Slim bodies slip through the water and bend into a turn. Wide ones have to be swung round.
        // A hold on the ground works against both.
        let go = act.go * (1.0 - 0.5 * g.t[SHELL]) * (1.0 - g.t[ROOT]) / form.slip.sqrt();
        a.heading = wrap_angle(a.heading + act.turn * (1.0 - g.t[ROOT]) / form.slip.max(1.0).sqrt());
        let drag = DRAG * (1.0 - g.t[ROOT]);
        let leaf = g.t[LEAF];
        let (u, v) = self.place.current(a.x, a.y);
        let (dx, dy) = (go * a.heading.cos() + drag * u, go * a.heading.sin() + drag * v);
        // Near rock, move in short steps so that nothing is jumped over.
        let steps = if sample(&self.place.wall, a.x, a.y) > (form.reach + go.abs() + 1.5).min(9.0) { 1 } else { go.abs().ceil().max(1.0) as usize };
        for _ in 0..steps {
            a.x = wrap(a.x + dx / steps as f64, W);
            a.y = wrap(a.y + dy / steps as f64, H);
            a.settle_on(&self.place);
        }
        self.cover(&mut a);
        if leaf > 0.02 {
            a.ground.iter().for_each(|&k| self.place.canopy[k as usize] += leaf as f32);
        }
        // Back to where it was in the list.
        self.agents.push(a);
        let last = self.agents.len() - 1;
        self.agents.swap(i, last);
        if act.feed > 0.01 {
            self.graze(i, act.feed);
        }
        if act.bite > 0.01 {
            self.bite(i, act.bite);
        }
    }

    /// Eat what is underneath, as far as the grip opens its coat, preferring what the gut can use. What a
    /// bad grip tears loose but cannot hold floats off, and part of what the gut cannot use passes through.
    fn graze(&mut self, i: usize, effort: f64) {
        let a = &mut self.agents[i];
        let diet = a.organs.diet;
        let mouth = MOUTHFUL * a.mass() * effort * (1.0 - 0.9 * a.mind.genome.t[LEAF]) / (1.0 + 0.4 * a.act().go.abs());
        let lock = self.place.locks[self.place.coat(a.x, a.y)];
        let mut open = opens(a.act().grip, lock);
        if a.lack == Lack::Told {
            open = a.mind.genome.acts.iter().filter(|a| a.feed > 0.3).map(|a| opens(a.grip, lock)).fold(open, f64::max);
        }
        let want = (open * mouth).min(a.capacity() - a.energy).max(0.0);
        let mut there = [0.0f64; 3];
        let food = &mut self.place.food;
        for (t, f) in there.iter_mut().zip(food.iter()) {
            *t = a.ground.iter().map(|&k| f[k as usize] as f64).sum();
        }
        let appeal: f64 = (0..3).map(|k| diet[k] * there[k]).sum();
        if appeal < 1e-9 {
            return;
        }
        // Bare ground says little about skill.
        let dense = appeal / a.ground.len() as f64;
        a.deft += 0.05 * dense / (dense + 0.05) * (open - a.deft);
        let mut waste = 0.0;
        for k in 0..3 {
            let got = (want * diet[k] * there[k] / appeal).min(0.6 * open * there[k]);
            if got <= 0.0 {
                continue;
            }
            let torn = got * (1.0 - open) / open;
            let left = (1.0 - (got + torn) / there[k]) as f32;
            a.ground.iter().for_each(|&c| food[k][c as usize] *= left);
            a.gain(RICH[k] * diet[k] * got, k);
            waste += torn + (1.0 - diet[k]) * got;
        }
        self.place.litter(1, &a.ground, EGESTED * waste / a.ground.len() as f64);
    }

    /// The body in front of the mouth, unless it is close kin.
    fn at_mouth(&self, i: usize) -> Option<usize> {
        let a = &self.agents[i];
        // The mouth is at the front of the body, and gets hold of whatever part of another is there.
        let (mx, my) = a.place_of(a.mind.form.nose + 0.3, 0.0);
        (0..self.agents.len()).find(|&j| {
            let b = &self.agents[j];
            let (dx, dy) = (ring(mx - b.x, W), ring(my - b.y, H));
            if j == i || a.kin_tied(b) || length(dx, dy) > b.mind.form.reach + 1.5 {
                return false;
            }
            b.ground.iter().any(|&k| length(ring(mx - (k as usize % W) as f64 - 0.5, W), ring(my - (k as usize / W) as f64 - 0.5, H)) < 1.2)
                && a.mind.genome.distance(&b.mind.genome) > KIN
        })
    }

    /// Take a piece out of the body in front of the mouth.
    fn bite(&mut self, i: usize, effort: f64) {
        let Some(j) = self.at_mouth(i) else { return };
        let a = &self.agents[i];
        let g = &a.mind.genome;
        let (jaw, shell, spine) = (g.t[JAW], self.agents[j].mind.genome.t[SHELL], self.agents[j].mind.genome.t[SPINE]);
        let through = (1.0 - shell * (1.0 - 0.5 * jaw)).max(0.05);
        let taken = (BITE * a.mass() * effort * (0.5 + 1.5 * jaw) * through).min(self.agents[j].energy);
        let used = g.digests(MEAT);
        let b = &mut self.agents[j];
        b.energy -= taken;
        b.bitten += taken;
        let a = &mut self.agents[i];
        let room = (a.capacity() - a.energy).max(0.0);
        let eaten = (used * taken).min(room);
        a.gain(eaten, 3);
        // Spines hurt in proportion to how hard the bite was.
        let hurt = (0.8 * spine * taken).min(a.energy);
        a.energy -= hurt;
        a.bitten += hurt;
        let (x, y) = (a.x, a.y);
        let (biter, prey) = (a.id, self.agents[j].id);
        self.bites.push([prey, biter]);
        if hurt > 0.0 {
            self.bites.push([biter, prey]);
        }
        self.place.drop_food(1, x, y, 1.0, (EGESTED * (taken - eaten) + hurt) / 4.0);
    }

    /// Bodies are soft but they do not pass through each other. Whatever ground two of them share,
    /// they are pushed off, the smaller one away from the place of contact.
    fn jostle(&mut self) {
        self.count += 1;
        let mut touching: BTreeMap<(usize, usize), (f64, f64, f64)> = BTreeMap::new();
        for (j, b) in self.agents.iter().enumerate() {
            for &k in &b.ground {
                let there = &mut self.trod[k as usize];
                if there.0 != self.count {
                    *there = (self.count, j as u32);
                    continue;
                }
                let t = touching.entry((there.1 as usize, j)).or_default();
                let (x, y) = ((k as usize % W) as f64 + 0.5, (k as usize / W) as f64 + 0.5);
                t.0 += 1.0;
                t.1 += ring(x - b.x, W);
                t.2 += ring(y - b.y, H);
            }
        }
        for ((i, j), (n, x, y)) in touching {
            let (a, b) = (&self.agents[i], &self.agents[j]);
            let apart = (ring(b.x - a.x, W), ring(b.y - a.y, H));
            // From the contact to the middle of the smaller body, seen as a push on `b`.
            let small = if a.size() < b.size() { (x / n + apart.0, y / n + apart.1) } else { (-x / n, -y / n) };
            let (dx, dy) = if length(small.0, small.1) > 0.3 { small } else { apart };
            let push = (0.2 * n.sqrt()).min(0.8) / length(dx, dy).max(0.05);
            self.part(i, j, push * dx, push * dy);
        }
        // Attached young hang on to a place on their mother.
        for i in 0..self.agents.len() {
            let Some((mother, way)) = self.agents[i].tie else { continue };
            // Ids only ever grow, and so does the list.
            let Ok(m) = self.agents.binary_search_by_key(&mother, |a| a.id) else {
                self.agents[i].tie = None;
                continue;
            };
            let (a, b) = (&self.agents[m], &self.agents[i]);
            let d = a.skin(way) + b.radius() + 0.4;
            let (x, y) = a.place_of(d * way.cos(), d * way.sin());
            let (dx, dy) = (ring(x - b.x, W), ring(y - b.y, H));
            if length(dx, dy) > d + 8.0 {
                self.agents[i].tie = None;
                continue;
            }
            self.part(m, i, 0.4 * dx, 0.4 * dy);
            let (a, b) = (&self.agents[m], &self.agents[i]);
            let flow = SHARING * (a.fraction() - b.fraction()) * a.capacity().min(b.capacity());
            self.agents[m].energy -= flow;
            self.agents[i].energy += flow;
        }
        for i in 0..self.agents.len() {
            let mut a = self.agents.swap_remove(i);
            a.settle_on(&self.place);
            self.cover(&mut a);
            self.agents.push(a);
            let last = self.agents.len() - 1;
            self.agents.swap(i, last);
        }
    }

    /// Move two bodies relative to each other by `(dx, dy)`, the lighter one more.
    fn part(&mut self, i: usize, j: usize, dx: f64, dy: f64) {
        let (a, b) = (self.agents[i].weight(), self.agents[j].weight());
        for (n, k) in [(i, -b / (a + b)), (j, a / (a + b))] {
            let a = &mut self.agents[n];
            a.x = wrap(a.x + k * dx, W);
            a.y = wrap(a.y + k * dy, H);
        }
    }

    fn metabolise(&mut self) {
        let mut children = Vec::new();
        for i in 0..self.agents.len() {
            let a = &mut self.agents[i];
            let g = &a.mind.genome;
            // Leaves share the light that falls on a spot.
            let leaf = g.t[LEAF];
            if leaf > 0.02 {
                let (sun, canopy, soil) = (&self.place.sun, &self.place.canopy, &mut self.place.food[1]);
                let (mut light, mut rot, mut n) = (0.0, 0.0, 0.0);
                a.ground.iter().map(|&k| k as usize).for_each(|k| {
                    light += (sun[k] / canopy[k].max(1.0)) as f64;
                    rot += soil[k] as f64;
                    n += 1.0;
                });
                let rich = rot / (rot + HALF * n);
                let made = LEAF_GAIN * self.rules.sunlight * a.mass() * leaf * rich * light / f64::max(n, 1.0);
                let made = made.min((a.capacity() - a.energy).max(0.0)).min(rot / FERTILISER);
                if made > 0.0 {
                    let left = (1.0 - FERTILISER * made / rot) as f32;
                    a.ground.iter().for_each(|&k| soil[k as usize] *= left);
                }
                a.gain(made, 4);
                self.place.income += (1.0 - FERTILISER) * made;
            }
            let g = &a.mind.genome;
            let chill = (sample(&self.place.warmth, a.x, a.y) - g.t[WARMTH]) / g.t[HARDY];
            let strain = 1.0 + (chill * chill).min(3.0);
            let thrift = 1.0 - THRIFT * (1.0 - a.fraction()).clamp(0.0, 1.0);
            let burn = if self.rules.immortal { 0.0 } else { strain * thrift * BURN * a.mass() * a.organs.efforts[a.action] + a.organs.upkeep };
            a.energy -= burn;
            self.tally.burned += burn;
            // The consequence of the action, as the body feels it.
            a.flux = (a.fed - burn - a.bitten) / a.capacity();
            if self.rules.immortal {
                a.energy = a.energy.max(0.6 * a.capacity());
            }
            if a.fraction() < 0.08 && self.place.tick % 3 == 0 && 2 * a.size() > a.peak {
                a.mind.shed();
                a.energy += CELL_YIELD;
            }
            let room = self.agents.len() + children.len() < self.rules.ceiling;
            let a = &self.agents[i];
            if room && self.rules.breeding && a.fraction() > 0.85 && a.size() as f64 >= a.mind.genome.t[MATURITY] && self.place.tick >= a.rest_until {
                self.reproduce(i, &mut children);
            }
        }
        for mut c in children {
            self.cover(&mut c);
            self.agents.push(c);
        }

        // Death is running out of energy; what is left of the body becomes detritus.
        let (place, tally) = (&mut self.place, &mut self.tally);
        self.agents.retain(|a| {
            if a.energy > 0.0 {
                return true;
            }
            place.litter(1, &a.ground, CELL_COST * a.size() as f64 / a.ground.len() as f64);
            if a.bitten > 0.0 {
                tally.eaten += 1;
            } else {
                tally.starved += 1;
            }
            false
        });
    }

    /// A body with energy to spare buds off small copies of what it knows best.
    fn reproduce(&mut self, i: usize, children: &mut Vec<Agent>) {
        let a = &self.agents[i];
        let g = &a.mind.genome;
        let keep = ((g.t[LEGACY] * (a.mind.cells.len() as f64).sqrt()) as usize).clamp(2, a.mind.cells.len());
        let energy = g.t[GIFT] * (YOLK + keep as f64);
        let cost = energy + CELL_COST * keep as f64 + THROW * g.t[CAST];
        let brood = (g.t[BROOD].round()).min((0.6 * a.energy / cost).floor()) as usize;
        if brood == 0 {
            return;
        }
        let (x, y, r, heading, pause, cast, cling) = (a.x, a.y, a.radius(), a.heading, g.t[PAUSE], g.t[CAST], g.t[CLING]);
        for _ in 0..brood {
            let a = &self.agents[i];
            let g = &a.mind.genome;
            let mate = if self.rng.f() < g.t[MIXING] {
                let close = |b: &&Agent| b.id != a.id && length(ring(b.x - x, W), ring(b.y - y, H)) < r + b.radius() + 3.0;
                self.agents.iter().filter(close).map(|b| &b.mind.genome).find(|m| m.distance(g) < SPECIES)
            } else {
                None
            };
            let heir = g.bud(mate, self.rules.mutation, &mut self.rng);
            let mind = a.mind.bud(keep, self.place.tick as u32, heir);
            // Behind the mother, or thrown anywhere if it is thrown far, but never into rock.
            let (mut away, mut at) = (heading + std::f64::consts::PI, (x, y));
            let tied = self.rng.f() < cling;
            for _ in 0..6 {
                let way = std::f64::consts::PI + (0.8 + 0.1 * cast) * self.rng.normal();
                let d = self.agents[i].skin(way) + 1.0 + if tied { 0.0 } else { cast * self.rng.f() };
                let to = (wrap(x + d * (heading + way).cos(), W), wrap(y + d * (heading + way).sin(), H));
                if self.place.open(to.0, to.1, 1.0) {
                    (away, at) = (heading + way, to);
                    break;
                }
            }
            let (parent, mother, generation, lack, mark) = (a.id, a.species, a.generation + 1, a.lack, a.mark);
            let species = self.classify(&mind.genome, mother);
            bury(&mut self.bank, &mind.genome, &mut self.rng);
            let mut child = self.hatch(mind, at.0, at.1, energy);
            (child.parent, child.species, child.generation, child.lack, child.mark) = (parent, species, generation, lack, mark);
            (child.heading, child.ph) = (away, away);
            child.tie = tied.then(|| (parent, wrap_angle(away - heading)));
            children.push(child);
            self.agents[i].energy -= cost;
            self.agents[i].children += 1;
            self.tally.births += 1;
        }
        self.agents[i].rest_until = self.place.tick + pause as u64;
    }
}

/// Now and then a newborn stays behind as a dormant spore, in the place of the one most like it. So
/// a way of life that has died out can come back later: what crowds a spore out is its own kind.
pub fn bury(bank: &mut Vec<Genome>, g: &Genome, rng: &mut Rng) {
    if bank.len() < BANK {
        bank.push(g.clone());
    } else if rng.f() < BURIAL {
        let likeness: Vec<f64> = bank.iter().map(|b| b.distance(g)).collect();
        let k = (0..bank.len()).min_by(|&i, &j| likeness[i].total_cmp(&likeness[j])).unwrap();
        bank[k] = g.clone();
    }
}

/// One turn of the loop that the whole simulator exists for:
/// sense, minimise free energy (infer, learn, grow, simplify), then choose the action with the
/// least expected free energy.
fn think(a: &mut Agent, o: Obs, rules: &Rules, tick: u32, rng: &mut Rng) {
    // Growing is paid for in energy; a body will not spend its last reserves on it.
    let purse = |a: &Agent| {
        if rules.growth && a.lack != Lack::Growth {
            ((a.energy - 0.25 * a.capacity()) / CELL_COST).max(0.0) as usize
        } else {
            0
        }
    };
    let afford = purse(a);
    a.sensed = o;
    a.percept = a.mind.perceive(&a.sensed, a.action, a.flux, afford, tick);
    if a.mind.cells.len() > 1 || a.percept.grown > 1 {
        a.energy -= CELL_COST * a.percept.grown as f64;
    }
    if purse(a) > 0 && a.mind.divide(tick, rng) {
        a.energy -= CELL_COST;
        a.percept.grown += 1;
    }
    // Simplify: one candidate pair per tick, and twice as many while resting.
    for _ in 0..if a.act().effort() < 0.75 { 2 } else { 1 } {
        if a.mind.reduce(rng) {
            a.energy += CELL_YIELD;
        }
    }
    a.energy = a.energy.min(a.capacity());
    // A running mean over the last hundred ticks, or over the whole life if that is shorter.
    a.surprise += (a.percept.free_energy - a.surprise) / (tick as f64 + 1.0 - a.born as f64).clamp(1.0, 100.0);
    a.action = if a.oracle {
        if a.sensed[FOOD] > 0.45 && a.fraction() < 0.95 {
            FEED
        } else if a.sensed[SMELL_AHEAD] > a.sensed[SMELL_SIDE].abs() {
            FORWARD
        } else if a.sensed[SMELL_SIDE] > 0.0 {
            LEFT
        } else {
            RIGHT
        }
    } else if a.lack == Lack::Choice {
        rng.below(a.mind.acts())
    } else {
        a.mind.blurred = matches!(a.lack, Lack::Cells | Lack::CuriosityAndCells);
        let curious = !matches!(a.lack, Lack::Curiosity | Lack::CuriosityAndCells);
        a.curious += (a.mind.whim - a.curious) / (tick as f64 + 1.0 - a.born as f64).clamp(1.0, 100.0);
        a.mind.act(a.fraction(), if curious { rules.curiosity } else { 0.0 }, rng)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_thought_out_in_slices_ends_the_same() {
        let grown = |slice: Option<usize>| {
            let mut w = World::new(5, 12, Rules::default());
            for _ in 0..200 {
                while slice.is_some_and(|n| !w.think_some(n)) {}
                w.step();
            }
            w.agents.iter().map(|a| (a.x.to_bits(), a.y.to_bits(), a.energy.to_bits(), a.size())).collect::<Vec<_>>()
        };
        assert_eq!(grown(None), grown(Some(5)));
    }

    #[test]
    fn genomes_senses_and_bodies_stay_consistent_while_everything_evolves() {
        let mut rules = Rules::default();
        for f in rules.founders.iter_mut() {
            (f.t[MUTABILITY], f.t[MATURITY], f.t[PAUSE]) = (5.0, 6.0, 60.0);
        }
        let mut w = World::new(3, 30, rules);
        for _ in 0..1500 {
            w.step();
        }
        assert!(w.tally.births > 20, "only {} births", w.tally.births);
        assert!(w.agents.iter().any(|a| a.mind.genome.senses.len() != 11), "no genome changed length");
        for a in &w.agents {
            assert_eq!(a.sensed.len(), a.mind.genome.senses.len());
            assert_eq!(a.mind.prospects.len(), a.mind.genome.acts.len());
            assert!(a.energy.is_finite() && a.x.is_finite() && a.percept.free_energy.is_finite());
            assert!(sample(&w.place.wall, a.x, a.y) > -0.5, "inside rock");
            assert!(w.species.iter().any(|s| s.id == a.species));
        }
        assert_eq!(w.species.iter().map(|s| s.count).sum::<usize>(), w.agents.len());
    }

    /// Five thousand births take some 45,000 ticks. After twice as many, a third of the stores have
    /// lost it.
    #[test]
    fn a_way_of_life_that_died_out_sleeps_on() {
        for seed in 0..8 {
            let mut rng = Rng::new(seed);
            let mut bank: Vec<Genome> = (0..BANK).map(|i| if i % 5 == 0 { Genome::vent_founder() } else { Genome::founder() }).collect();
            let mut g = Genome::founder();
            for _ in 0..5_000 {
                g = if rng.f() < 0.02 { Genome::founder() } else { g.bud(None, 1.0, &mut rng).genome };
                bury(&mut bank, &g, &mut rng);
            }
            let sleeping = bank.iter().filter(|b| b.digests(MAT) > 0.6).count();
            assert!(bank.len() == BANK && sleeping > 9, "{sleeping} of {} live on mats", bank.len());
        }
    }

    #[test]
    fn every_founding_kind_starts_with_the_same_number_of_spores() {
        let w = World::new(1, 5, Rules::default());
        let mats = w.bank.iter().filter(|g| g.digests(MAT) > 0.6).count();
        assert!(w.bank.len() == BANK && mats == BANK / 5, "{mats} of {} live on mats", w.bank.len());
    }

    /// Two bodies at rest, the second one right in front of the first one's mouth.
    fn face_to_face(hunter: Genome, prey: Genome) -> World {
        let mut w = World::new(1, 0, Rules::default());
        let mut a = w.hatch(Mind::cast(hunter, 20), 85.0, 96.5, 10.0);
        a.heading = 0.0;
        let front = a.mind.form.nose + 1.5;
        let mut b = w.hatch(Mind::cast(prey, 20), 85.0 + front, 96.5, 20.0);
        for x in [&mut a, &mut b] {
            w.cover(x);
        }
        w.agents.extend([a, b]);
        w
    }

    #[test]
    fn flesh_feeds_a_hunter_whatever_its_colour_and_a_grazer_hardly() {
        for flesh in [0.1, 0.4, 0.7, 0.9] {
            let prey = || {
                let mut g = Genome::vent_founder();
                g.t[FLESH] = flesh;
                g
            };
            let gained = |g: Genome| {
                let mut w = face_to_face(g, prey());
                w.bite(0, 1.0);
                (w.agents[0].energy - 10.0, 20.0 - w.agents[1].energy)
            };
            let (hunter, lost) = gained(Genome::hunter_founder());
            assert!(lost > 1.0 && hunter > 0.6 * lost, "flesh {flesh}: gained {hunter} of {lost}");
            let (grazer, lost) = gained(Genome::founder());
            assert!(lost > 0.0 && grazer < 0.05 * lost, "flesh {flesh}: gained {grazer} of {lost}");
        }
    }

    #[test]
    fn a_hunter_tastes_what_is_at_its_mouth_and_spares_its_own_kind() {
        let hunter = Genome::hunter_founder();
        let taste = |other: Genome| {
            let mut w = face_to_face(hunter.clone(), other);
            w.place.food.iter_mut().for_each(|f| f.fill(0.0));
            let felt = w.sense(0)[0];
            w.bite(0, 1.0);
            (felt, w.agents[1].bitten)
        };
        let (prey, child) = (taste(Genome::founder()), taste(hunter.clone()));
        assert!(prey.0 > 0.5 && prey.1 > 0.0, "{prey:?}");
        assert!(child.0 < 0.2 && child.1 == 0.0, "{child:?}");
    }

    #[test]
    fn a_meal_cannot_be_eaten_over_and_over() {
        // A gut that is not quite made for detritus gets nothing else.
        let mut g = Genome::founder();
        g.enzymes[0] = Enzyme { id: 9, at: DETRITUS + 0.08, breadth: 0.12, share: 1.0 };
        let mut w = World::new(1, 0, Rules::default());
        // Every coat gives way to the grip of its first act.
        w.place.locks = [g.acts[0].grip; COATS];
        w.place.food.iter_mut().for_each(|f| f.fill(0.0));
        let mut a = w.hatch(Mind::cast(g, 20), 85.0, 96.5, 0.0);
        a.settle_on(&w.place);
        w.cover(&mut a);
        let useful = a.organs.diet[1];
        a.ground.iter().for_each(|&k| w.place.food[1][k as usize] = 0.02);
        let there = |w: &World| w.place.food[1].iter().map(|&f| f as f64).sum::<f64>();
        w.agents.push(a);
        let served = there(&w);
        for _ in 0..200 {
            w.graze(0, 1.0);
        }
        let (got, left) = (w.agents[0].energy, there(&w));
        assert!((0.05..0.95).contains(&useful) && left < 0.01 * served, "gut {useful}, left {left} of {served}");
        // Eaten down to nothing, it has fed less than was served, and more than one pass would give.
        assert!(got < useful / (1.0 - EGESTED * (1.0 - useful)) * served * 1.01 && got > useful * served, "{got} of {served} with a gut of {useful}");
    }

    #[test]
    fn a_coat_opens_to_the_right_grip_and_leaks_to_a_wrong_one() {
        let gained = |lock: f64| {
            let mut w = World::new(1, 0, Rules::default());
            w.place.food[0].fill(0.3);
            w.place.locks = [lock; COATS];
            let mut a = w.hatch(Mind::cast(Genome::founder(), 20), 85.0, 96.5, 5.0);
            a.action = FEED;
            w.cover(&mut a);
            w.agents.push(a);
            w.graze(0, 1.0);
            w.agents[0].energy - 5.0
        };
        let (right, near, wrong) = (gained(0.0), gained(1.0 / 6.0), gained(0.5));
        assert!(right > 1.5 * near && near > 1.5 * wrong && wrong > 0.0, "{right} {near} {wrong}");
    }

    /// The point of coats: whoever was born with a grip for each of them has to be wrong before long.
    #[test]
    fn locks_outlast_a_life_but_not_a_line_of_descent() {
        let mut place = Place::new(4);
        let (mut changes, ticks) = (0, 12_000);
        let mut before = place.locks;
        for _ in 0..ticks {
            place.step(1.0);
            changes += (0..COATS).filter(|&k| place.locks[k] != before[k]).count();
            before = place.locks;
        }
        let each = ticks as f64 * COATS as f64 / changes as f64;
        assert!((450.0..1100.0).contains(&each), "every {each} ticks");
        assert!((0..COATS).all(|k| place.coat.iter().filter(|&&c| c as usize == k).count() > W * H / 40), "a coat is missing");
    }

    #[test]
    fn slim_bodies_fit_through_gaps_that_wide_ones_do_not() {
        let mut place = Place::new(1);
        for (k, rock) in place.rock.iter_mut().enumerate() {
            // A wall with a gap of three.
            *rock = (100..103).contains(&(k % W)) && (k / W).abs_diff(96) > 1;
        }
        place.survey();
        let mut w = World::new(1, 0, Rules::default());
        let mut far = |fold, girth| {
            let shoot = Shoot { id: 1, fold, from: 0.5, angle: 0.0, length: 1.0, girth, curl: 0.0 };
            let mind = Mind::cast(Genome { shoots: vec![shoot], ..Genome::founder() }, 40);
            let mut a = w.hatch(mind, 85.0, 96.5, 1.0);
            a.heading = 0.0;
            for _ in 0..60 {
                a.x += 0.6;
                a.settle_on(&place);
            }
            a.x
        };
        let (worm, star) = (far(1.0, 0.1), far(5.0, 0.16));
        assert!(worm > 110.0 && star < 101.0, "worm got to {worm}, star to {star}");
    }

    #[test]
    fn who_holds_on_neither_travels_nor_turns() {
        let moved = |root: f64| {
            let mut g = Genome { acts: vec![Act { id: 1, go: 1.0, turn: 0.5, feed: 0.0, bite: 0.0, grip: 0.0 }], ..Genome::founder() };
            g.t[ROOT] = root;
            let mut w = World::new(1, 0, Rules::default());
            let a = w.hatch(Mind::cast(g, 10), 85.0, 96.5, 1.0);
            w.agents.push(a);
            w.act(0);
            let a = &w.agents[0];
            (length(ring(a.x - a.px, W), ring(a.y - a.py, H)), wrap_angle(a.heading - a.ph).abs())
        };
        let (free, held) = (moved(0.0), moved(1.0));
        assert!(free.0 > 0.2 && free.1 > 0.2, "{free:?}");
        assert!(held.0 < 1e-9 && held.1 < 1e-9, "{held:?}");
    }
}
