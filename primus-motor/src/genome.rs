//! What evolution can change. A genome holds priors and body parts, never behaviours.
//!
//! Three of its parts are lists of genes that can be copied, lost, invented and exchanged: senses,
//! acts and enzymes. The number of channels a mind perceives through and the number of things it
//! can do are therefore as open-ended as the number of its cells.
//!
//! Everything chemical lives on one wheel, 0..1: foods, flesh, scents, receptors and enzymes. It is
//! also the colour wheel on screen, so what an organism is made of can be seen, smelled and eaten.

use crate::math::Rng;

/// Where the foods of the world lie on the wheel.
pub const ALGAE: f64 = 0.36;
pub const DETRITUS: f64 = 0.17;
pub const MAT: f64 = 0.57;
pub const CHEM: [f64; 3] = [ALGAE, DETRITUS, MAT];

/// Shortest way round the wheel.
pub fn apart(a: f64, b: f64) -> f64 {
    let d = a - b;
    (d - d.round()).abs()
}

/// How strongly something tuned to `at` with this breadth responds to `x`.
pub fn match_(x: f64, at: f64, breadth: f64) -> f64 {
    let d = apart(x, at) / breadth;
    (-0.5 * d * d).exp()
}

/// What a receptor responds to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    /// Food of the tuned chemistry under the body.
    Taste,
    /// Slope of the tuned scent along `angle`.
    Scent,
    /// Strength of the tuned scent.
    Whiff,
    /// Closeness of the nearest body of the tuned flesh, signed by its bearing from `angle`.
    Body,
    /// Closeness of that body times how much larger it is.
    Bulk,
    /// Light, felt `reach` away in direction `angle`.
    Light,
    /// What the last moment did to the energy store.
    Gut,
    /// Warmth, felt `reach` away in direction `angle`.
    Warm,
    /// Current along `angle`.
    Flow,
    /// Closeness of rock, felt `reach` away in direction `angle`.
    Wall,
    /// Being bitten.
    Pain,
    /// An inner rhythm whose period grows with `reach`.
    Clock,
}

pub const KINDS: [Kind; 12] = [
    Kind::Taste,
    Kind::Scent,
    Kind::Whiff,
    Kind::Body,
    Kind::Bulk,
    Kind::Light,
    Kind::Gut,
    Kind::Warm,
    Kind::Flow,
    Kind::Wall,
    Kind::Pain,
    Kind::Clock,
];

/// One sensory channel.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
    /// Shared by descent: copies get a new one, so genomes can be aligned.
    pub id: u32,
    pub kind: Kind,
    pub tune: f64,
    /// Breadth of tuning. Wide receptors respond to everything.
    pub focus: f64,
    pub angle: f64,
    pub reach: f64,
    /// Prior width of a receptive field on this channel (small = acute, and dearer).
    pub acuity: f64,
}

/// One thing the body can do in a tick. What it is good for has to be learned.
#[derive(Clone, Copy, Debug)]
pub struct Act {
    pub id: u32,
    pub go: f64,
    pub turn: f64,
    pub feed: f64,
    pub bite: f64,
}

impl Act {
    /// Energy per unit of metabolic mass, relative to merely existing.
    pub fn effort(&self) -> f64 {
        0.6 + 0.34 * self.go * self.go + 0.75 * self.turn.abs() + self.feed + 1.2 * self.bite
    }
}

/// Digests what lies near it on the wheel. Narrow ones do it better.
#[derive(Clone, Copy, Debug)]
pub struct Enzyme {
    pub id: u32,
    pub at: f64,
    pub breadth: f64,
    pub share: f64,
}

/// Traits that are single numbers.
pub const FLESH: usize = 0;
pub const LEAF: usize = 1;
pub const SHELL: usize = 2;
pub const SPINE: usize = 3;
pub const JAW: usize = 4;
pub const WARMTH: usize = 5;
pub const HARDY: usize = 6;
pub const MATURITY: usize = 7;
pub const BROOD: usize = 8;
pub const GIFT: usize = 9;
pub const LEGACY: usize = 10;
pub const PAUSE: usize = 11;
pub const MIXING: usize = 12;
pub const MUTABILITY: usize = 13;
pub const BETA: usize = 14;
pub const ALPHA: usize = 15;
pub const SETPOINT: usize = 16;
pub const TOLERANCE: usize = 17;
pub const IMPATIENCE: usize = 18;
pub const PRECISION: usize = 19;
pub const T: usize = 20;

