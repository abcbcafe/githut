//! Bodies in a place. The world knows physics, metabolism and heredity and nothing about minds:
//! agents hand it an act, it hands them back sensations. Energy comes in as light and heat and goes
//! out as metabolism; everything in between is somebody's food.

use crate::genome::*;
use crate::math::Rng;
use crate::mind::*;
use crate::place::*;

/// Energy a cell is made of, and the part of it that comes back when it dies.
pub const CELL_COST: f64 = 0.15;
const CELL_YIELD: f64 = 0.1;
/// Energy per tick and unit of metabolic mass: what living costs, what a mouthful brings, what a
/// bite takes, what a leaf catches in full sun. Acts multiply the first by their effort.
const BURN: f64 = 0.006;
const MOUTHFUL: f64 = 0.1;
const BITE: f64 = 0.2;
const LEAF_GAIN: f64 = 0.06;
/// Leaves need what the dead leave behind: detritus used per unit of energy made, and the density
/// at which they work at half speed.
const FERTILISER: f64 = 0.3;
const HALF: f64 = 0.08;
/// Storage a body has before it has any cells to speak of.
const YOLK: f64 = 12.0;
/// How far a drifting body goes per unit of current.
const DRAG: f64 = 0.25;
/// Genetic distance beyond which two bodies are called different species and no longer mix.
pub const SPECIES: f64 = 0.75;
/// Dormant spores: how many there are, the chance that a newborn's genome replaces one of them, and
/// how often one drifts in and hatches somewhere even in good times.
pub const BANK: usize = 96;
pub const BURIAL: f64 = 0.1;
const HATCHING: u64 = 300;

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
        Rules { sunlight: 1.0, curiosity: 1.0, growth: true, breeding: true, mutation: 1.0, immortal: false, floor: 20, ceiling: 240, founders: vec![Genome::founder(), Genome::vent_founder()] }
    }
}

/// What a genome amounts to in a body, worked out once at birth.
pub struct Organs {
    /// Response of each sense to the scent bins and to the foods.
    receptors: Vec<[f32; BINS]>,
    tastes: Vec<[f64; 3]>,
    /// Share of each food's energy this gut can use.
    pub diet: [f64; 3],
    pub upkeep: f64,
    efforts: Vec<f64>,
}

