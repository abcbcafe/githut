//! What evolution can change. A genome holds priors and body parts, never behaviours.
//!
//! Four of its parts are lists of genes that can be copied, lost, invented and exchanged: senses,
//! acts, enzymes and shoots. The number of channels a mind perceives through, the number of things
//! it can do and the intricacy of its body are therefore as open-ended as the number of its cells.
//!
//! Everything chemical lives on one wheel, 0..1: foods, flesh, scents, receptors and enzymes. It is
//! also the colour wheel on screen, so what an organism is made of can be seen, smelled and eaten.

use crate::math::Rng;

/// Where the foods of the world lie on the wheel.
pub const ALGAE: f64 = 0.36;
pub const DETRITUS: f64 = 0.17;
pub const MAT: f64 = 0.57;
pub const CHEM: [f64; 3] = [ALGAE, DETRITUS, MAT];
/// What every body stores its energy as, whatever its skin smells of. Flesh used to be as varied
/// inside as outside, and then a hunter could digest only the few neighbours its gut happened to match.
/// It lies close to detritus, which is mostly dead bodies: a gut for carrion is half a gut for flesh.
/// So a scavenger's first clumsy bite already pays. Further away it did not, and selection removed
/// every bite before a gut for flesh could follow.
pub const MEAT: f64 = 0.12;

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
    /// Food of the tuned chemistry under the body, or a body within reach of the mouth.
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
    /// Which coat the food here wears, as a wave around the wheel. Two of these tell all coats apart.
    Coat,
}