/// How a trait varies. `Ratio` traits change by a factor, `Step` traits by an amount.
#[derive(Clone, Copy, PartialEq)]
pub enum Vary {
    Wheel,
    Step,
    Ratio,
}

pub struct Trait {
    pub name: &'static str,
    pub founder: f64,
    pub low: f64,
    pub high: f64,
    pub vary: Vary,
    /// Standard deviation of one mutation.
    pub size: f64,
}

const fn t(name: &'static str, founder: f64, low: f64, high: f64, vary: Vary, size: f64) -> Trait {
    Trait { name, founder, low, high, vary, size }
}

pub const TRAITS: [Trait; T] = [
    t("flesh", 0.86, 0.0, 1.0, Vary::Wheel, 0.015),
    // Skin that catches light. It leaves less room for a mouth.
    t("leaf", 0.0, 0.0, 1.0, Vary::Step, 0.04),
    // Keeps teeth out, slows the body down.
    t("shell", 0.0, 0.0, 1.0, Vary::Step, 0.04),
    // Costs whoever bites.
    t("spine", 0.0, 0.0, 1.0, Vary::Step, 0.04),
    t("jaw", 0.1, 0.0, 1.0, Vary::Step, 0.04),
    // The temperature at which living is cheapest, and how far from it one can comfortably go.
    t("warmth", 0.4, 0.0, 1.0, Vary::Step, 0.03),
    t("hardiness", 0.35, 0.08, 1.0, Vary::Ratio, 0.08),
    // Cells a body must have before it buds, buds at a time, energy given to each, how much of
    // the mind goes with them, and the wait before the next brood.
    t("maturity", 16.0, 5.0, 1000.0, Vary::Ratio, 0.08),
    t("brood", 1.0, 1.0, 10.0, Vary::Ratio, 0.10),
    t("gift", 0.6, 0.2, 1.0, Vary::Ratio, 0.06),
    t("legacy", 2.2, 0.3, 12.0, Vary::Ratio, 0.10),
    t("pause", 250.0, 40.0, 5000.0, Vary::Ratio, 0.10),
    // Chance of mixing genes with a close enough relative that happens to touch.
    t("mixing", 0.2, 0.0, 1.0, Vary::Step, 0.05),
    t("mutability", 1.0, 0.2, 6.0, Vary::Ratio, 0.10),
    // Priors of the mind: concentrations for new transitions and for new cells, the energy it
    // expects to have and how strongly, how soon a plan may end, and precision over policies.
    t("openness", 1.0, 0.05, 20.0, Vary::Ratio, 0.10),
    t("growth", 8.0, 0.05, 100.0, Vary::Ratio, 0.15),
    t("setpoint", 0.85, 0.3, 1.0, Vary::Ratio, 0.02),
    t("tolerance", 0.4, 0.05, 1.0, Vary::Ratio, 0.06),
    t("impatience", 0.03, 0.005, 0.5, Vary::Ratio, 0.08),
    t("resolve", 3.0, 0.2, 30.0, Vary::Ratio, 0.08),
];

#[derive(Clone, Debug)]
pub struct Genome {
    pub senses: Vec<Sense>,
    pub acts: Vec<Act>,
    pub enzymes: Vec<Enzyme>,
    pub t: [f64; T],
}

/// A new genome and where each of its senses and acts came from in the mother, so that beliefs can
/// be carried across: `None` is something she did not have.
pub struct Offspring {
    pub genome: Genome,
    pub senses: Vec<Option<usize>>,
    pub acts: Vec<Option<usize>>,
}