impl Organs {
    fn new(g: &Genome) -> Self {
        // Armour, weapons, leaves and tolerance all have to be carried around.
        let frame = 1.0 + 0.25 * g.t[SHELL] + 0.12 * g.t[SPINE] + 0.12 * g.t[JAW] + 0.08 * g.t[LEAF] + 0.3 * (g.t[HARDY] - 0.35);
        Organs {
            receptors: g.senses.iter().map(|s| receptor(s.tune, s.focus)).collect(),
            tastes: g.senses.iter().map(|s| CHEM.map(|c| match_(c, s.tune, s.focus))).collect(),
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
    /// Control condition: this agent and its offspring act by dice instead of inference.
    pub dice: bool,
    /// Yardstick: hard-coded forager that follows its nose and eats. No agent is ever born this way.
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
    pub fn radius(&self) -> f64 {
        0.34 * (self.size() as f64).sqrt() + 0.35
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
        };
        for i in 0..founders {
            w.spore(w.rules.founders[i % w.rules.founders.len()].clone());
        }
        w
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
        self.agents.push(a);
        self.agents.last_mut().unwrap()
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
            dice: false,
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
        let a = &self.agents[i];
        let p = &self.place;
        let r = a.radius();
        let mut under = [0.0f64; 3];
        let mut n = 0.0;
        disc(a.x, a.y, r, |k| {
            for (u, f) in under.iter_mut().zip(&p.food) {
                *u += f[k] as f64;
            }
            n += 1.0;
        });
        under.iter_mut().for_each(|u| *u /= f64::max(n, 1.0));

        // Every body within the longest reach.
        let senses = &a.mind.genome.senses;
        let far = senses.iter().filter(|s| matches!(s.kind, Kind::Body | Kind::Bulk)).map(|s| s.reach).fold(0.0, f64::max);
        let mut near: Vec<(f64, f64, &Agent)> = Vec::new();
        for (j, b) in self.agents.iter().enumerate() {
            let (dx, dy) = (ring(b.x - a.x, W), ring(b.y - a.y, H));
            let gap = far + r + b.radius();
            if j != i && dx.abs() < gap && dy.abs() < gap {
                let d = dx.hypot(dy);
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
                    let density: f64 = (0..3).map(|k| a.organs.tastes[d][k] * under[k]).sum();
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
        let sensed: Vec<Obs> = (0..self.agents.len()).map(|i| self.sense(i)).collect();
        let tick = self.tick() as u32 + 1;
        for (a, o) in self.agents.iter_mut().zip(sensed) {
            a.bitten = 0.0;
            think(a, o, &self.rules, tick, &mut self.rng);
        }

        // 2. The place goes on, and acts meet it.
        for a in &self.agents {
            self.place.emit(a.x, a.y, a.radius(), a.mind.genome.t[FLESH]);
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

    fn act(&mut self, i: usize) {
        let a = &mut self.agents[i];
        (a.px, a.py, a.ph) = (a.x, a.y, a.heading);
        a.fed = 0.0;
        let act = a.act();
        a.heading = wrap_angle(a.heading + act.turn);
        let go = act.go * (1.0 - 0.5 * a.mind.genome.t[SHELL]);
        let (u, v) = self.place.current(a.x, a.y);
        let (dx, dy) = (go * a.heading.cos() + DRAG * u, go * a.heading.sin() + DRAG * v);
        let r = a.radius();
        // Near rock, move in short steps so that nothing is jumped over.
        let steps = if sample(&self.place.wall, a.x, a.y) > r + go.abs() + 1.5 { 1 } else { go.abs().ceil().max(1.0) as usize };
        for _ in 0..steps {
            a.x = wrap(a.x + dx / steps as f64, W);
            a.y = wrap(a.y + dy / steps as f64, H);
            (a.x, a.y) = self.place.clear_of_rock(a.x, a.y, r);
        }
        let leaf = a.mind.genome.t[LEAF];
        if leaf > 0.02 {
            let canopy = &mut self.place.canopy;
            disc(a.x, a.y, r, |k| canopy[k] += leaf as f32);
        }
        if act.feed > 0.01 {
            self.graze(i, act.feed);
        }
        if act.bite > 0.01 {
            self.bite(i, act.bite);
        }
    }

    /// Eat what is underneath, preferring what the gut can use. What it cannot use passes through.
    fn graze(&mut self, i: usize, effort: f64) {
        let a = &mut self.agents[i];
        let (x, y, r, diet) = (a.x, a.y, a.radius(), a.organs.diet);
        let mouth = MOUTHFUL * a.mass() * effort * (1.0 - 0.7 * a.mind.genome.t[LEAF]) / (1.0 + 0.4 * a.act().go.abs());
        let want = mouth.min(a.capacity() - a.energy).max(0.0);
        let mut there = [0.0f64; 3];
        let mut n = 0.0;
        let food = &mut self.place.food;
        disc(x, y, r, |k| {
            for (t, f) in there.iter_mut().zip(food.iter()) {
                *t += f[k] as f64;
            }
            n += 1.0;
        });
        let appeal: f64 = (0..3).map(|k| diet[k] * there[k]).sum();
        if appeal < 1e-9 {
            return;
        }
        let mut waste = 0.0;
        for k in 0..3 {
            let got = (want * diet[k] * there[k] / appeal).min(0.6 * there[k]);
            if got <= 0.0 {
                continue;
            }
            let left = (1.0 - got / there[k]) as f32;
            disc(x, y, r, |c| food[k][c] *= left);
            a.gain(diet[k] * got, k);
            waste += (1.0 - diet[k]) * got;
        }
        self.place.drop_food(1, x, y, r, waste / n);
    }

    /// Take a piece out of the body in front of the mouth, whoever it is.
    fn bite(&mut self, i: usize, effort: f64) {
        let a = &self.agents[i];
        let r = a.radius();
        let (mx, my) = (a.x + (r + 0.3) * a.heading.cos(), a.y + (r + 0.3) * a.heading.sin());
        let prey = (0..self.agents.len()).find(|&j| {
            let b = &self.agents[j];
            j != i && ring(b.x - mx, W).hypot(ring(b.y - my, H)) < b.radius() + 0.4
        });
        let Some(j) = prey else { return };
        let g = &a.mind.genome;
        let (jaw, shell, spine) = (g.t[JAW], self.agents[j].mind.genome.t[SHELL], self.agents[j].mind.genome.t[SPINE]);
        let through = (1.0 - shell * (1.0 - 0.5 * jaw)).max(0.05);
        let taken = (BITE * a.mass() * effort * (0.5 + 1.5 * jaw) * through).min(self.agents[j].energy);
        let used = g.digests(self.agents[j].mind.genome.t[FLESH]);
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
        self.place.drop_food(1, x, y, 1.0, (taken - eaten + hurt) / 4.0);
    }

    /// Bodies are soft but they do not pass through each other.
    fn jostle(&mut self) {
        for i in 0..self.agents.len() {
            for j in i + 1..self.agents.len() {
                let (a, b) = (&self.agents[i], &self.agents[j]);
                let (dx, dy) = (ring(b.x - a.x, W), ring(b.y - a.y, H));
                if dx.abs() > 30.0 || dy.abs() > 30.0 {
                    continue;
                }
                let reach = a.radius() + b.radius();
                let d = dx.hypot(dy).max(1e-3);
                if d < reach {
                    let push = 0.35 * (reach - d) / d;
                    let (ma, mb) = (a.size() as f64 + 1.0, b.size() as f64 + 1.0);
                    let (ka, kb) = (mb / (ma + mb), ma / (ma + mb));
                    for (n, k) in [(i, -ka), (j, kb)] {
                        let a = &mut self.agents[n];
                        a.x = wrap(a.x + push * k * dx, W);
                        a.y = wrap(a.y + push * k * dy, H);
                    }
                }
            }
        }
        for a in self.agents.iter_mut() {
            (a.x, a.y) = self.place.clear_of_rock(a.x, a.y, a.radius());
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
                disc(a.x, a.y, a.radius(), |k| {
                    light += (sun[k] / canopy[k].max(1.0)) as f64;
                    rot += soil[k] as f64;
                    n += 1.0;
                });
                let rich = rot / (rot + HALF * n);
                let made = LEAF_GAIN * self.rules.sunlight * a.mass() * leaf * rich * light / f64::max(n, 1.0);
                let made = made.min((a.capacity() - a.energy).max(0.0)).min(rot / FERTILISER);
                if made > 0.0 {
                    let left = (1.0 - FERTILISER * made / rot) as f32;
                    disc(a.x, a.y, a.radius(), |k| soil[k] *= left);
                }
                a.gain(made, 4);
                self.place.income += (1.0 - FERTILISER) * made;
            }
            let g = &a.mind.genome;
            let chill = (sample(&self.place.warmth, a.x, a.y) - g.t[WARMTH]) / g.t[HARDY];
            let strain = 1.0 + (chill * chill).min(3.0);
            let burn = if self.rules.immortal { 0.0 } else { strain * BURN * a.mass() * a.organs.efforts[a.action] + a.organs.upkeep };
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
        self.agents.append(&mut children);

        // Death is running out of energy; what is left of the body becomes detritus.
        let (place, tally) = (&mut self.place, &mut self.tally);
        self.agents.retain(|a| {
            if a.energy > 0.0 {
                return true;
            }
            let r = a.radius() + 0.5;
            let mut n = 0.0;
            disc(a.x, a.y, r, |_| n += 1.0);
            place.drop_food(1, a.x, a.y, r, CELL_COST * a.size() as f64 / f64::max(n, 1.0));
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
        let cost = energy + CELL_COST * keep as f64;
        let brood = (g.t[BROOD].round()).min((0.6 * a.energy / cost).floor()) as usize;
        if brood == 0 {
            return;
        }
        let (x, y, r, heading, pause) = (a.x, a.y, a.radius(), a.heading, g.t[PAUSE]);
        for _ in 0..brood {
            let a = &self.agents[i];
            let g = &a.mind.genome;
            let mate = if self.rng.f() < g.t[MIXING] {
                let close = |b: &&Agent| b.id != a.id && ring(b.x - x, W).hypot(ring(b.y - y, H)) < r + b.radius() + 3.0;
                self.agents.iter().filter(close).map(|b| &b.mind.genome).find(|m| m.distance(g) < SPECIES)
            } else {
                None
            };
            let heir = g.bud(mate, self.rules.mutation, &mut self.rng);
            let mind = a.mind.bud(keep, self.place.tick as u32, heir);
            let away = heading + std::f64::consts::PI + 0.8 * self.rng.normal();
            let d = r + 3.0;
            let (cx, cy) = self.place.clear_of_rock(wrap(x + d * away.cos(), W), wrap(y + d * away.sin(), H), 1.5);
            let (parent, mother, generation, dice, mark) = (a.id, a.species, a.generation + 1, a.dice, a.mark);
            let species = self.classify(&mind.genome, mother);
            if self.bank.len() < BANK {
                self.bank.push(mind.genome.clone());
            } else if self.rng.f() < BURIAL {
                let k = self.rng.below(BANK);
                self.bank[k] = mind.genome.clone();
            }
            let mut child = self.hatch(mind, cx, cy, energy);
            (child.parent, child.species, child.generation, child.dice, child.mark) = (parent, species, generation, dice, mark);
            (child.heading, child.ph) = (away, away);
            children.push(child);
            self.agents[i].energy -= cost;
            self.agents[i].children += 1;
            self.tally.births += 1;
        }
        self.agents[i].rest_until = self.place.tick + pause as u64;
    }
}

/// One turn of the loop that the whole simulator exists for:
/// sense, minimise free energy (infer, learn, grow, simplify), then choose the action with the
/// least expected free energy.
fn think(a: &mut Agent, o: Obs, rules: &Rules, tick: u32, rng: &mut Rng) {
    // Growing is paid for in energy; a body will not spend its last reserves on it.
    let purse = |a: &Agent| {
        if rules.growth {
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
    } else if a.dice {
        rng.below(a.mind.acts())
    } else {
        a.mind.act(a.fraction(), rules.curiosity, rng)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(w.agents.iter().any(|a| a.mind.genome.senses.len() != 9), "no genome changed length");
        for a in &w.agents {
            assert_eq!(a.sensed.len(), a.mind.genome.senses.len());
            assert_eq!(a.mind.prospects.len(), a.mind.genome.acts.len());
            assert!(a.energy.is_finite() && a.x.is_finite() && a.percept.free_energy.is_finite());
            assert!(sample(&w.place.wall, a.x, a.y) > -0.5, "inside rock");
            assert!(w.species.iter().any(|s| s.id == a.species));
        }
        assert_eq!(w.species.iter().map(|s| s.count).sum::<usize>(), w.agents.len());
    }
}