pub const KINDS: [Kind; 13] = [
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
    Kind::Coat,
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
///
/// Bodies are symmetric, and so is what they can do: a gene for an act that turns is expressed twice,
/// once to either side, with the same id. An act without a turn is exactly straight.
#[derive(Clone, Copy, Debug)]
pub struct Act {
    pub id: u32,
    pub go: f64,
    pub turn: f64,
    pub feed: f64,
    pub bite: f64,
    /// How the mouth takes hold when it feeds. Every coat gives way to one grip, and which one
    /// changes too often for genes to keep up: they can only supply a choice of grips.
    pub grip: f64,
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

/// One order of branching in the body plan. The first shoot grows from the middle of the body: one
/// of them is an axis with the head at its front, two are mirror images, more are arms all around. Every later shoot grows
/// in pairs on each copy of the one before it, so that copying a gene turns a star into a feathered
/// star. The body plan is only a place for cells to gather; how many there are is up to the mind.
#[derive(Clone, Copy, Debug)]
pub struct Shoot {
    pub id: u32,
    /// How many arms, or how many pairs along the parent. Rounded.
    pub fold: f64,
    /// Where along the parent the first pair sits.
    pub from: f64,
    /// Angle to the parent, or of the whole body to its heading.
    pub angle: f64,
    /// Length, relative to the other shoots.
    pub length: f64,
    /// Thickness, relative to its length.
    pub girth: f64,
    /// Total bend from base to tip. A full turn closes a ring, more make a spiral.
    pub curl: f64,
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
/// How firmly the body holds on to the ground.
pub const ROOT: usize = 20;
/// How far the young are cast.
pub const CAST: usize = 21;
/// Chance that a child stays attached to its mother.
pub const CLING: usize = 22;
/// Distance between cells.
pub const LOOSE: usize = 23;
/// Markings: stripes per body, and their place on the colour wheel relative to the flesh. Nothing
/// in the world responds to them, so they drift, and show who is related to whom.
pub const BANDS: usize = 24;
pub const DYE: usize = 25;
/// How many ticks it takes for what an act was found to do to be half forgotten, or nearly so (a
/// factor of e). It is the mind's own estimate of how fast the world changes.
pub const MEMORY: usize = 26;
/// How much finding out where one is, and what follows what, counts for its own sake. At 1 the mind
/// follows the textbook.
pub const WONDER: usize = 27;
/// How much finding out what acts do for the body counts, in units of the free energy it should save
/// this body by itself. Daughters inherit what was learned, so more than 1 can pay.
pub const CURIOSITY: usize = 28;
pub const T: usize = 29;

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
    t("setpoint", 0.95, 0.3, 1.0, Vary::Ratio, 0.02),
    t("tolerance", 0.05, 0.005, 1.0, Vary::Ratio, 0.06),
    t("impatience", 0.03, 0.005, 0.5, Vary::Ratio, 0.08),
    t("resolve", 4.0, 0.2, 100.0, Vary::Ratio, 0.08),
    t("root", 0.0, 0.0, 1.0, Vary::Step, 0.04),
    t("cast", 3.0, 0.5, 60.0, Vary::Ratio, 0.10),
    t("cling", 0.0, 0.0, 1.0, Vary::Step, 0.04),
    t("looseness", 1.0, 0.85, 1.7, Vary::Ratio, 0.025),
    t("bands", 0.0, 0.0, 6.0, Vary::Step, 0.20),
    t("dye", 0.0, 0.0, 1.0, Vary::Wheel, 0.03),
    t("memory", 400.0, 20.0, 20000.0, Vary::Ratio, 0.12),
    t("wonder", 0.0, 0.0, 1.0, Vary::Step, 0.04),
    t("curiosity", 1.0, 0.01, 100.0, Vary::Ratio, 0.12),
];

#[derive(Clone, Debug)]
pub struct Genome {
    pub senses: Vec<Sense>,
    pub acts: Vec<Act>,
    pub enzymes: Vec<Enzyme>,
    pub shoots: Vec<Shoot>,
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
    /// The first cells: a drop with eleven senses, six acts, one of them feeding with a choice of
    /// three grips, one enzyme for algae, no weapons and no defences.
    pub fn founder() -> Self {
        let q = std::f64::consts::FRAC_PI_2;
        let sense = |id, kind, tune, focus, angle, reach, acuity| Sense { id, kind, tune, focus, angle, reach, acuity };
        let act = |id, go, turn, feed| Act { id, go, turn, feed, bite: 0.0, grip: 0.0 };
        let grip = |id, grip| Act { id, go: 0.0, turn: 0.0, feed: 1.0, bite: 0.0, grip };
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
                sense(10, Kind::Coat, 0.0, 1.0, 0.0, 0.0, 0.20),
                sense(11, Kind::Coat, 0.25, 1.0, 0.0, 0.0, 0.20),
            ],
            acts: vec![act(1, 0.0, 0.0, 0.0), act(2, 1.5, 0.0, 0.0), act(3, 0.7, 0.7, 0.0), act(3, 0.7, -0.7, 0.0), act(4, 0.0, 0.0, 1.0), act(5, 3.0, 0.0, 0.0), grip(7, 1.0 / 3.0), grip(8, 2.0 / 3.0)],
            enzymes: vec![Enzyme { id: 1, at: ALGAE, breadth: 0.06, share: 1.0 }],
            shoots: vec![Shoot { id: 1, fold: 1.0, from: 0.5, angle: 0.0, length: 1.0, girth: 0.9, curl: 0.0 }],
            t: std::array::from_fn(|i| TRAITS[i].founder),
        }
    }

    /// A worm made for warm vents: it tastes, smells and digests mats instead of algae.
    pub fn vent_founder() -> Self {
        let mut g = Genome::founder();
        for s in g.senses.iter_mut().filter(|s| s.tune == ALGAE) {
            s.tune = MAT;
        }
        g.enzymes[0].at = MAT;
        g.shoots[0].girth = 0.1;
        g.t[FLESH] = 0.70;
        g.t[WARMTH] = 0.60;
        g
    }

    /// A rosette that holds on to the ground, lives on light and throws its young into the water.
    /// Its flesh is green enough for the gut of an algae-eater.
    pub fn leafy_founder() -> Self {
        let mut g = Genome::founder();
        g.shoots[0] = Shoot { id: 2, fold: 5.0, from: 0.5, angle: 0.0, length: 1.0, girth: 0.16, curl: 0.0 };
        g.t[FLESH] = 0.42;
        g.t[LEAF] = 0.5;
        g.t[ROOT] = 0.8;
        g.t[CAST] = 18.0;
        // Who stays in one place meets few situations, and stays small.
        g.t[MATURITY] = 8.0;
        g
    }

    /// A loose crescent with trailing threads that eats what the dead leave behind, and hardly
    /// anything else. Some of its young stay attached.
    pub fn drifter_founder() -> Self {
        let mut g = Genome::founder();
        for s in g.senses.iter_mut().filter(|s| s.tune == ALGAE) {
            s.tune = DETRITUS;
        }
        g.enzymes = vec![Enzyme { id: 2, at: 0.19, breadth: 0.08, share: 1.0 }];
        g.shoots = vec![
            Shoot { id: 3, fold: 2.0, from: 0.5, angle: 0.0, length: 1.0, girth: 0.25, curl: 1.9 },
            Shoot { id: 4, fold: 1.0, from: 0.9, angle: 0.3, length: 1.2, girth: 0.05, curl: -0.4 },
        ];
        g.t[FLESH] = 0.04;
        g.t[LOOSE] = 1.35;
        g.t[CLING] = 0.3;
        g
    }

    /// A finned dart with jaws that lives on other bodies. It has only the senses a hunter needs: with
    /// fewer to tell apart there are fewer situations to learn, and it has to learn before it starves.
    pub fn hunter_founder() -> Self {
        let mut g = Genome::founder();
        g.senses.retain(|s| matches!(s.kind, Kind::Taste | Kind::Body | Kind::Gut));
        g.senses[0].tune = MEAT;
        g.acts.retain(|a| a.feed < 0.5);
        g.acts.push(Act { id: 6, go: 1.2, turn: 0.0, feed: 0.0, bite: 1.0, grip: 0.0 });
        g.enzymes = vec![Enzyme { id: 3, at: MEAT, breadth: 0.06, share: 1.0 }];
        g.shoots = vec![
            Shoot { id: 5, fold: 1.0, from: 0.5, angle: 0.0, length: 1.8, girth: 0.25, curl: 0.0 },
            Shoot { id: 6, fold: 1.0, from: 0.2, angle: 0.9, length: 0.8, girth: 0.15, curl: 0.0 },
        ];
        g.t[FLESH] = 0.97;
        g.t[JAW] = 0.6;
        g.t[MATURITY] = 8.0;
        g.t[PAUSE] = 100.0;
        g
    }

    /// The first cells of five ways of life. The plate is seeded with them in turn; what they
    /// become is up to selection.
    pub fn founders() -> Vec<Self> {
        vec![Genome::founder(), Genome::vent_founder(), Genome::leafy_founder(), Genome::drifter_founder(), Genome::hunter_founder()]
    }

    /// The same creature with a body plan, a texture and stripes drawn at random.
    pub fn reshaped(mut self, rng: &mut Rng) -> Self {
        // As many with one axis as with mirror halves or with many arms.
        let fold = [1, 2, 3 + rng.below(6)][rng.below(3)] as f64;
        let thickest: f64 = if fold < 2.0 { 0.9 } else { 0.35 };
        let girth = 0.06 * (thickest / 0.06).powf(rng.f());
        // Thick limbs cannot curl far.
        let curl = 0.25 / girth.max(0.06) * rng.normal();
        self.shoots = vec![Shoot { id: name(rng), fold, from: rng.f(), angle: 0.0, length: 1.0, girth, curl: curl.clamp(-12.0, 12.0) }];
        for _ in 0..rng.below(3) {
            self.shoots.push(Shoot::random(rng));
        }
        self.t[LOOSE] = 0.9 + 0.5 * rng.f();
        self.t[BANDS] = (2.5 * rng.f() - 0.5).max(0.0);
        self.t[DYE] = rng.f();
        self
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
        let mut acts = one_sided(&self.acts);
        let mut enzymes: Vec<_> = self.enzymes.iter().copied().zip(own(self.enzymes.len())).collect();
        let mut shoots: Vec<_> = self.shoots.iter().copied().zip(own(self.shoots.len())).collect();
        let mut t = self.t;
        if let Some(m) = mate {
            mix(&mut senses, &m.senses, |g| g.id, rng);
            let theirs: Vec<_> = one_sided(&m.acts).into_iter().map(|a| a.0).collect();
            mix(&mut acts, &theirs, |g| g.id, rng);
            mix(&mut enzymes, &m.enzymes, |g| g.id, rng);
            mix(&mut shoots, &m.shoots, |g| g.id, rng);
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
        for (s, _) in shoots.iter_mut() {
            s.mutate(k, rng);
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
            // Another grip is the commonest use for a second way of feeding.
            if rng.f() < 0.5 {
                a.grip = rng.f();
            }
            if rng.f() < 0.25 {
                a.turn = if a.turn > 0.0 { 0.0 } else { LEAST_TURN + rng.f() };
            }
        });
        if rng.f() < 0.03 * k {
            acts.push((Act::random(rng), None));
        }
        let acts = self.both_sides(acts);
        restructure(&mut enzymes, 0.05 * k, 1, rng, |e, id, rng| {
            e.id = id;
            e.mutate(6.0, rng);
        });
        if rng.f() < 0.02 * k {
            enzymes.push((Enzyme { id: name(rng), at: rng.f(), breadth: 0.08, share: 0.6 }, None));
        }
        restructure(&mut shoots, 0.04 * k, 1, rng, |s, id, rng| {
            s.id = id;
            s.length *= 0.6;
            s.mutate(6.0, rng);
        });
        if rng.f() < 0.02 * k {
            shoots.push((Shoot::random(rng), None));
        }
        // Now and then a body part appears a different number of times, or takes another course.
        if rng.f() < 0.04 * k {
            let i = rng.below(shoots.len());
            let s = &mut shoots[i].0;
            match rng.below(4) {
                0 | 1 => s.fold = 1.0 + rng.below(8) as f64,
                2 => s.curl = 4.0 * rng.normal(),
                _ => (s.length, s.girth) = (0.4 * (2.5 * rng.f()).exp(), 0.04 * (3.0 * rng.f()).exp()),
            }
        }

        Offspring {
            senses: senses.iter().map(|s| s.1).collect(),
            acts: acts.iter().map(|a| a.1).collect(),
            genome: Genome {
                senses: senses.into_iter().map(|s| s.0).collect(),
                acts: acts.into_iter().map(|a| a.0).collect(),
                enzymes: enzymes.into_iter().map(|e| e.0).collect(),
                shoots: shoots.into_iter().map(|s| s.0).collect(),
                t,
            },
        }
    }

    /// The acts that these genes stand for, and which of its mother's acts each one was.
    fn both_sides(&self, genes: Vec<(Act, Option<usize>)>) -> Vec<(Act, Option<usize>)> {
        let mut acts = Vec::with_capacity(2 * genes.len());
        for (a, from) in genes {
            acts.push((a, from));
            if a.turn > 0.0 {
                let other = |i: usize| (0..self.acts.len()).find(|&j| j != i && self.acts[j].id == self.acts[i].id);
                acts.push((Act { turn: -a.turn, ..a }, from.and_then(other)));
            }
        }
        acts
    }

    /// How different two genomes are. About 1 separates species.
    pub fn distance(&self, o: &Genome) -> f64 {
        let traits: f64 = (0..T).map(|i| TRAITS[i].distance(self.t[i], o.t[i])).sum::<f64>();
        let senses = unshared(&self.senses, &o.senses, |s| s.id, |a, b| {
            (a.kind != b.kind) as u8 as f64 + 2.0 * apart(a.tune, b.tune) * (a.focus.min(b.focus) < 0.4) as u8 as f64 + (a.angle - b.angle).sin().abs() * 0.5
        });
        let genes = |g: &Genome| one_sided(&g.acts).into_iter().map(|a| a.0).collect::<Vec<_>>();
        let acts = unshared(&genes(self), &genes(o), |a| a.id, |a, b| {
            0.25 * (a.go - b.go).abs() + 0.3 * (a.turn - b.turn).abs() + 0.5 * (a.feed - b.feed).abs() + (a.bite - b.bite).abs() + 2.0 * a.feed.min(b.feed) * apart(a.grip, b.grip)
        });
        // What it eats matters more than how its gut is put together.
        let diet: f64 = (0..12).map(|i| (self.digests(i as f64 / 12.0) - o.digests(i as f64 / 12.0)).abs()).sum::<f64>() / 3.0;
        let shape = unshared(&self.shoots, &o.shoots, |s| s.id, |a, b| {
            0.15 * (a.fold - b.fold).abs() + 0.3 * (a.length / b.length).ln().abs() + 0.3 * (a.girth / b.girth).ln().abs() + 0.08 * (a.curl - b.curl).abs()
        });
        0.04 * traits + 0.09 * senses + 0.09 * acts + 0.22 * shape + 0.5 * diet
    }

    pub fn encode(&self) -> Vec<f32> {
        let mut v = vec![self.senses.len() as f32, self.acts.len() as f32, self.enzymes.len() as f32, self.shoots.len() as f32];
        v.extend(self.t.map(|x| x as f32));
        for s in &self.senses {
            v.extend([f32::from_bits(s.id), s.kind as u8 as f32]);
            v.extend([s.tune, s.focus, s.angle, s.reach, s.acuity].map(|x| x as f32));
        }
        for a in &self.acts {
            v.push(f32::from_bits(a.id));
            v.extend([a.go, a.turn, a.feed, a.bite, a.grip].map(|x| x as f32));
        }
        for e in &self.enzymes {
            v.push(f32::from_bits(e.id));
            v.extend([e.at, e.breadth, e.share].map(|x| x as f32));
        }
        for s in &self.shoots {
            v.push(f32::from_bits(s.id));
            v.extend([s.fold, s.from, s.angle, s.length, s.girth, s.curl].map(|x| x as f32));
        }
        v
    }

    /// Returns the genome and how many numbers it took, or `None` if they do not describe one.
    pub fn decode(v: &[f32]) -> Option<(Genome, usize)> {
        let [ns, na, ne, nb] = [0, 1, 2, 3].map(|i| v.get(i).copied().unwrap_or(0.0) as usize);
        let s0 = 4 + T;
        let a0 = s0 + 7 * ns;
        let e0 = a0 + 6 * na;
        let b0 = e0 + 4 * ne;
        let end = b0 + 7 * nb;
        if ns < 1 || na < 1 || ne < 1 || nb < 1 || v.len() < end || v[4..s0].iter().any(|x| !x.is_finite()) {
            return None;
        }
        let x = |i: usize| v[i] as f64;
        let g = Genome {
            t: std::array::from_fn(|i| x(4 + i).clamp(TRAITS[i].low, TRAITS[i].high)),
            senses: (0..ns)
                .map(|k| s0 + 7 * k)
                .map(|i| Sense { id: v[i].to_bits(), kind: KINDS[(v[i + 1] as usize).min(KINDS.len() - 1)], tune: x(i + 2), focus: x(i + 3), angle: x(i + 4), reach: x(i + 5), acuity: x(i + 6) })
                .collect(),
            acts: (0..na).map(|k| a0 + 6 * k).map(|i| Act { id: v[i].to_bits(), go: x(i + 1), turn: x(i + 2), feed: x(i + 3), bite: x(i + 4), grip: x(i + 5) }).collect(),
            enzymes: (0..ne).map(|k| e0 + 4 * k).map(|i| Enzyme { id: v[i].to_bits(), at: x(i + 1), breadth: x(i + 2), share: x(i + 3) }).collect(),
            shoots: (0..nb).map(|k| b0 + 7 * k).map(|i| Shoot { id: v[i].to_bits(), fold: x(i + 1), from: x(i + 2), angle: x(i + 3), length: x(i + 4), girth: x(i + 5), curl: x(i + 6) }).collect(),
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
        // How sharply it turns can drift, but straight stays straight. When every act drifted a little
        // to one side, whole lineages ended up going round in circles for no benefit at all.
        if self.turn > 0.0 {
            self.turn = (self.turn * (0.05 * k * rng.normal()).exp()).clamp(LEAST_TURN, 1.6);
        }
        self.feed = (self.feed + 0.05 * k * rng.normal()).clamp(0.0, 1.0);
        self.bite = (self.bite + 0.05 * k * rng.normal()).clamp(0.0, 1.0);
        self.grip = (self.grip + 0.02 * k * rng.normal()).rem_euclid(1.0);
    }

    /// Something new to do, which may use the mouth to feed, to bite, for both or not at all.
    fn random(rng: &mut Rng) -> Act {
        let mut maybe = || if rng.f() < 0.5 { rng.f() } else { 0.0 };
        let (feed, bite) = (maybe(), maybe());
        Act {
            id: name(rng),
            go: 3.0 * rng.f(),
            turn: if rng.f() < 0.5 { 0.0 } else { LEAST_TURN + rng.f() },
            feed,
            bite,
            grip: rng.f(),
        }
    }
}

impl Enzyme {
    fn mutate(&mut self, k: f64, rng: &mut Rng) {
        self.at = (self.at + 0.010 * k * rng.normal()).rem_euclid(1.0);
        self.breadth = (self.breadth * (0.06 * k * rng.normal()).exp()).clamp(0.03, 0.5);
        self.share = (self.share * (0.10 * k * rng.normal()).exp()).clamp(0.05, 20.0);
    }
}

impl Shoot {
    fn mutate(&mut self, k: f64, rng: &mut Rng) {
        self.fold = (self.fold + 0.10 * k * rng.normal()).clamp(1.0, 9.0);
        self.from = (self.from + 0.04 * k * rng.normal()).clamp(0.0, 1.0);
        self.angle = wrap_angle(self.angle + 0.05 * k * rng.normal());
        self.length = (self.length * (0.10 * k * rng.normal()).exp()).clamp(0.3, 8.0);
        self.girth = (self.girth * (0.08 * k * rng.normal()).exp()).clamp(0.03, 1.0);
        self.curl = (self.curl + 0.2 * k * rng.normal()).clamp(-14.0, 14.0);
    }

    fn random(rng: &mut Rng) -> Shoot {
        Shoot {
            id: name(rng),
            fold: 1.0 + rng.below(4) as f64,
            from: rng.f(),
            angle: 0.4 + rng.f(),
            length: 0.4 + rng.f(),
            girth: 0.04 * (2.5 * rng.f()).exp(),
            curl: 1.5 * rng.normal(),
        }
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

/// The least that an act can turn, in radians, if it turns at all.
const LEAST_TURN: f64 = 0.1;

/// Genes for acts, and where in the list they are expressed: of two mirror images, the first.
fn one_sided(acts: &[Act]) -> Vec<(Act, Option<usize>)> {
    let first = |i: usize| acts[..i].iter().all(|a| a.id != acts[i].id);
    (0..acts.len()).filter(|&i| first(i)).map(|i| (Act { turn: acts[i].turn.abs(), ..acts[i] }, Some(i))).collect()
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
    fn the_founders_are_different_species_and_their_young_are_not() {
        let mut rng = Rng::new(3);
        let all = Genome::founders();
        for (i, a) in all.iter().enumerate() {
            for b in &all[..i] {
                assert!(a.distance(b) > crate::world::SPECIES, "{:.2}", a.distance(b));
            }
            let far = (0..200).filter(|_| a.distance(&a.bud(None, 1.0, &mut rng).genome) > crate::world::SPECIES).count();
            assert!(far < 10, "{far} of 200 young are strangers to their mother");
        }
    }

    #[test]
    fn a_peaceful_line_can_come_to_bite() {
        let mut rng = Rng::new(5);
        let bites = |g: &Genome| g.acts.iter().any(|a| a.bite > 0.5);
        let lines = (0..200).filter(|_| {
            let mut g = Genome::drifter_founder();
            assert!(!bites(&g));
            (0..40).any(|_| {
                g = g.bud(None, 1.0, &mut rng).genome;
                bites(&g)
            })
        });
        let n = lines.count();
        assert!((10..180).contains(&n), "{n} of 200 lines within forty generations");
    }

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
        let old = (0..800).fold(Genome::founder(), |g, _| g.bud(None, 1.0, &mut rng).genome);
        assert!(old.shoots.len() > 3, "{} shoots", old.shoots.len());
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
    fn what_turns_left_can_turn_right_and_straight_stays_straight() {
        let mut rng = Rng::new(5);
        let mut mother = Genome::founder();
        for _ in 0..400 {
            let c = mother.bud(None, 2.0, &mut rng);
            for (a, from) in c.genome.acts.iter().zip(&c.acts) {
                let twins = c.genome.acts.iter().filter(|b| b.id == a.id);
                assert!(twins.map(|b| b.turn).sum::<f64>() == 0.0, "one-sided: {:?}", c.genome.acts);
                // Knowledge of a turn to the left stays with the turn to the left.
                assert!(from.is_none_or(|i| mother.acts[i].turn * a.turn >= 0.0));
            }
            mother = c.genome;
        }
        assert!(mother.acts.iter().any(|a| a.turn == 0.0) && mother.acts.iter().any(|a| a.turn > 0.0));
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