impl Genome {
    /// The first cells: nine senses, six acts, one enzyme for algae, no weapons and no defences.
    pub fn founder() -> Self {
        let q = std::f64::consts::FRAC_PI_2;
        let sense = |id, kind, tune, focus, angle, reach, acuity| Sense { id, kind, tune, focus, angle, reach, acuity };
        let act = |id, go, turn, feed| Act { id, go, turn, feed, bite: 0.0 };
        Genome {
            senses: vec![
                sense(1, Kind::Taste, ALGAE, 0.12, 0.0, 0.0, 0.08),
                sense(2, Kind::Scent, ALGAE, 0.12, 0.0, 2.5, 0.10),
                sense(3, Kind::Scent, ALGAE, 0.12, q, 2.5, 0.10),
                sense(4, Kind::Body, 0.0, 1.0, 0.0, 7.0, 0.20),
                sense(5, Kind::Body, 0.0, 1.0, q, 7.0, 0.20),
                sense(6, Kind::Bulk, 0.0, 1.0, 0.0, 7.0, 0.40),
                sense(7, Kind::Light, 0.0, 1.0, 0.0, 0.0, 0.40),
                sense(8, Kind::Gut, 0.0, 1.0, 0.0, 0.0, 0.20),
                sense(9, Kind::Whiff, ALGAE, 0.12, 0.0, 0.0, 0.08),
            ],
            acts: vec![act(1, 0.0, 0.0, 0.0), act(2, 1.5, 0.0, 0.0), act(3, 0.7, 0.7, 0.0), act(4, 0.7, -0.7, 0.0), act(5, 0.0, 0.0, 1.0), act(6, 3.0, 0.0, 0.0)],
            enzymes: vec![Enzyme { id: 1, at: ALGAE, breadth: 0.06, share: 1.0 }],
            t: std::array::from_fn(|i| TRAITS[i].founder),
        }
    }

    /// The same body made for warm vents: it tastes, smells and digests mats instead of algae.
    pub fn vent_founder() -> Self {
        let mut g = Genome::founder();
        for s in g.senses.iter_mut().filter(|s| s.tune == ALGAE) {
            s.tune = MAT;
        }
        g.enzymes[0].at = MAT;
        g.t[FLESH] = 0.70;
        g.t[WARMTH] = 0.60;
        g
    }

    pub fn horizon(&self) -> f64 {
        1.0 - self.t[IMPATIENCE]
    }

    /// Surprise of finding oneself at energy level `e`, in nats: -ln P(e | C) up to a constant.
    pub fn hunger(&self, e: f64) -> f64 {
        0.5 * ((e - self.t[SETPOINT]) / self.t[TOLERANCE]).powi(2)
    }

    /// Share of the energy in a food at `x` that this gut can take up.
    pub fn digests(&self, x: f64) -> f64 {
        let total: f64 = self.enzymes.iter().map(|e| e.share).sum();
        self.enzymes.iter().map(|e| e.share / total * match_(x, e.at, e.breadth) / (1.0 + 6.0 * e.breadth)).sum()
    }

    /// The act this body travels with: the straightest, cheapest way of getting somewhere.
    pub fn gait(&self) -> usize {
        let worth = |a: &Act| a.go * a.turn.cos().max(0.0).powi(4) / a.effort();
        (0..self.acts.len()).max_by(|&i, &j| worth(&self.acts[i]).total_cmp(&worth(&self.acts[j]))).unwrap()
    }

    /// Fastest straight speed in the repertoire.
    pub fn speed(&self) -> f64 {
        self.acts.iter().map(|a| a.go.abs()).fold(0.0, f64::max)
    }

    /// What keeping the organs costs per tick, whatever the body does.
    pub fn upkeep(&self) -> f64 {
        let senses: f64 = self.senses.iter().map(|s| 0.0007 * (1.0 + 0.1 / s.acuity)).sum();
        senses + 0.0005 * self.acts.len() as f64 + 0.0005 * self.enzymes.len() as f64
    }

    /// Bud off a genome: perhaps mixed with a mate's, always slightly mutated. `pace` scales the
    /// mutation rate the genome sets for itself.
    pub fn bud(&self, mate: Option<&Genome>, pace: f64, rng: &mut Rng) -> Offspring {
        let own = |n: usize| (0..n).map(Some);
        let mut senses: Vec<_> = self.senses.iter().copied().zip(own(self.senses.len())).collect();
        let mut acts: Vec<_> = self.acts.iter().copied().zip(own(self.acts.len())).collect();
        let mut enzymes: Vec<_> = self.enzymes.iter().copied().zip(own(self.enzymes.len())).collect();
        let mut t = self.t;
        if let Some(m) = mate {
            mix(&mut senses, &m.senses, |g| g.id, rng);
            mix(&mut acts, &m.acts, |g| g.id, rng);
            mix(&mut enzymes, &m.enzymes, |g| g.id, rng);
            for (x, y) in t.iter_mut().zip(&m.t) {
                if rng.f() < 0.5 {
                    *x = *y;
                }
            }
        }

        let k = pace * t[MUTABILITY];
        for (x, d) in t.iter_mut().zip(&TRAITS) {
            *x = d.mutate(*x, k, rng);
        }
        for (s, _) in senses.iter_mut() {
            s.mutate(k, rng);
        }
        for (a, _) in acts.iter_mut() {
            a.mutate(k, rng);
        }
        for (e, _) in enzymes.iter_mut() {
            e.mutate(k, rng);
        }

        // Genes are copied, lost and, now and then, invented.
        restructure(&mut senses, 0.05 * k, 2, rng, |s, id, rng| {
            s.id = id;
            // A copy is only useful once it differs.
            s.mutate(6.0, rng);
            if rng.f() < 0.25 {
                s.kind = KINDS[rng.below(KINDS.len())];
            }
        });
        if rng.f() < 0.03 * k {
            senses.push((Sense::random(rng), None));
        }
        restructure(&mut acts, 0.05 * k, 2, rng, |a, id, rng| {
            a.id = id;
            a.mutate(6.0, rng);
        });
        restructure(&mut enzymes, 0.05 * k, 1, rng, |e, id, rng| {
            e.id = id;
            e.mutate(6.0, rng);
        });
        if rng.f() < 0.02 * k {
            enzymes.push((Enzyme { id: name(rng), at: rng.f(), breadth: 0.08, share: 0.6 }, None));
        }

        Offspring {
            senses: senses.iter().map(|s| s.1).collect(),
            acts: acts.iter().map(|a| a.1).collect(),
            genome: Genome {
                senses: senses.into_iter().map(|s| s.0).collect(),
                acts: acts.into_iter().map(|a| a.0).collect(),
                enzymes: enzymes.into_iter().map(|e| e.0).collect(),
                t,
            },
        }
    }

    /// How different two genomes are. About 1 separates species.
    pub fn distance(&self, o: &Genome) -> f64 {
        let traits: f64 = (0..T).map(|i| TRAITS[i].distance(self.t[i], o.t[i])).sum::<f64>() / T as f64;
        let senses = unshared(&self.senses, &o.senses, |s| s.id, |a, b| {
            (a.kind != b.kind) as u8 as f64 + 2.0 * apart(a.tune, b.tune) * (a.focus.min(b.focus) < 0.4) as u8 as f64 + (a.angle - b.angle).sin().abs() * 0.5
        });
        let acts = unshared(&self.acts, &o.acts, |a| a.id, |a, b| {
            0.25 * (a.go - b.go).abs() + 0.3 * (a.turn - b.turn).abs() + 0.5 * (a.feed - b.feed).abs() + (a.bite - b.bite).abs()
        });
        // What it eats matters more than how its gut is put together.
        let diet: f64 = (0..12).map(|i| (self.digests(i as f64 / 12.0) - o.digests(i as f64 / 12.0)).abs()).sum::<f64>() / 3.0;
        0.8 * traits + 0.09 * senses + 0.09 * acts + 0.5 * diet
    }

    pub fn encode(&self) -> Vec<f32> {
        let mut v = vec![self.senses.len() as f32, self.acts.len() as f32, self.enzymes.len() as f32];
        v.extend(self.t.map(|x| x as f32));
        for s in &self.senses {
            v.extend([f32::from_bits(s.id), s.kind as u8 as f32]);
            v.extend([s.tune, s.focus, s.angle, s.reach, s.acuity].map(|x| x as f32));
        }
        for a in &self.acts {
            v.push(f32::from_bits(a.id));
            v.extend([a.go, a.turn, a.feed, a.bite].map(|x| x as f32));
        }
        for e in &self.enzymes {
            v.push(f32::from_bits(e.id));
            v.extend([e.at, e.breadth, e.share].map(|x| x as f32));
        }
        v
    }

    /// Returns the genome and how many numbers it took, or `None` if they do not describe one.
    pub fn decode(v: &[f32]) -> Option<(Genome, usize)> {
        let [ns, na, ne] = [0, 1, 2].map(|i| v.get(i).copied().unwrap_or(0.0) as usize);
        let end = 3 + T + 7 * ns + 5 * na + 4 * ne;
        if ns < 1 || na < 1 || ne < 1 || v.len() < end || v[3..3 + T].iter().any(|x| !x.is_finite()) {
            return None;
        }
        let x = |i: usize| v[i] as f64;
        let (a0, e0) = (3 + T + 7 * ns, 3 + T + 7 * ns + 5 * na);
        let g = Genome {
            t: std::array::from_fn(|i| x(3 + i).clamp(TRAITS[i].low, TRAITS[i].high)),
            senses: (0..ns)
                .map(|k| 3 + T + 7 * k)
                .map(|i| Sense { id: v[i].to_bits(), kind: KINDS[(v[i + 1] as usize).min(KINDS.len() - 1)], tune: x(i + 2), focus: x(i + 3), angle: x(i + 4), reach: x(i + 5), acuity: x(i + 6) })
                .collect(),
            acts: (0..na).map(|k| a0 + 5 * k).map(|i| Act { id: v[i].to_bits(), go: x(i + 1), turn: x(i + 2), feed: x(i + 3), bite: x(i + 4) }).collect(),
            enzymes: (0..ne).map(|k| e0 + 4 * k).map(|i| Enzyme { id: v[i].to_bits(), at: x(i + 1), breadth: x(i + 2), share: x(i + 3) }).collect(),
        };
        Some((g, end))
    }
}

impl Trait {
    fn mutate(&self, x: f64, k: f64, rng: &mut Rng) -> f64 {
        let d = k * self.size * rng.normal();
        match self.vary {
            Vary::Wheel => (x + d).rem_euclid(1.0),
            Vary::Step => (x + d).clamp(self.low, self.high),
            Vary::Ratio => (x * d.exp()).clamp(self.low, self.high),
        }
    }

    /// In units of about ten mutations.
    fn distance(&self, a: f64, b: f64) -> f64 {
        0.1 / self.size
            * match self.vary {
                Vary::Wheel => apart(a, b),
                Vary::Step => (a - b).abs(),
                Vary::Ratio => (a / b).ln().abs(),
            }
    }
}

impl Sense {
    fn mutate(&mut self, k: f64, rng: &mut Rng) {
        self.tune = (self.tune + 0.012 * k * rng.normal()).rem_euclid(1.0);
        self.focus = (self.focus * (0.06 * k * rng.normal()).exp()).clamp(0.03, 1.0);
        self.angle = wrap_angle(self.angle + 0.05 * k * rng.normal());
        self.reach = (self.reach + 0.02 * k * rng.normal() * (self.reach + 5.0)).clamp(0.0, 30.0);
        self.acuity = (self.acuity * (0.06 * k * rng.normal()).exp()).clamp(0.04, 2.0);
    }

    fn random(rng: &mut Rng) -> Sense {
        Sense {
            id: name(rng),
            kind: KINDS[rng.below(KINDS.len())],
            tune: rng.f(),
            focus: 0.12,
            angle: wrap_angle(rng.f() * std::f64::consts::TAU),
            reach: 1.0 + 9.0 * rng.f(),
            acuity: 0.2,
        }
    }
}

impl Act {
    fn mutate(&mut self, k: f64, rng: &mut Rng) {
        self.go = (self.go + 0.05 * k * rng.normal()).clamp(-2.0, 5.0);
        self.turn = (self.turn + 0.03 * k * rng.normal()).clamp(-3.0, 3.0);
        self.feed = (self.feed + 0.03 * k * rng.normal()).clamp(0.0, 1.0);
        self.bite = (self.bite + 0.03 * k * rng.normal()).clamp(0.0, 1.0);
    }
}

impl Enzyme {
    fn mutate(&mut self, k: f64, rng: &mut Rng) {
        self.at = (self.at + 0.010 * k * rng.normal()).rem_euclid(1.0);
        self.breadth = (self.breadth * (0.06 * k * rng.normal()).exp()).clamp(0.03, 0.5);
        self.share = (self.share * (0.10 * k * rng.normal()).exp()).clamp(0.05, 20.0);
    }
}

pub fn wrap_angle(a: f64) -> f64 {
    a - std::f64::consts::TAU * (a / std::f64::consts::TAU).round()
}

/// A name nobody has used before, for a gene.
fn name(rng: &mut Rng) -> u32 {
    // Kept to 23 bits plus an exponent, so that the bits also survive a trip through an f32.
    0x3f80_0000 | (rng.next_u64() as u32 & 0x007f_ffff)
}

/// Exchange genes with a mate, aligned by descent.
fn mix<G: Copy>(own: &mut Vec<(G, Option<usize>)>, mate: &[G], id: impl Fn(&G) -> u32, rng: &mut Rng) {
    let had: Vec<u32> = own.iter().map(|g| id(&g.0)).collect();
    for (g, _) in own.iter_mut() {
        if let Some(m) = mate.iter().find(|m| id(m) == id(g)) {
            if rng.f() < 0.5 {
                *g = *m;
            }
        }
    }
    let least = own.len().min(3);
    let mut i = 0;
    while i < own.len() {
        let shared = mate.iter().any(|m| id(m) == id(&own[i].0));
        if !shared && own.len() > least && rng.f() < 0.3 {
            own.remove(i);
        } else {
            i += 1;
        }
    }
    for m in mate {
        if !had.contains(&id(m)) && rng.f() < 0.3 {
            own.push((*m, None));
        }
    }
}

fn restructure<G: Copy>(genes: &mut Vec<(G, Option<usize>)>, p: f64, least: usize, rng: &mut Rng, differ: impl Fn(&mut G, u32, &mut Rng)) {
    if genes.len() > least && rng.f() < p {
        genes.remove(rng.below(genes.len()));
    }
    if rng.f() < p {
        let mut g = genes[rng.below(genes.len())];
        differ(&mut g.0, name(rng), rng);
        genes.push(g);
    }
}

/// Genes without a counterpart, plus how far the counterparts have drifted.
fn unshared<G>(a: &[G], b: &[G], id: impl Fn(&G) -> u32, drift: impl Fn(&G, &G) -> f64) -> f64 {
    let mut d = 0.0;
    let mut shared = 0;
    for x in a {
        if let Some(y) = b.iter().find(|y| id(y) == id(x)) {
            shared += 1;
            d += drift(x, y).min(1.0);
        }
    }
    d + (a.len() + b.len() - 2 * shared) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genomes_survive_encoding() {
        let mut rng = Rng::new(1);
        let mut g = Genome::founder();
        for _ in 0..200 {
            g = g.bud(None, 1.0, &mut rng).genome;
        }
        let mut v = g.encode();
        let n = v.len();
        v.push(7.0);
        let (h, used) = Genome::decode(&v).unwrap();
        assert_eq!(used, n);
        assert!(g.distance(&h) < 1e-4, "{}", g.distance(&h));
        assert!(Genome::decode(&v[..n - 1]).is_none());
    }

    #[test]
    fn genomes_grow_without_a_limit_when_nothing_selects() {
        // Copying and losing balance, inventing tips it: no length is special.
        let mut rng = Rng::new(2);
        let mean = |rng: &mut Rng, births: usize| -> f64 {
            (0..40)
                .map(|_| (0..births).fold(Genome::founder(), |g, _| g.bud(None, 1.0, rng).genome).senses.len() as f64)
                .sum::<f64>()
                / 40.0
        };
        let (short, long) = (mean(&mut rng, 50), mean(&mut rng, 800));
        assert!(long > short + 8.0, "{short} then {long}");
    }

    #[test]
    fn origins_point_at_the_mothers_genes() {
        let mut rng = Rng::new(3);
        let mother = (0..60).fold(Genome::founder(), |g, _| g.bud(None, 1.0, &mut rng).genome);
        let father = (0..60).fold(Genome::founder(), |g, _| g.bud(None, 1.0, &mut rng).genome);
        for _ in 0..200 {
            let c = mother.bud(Some(&father), 1.0, &mut rng);
            assert_eq!(c.senses.len(), c.genome.senses.len());
            assert_eq!(c.acts.len(), c.genome.acts.len());
            for (s, from) in c.genome.senses.iter().zip(&c.senses) {
                match from {
                    Some(i) => assert!(mother.senses[*i].id == s.id || mother.senses.iter().chain(&father.senses).all(|m| m.id != s.id)),
                    None => assert!(mother.senses.iter().all(|m| m.id != s.id)),
                }
            }
        }
    }

    #[test]
    fn specialists_digest_better_and_guts_are_finite() {
        let mut g = Genome::founder();
        let broad = g.digests(ALGAE);
        g.enzymes[0].breadth = 0.03;
        assert!(g.digests(ALGAE) > broad);
        let alone = g.digests(ALGAE);
        g.enzymes.push(Enzyme { id: 2, at: DETRITUS, breadth: 0.04, share: 1.0 });
        assert!(g.digests(ALGAE) < 0.6 * alone && g.digests(DETRITUS) > 0.3);
    }
}
