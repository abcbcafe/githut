//! An agent's generative model, and the inference that runs on it.
//!
//! The model is an infinite hidden Markov model with actions. In principle it has countably many
//! hidden states; at any moment only finitely many of them have been needed, and those are the
//! agent's *cells*. Three things happen here, and each one lowers variational free energy:
//!
//! * perceive: move the belief `Q(s)` toward the posterior,
//! * grow:     instantiate a hidden state that did not exist yet,
//! * learn:    move the parameters (receptive fields, transitions, energy flux) toward the data.
//!
//! Choosing what to do is in `plan.rs`; slower context levels are in `context.rs`.

use crate::body::{Form, Skeleton};
use crate::context::{Cx, Level, TAU};
use crate::forward::Forward;
use crate::genome::*;
use crate::math::{digamma, ln_gamma, normalise_ln, Rng};

/// Channels and acts of the founder, by position. Evolution may reorder, drop or add to them; only
/// tests and yardsticks that build on the founder use these names.
pub const FOOD: usize = 0;
pub const SMELL_AHEAD: usize = 1;
pub const SMELL_SIDE: usize = 2;
pub const LIGHT: usize = 6;
pub const GUT: usize = 7;
pub const COAT: usize = 9;
pub const REST: usize = 0;
pub const FORWARD: usize = 1;
pub const LEFT: usize = 2;
pub const RIGHT: usize = 3;
pub const FEED: usize = 4;

/// Knots of the energy axis on which plans are evaluated.
pub const KN: usize = 12;
pub type Values = [f32; KN];

/// Sensor resolution. Continuous densities are read out as probabilities of a bin this wide,
/// which makes free energy a non-negative number of nats in practice.
pub const RESOLUTION: f64 = 0.05;

/// Share of the base measure given to the forward model; the rest goes to popularity or context.
pub const GENERAL: f64 = 0.6;

/// Beliefs are kept sparse: this many hidden states carry the posterior.
const SUPPORT: usize = 6;
/// Effective memory of a transition row. Older evidence fades, because the world drifts.
const ROW_MEMORY: f64 = 80.0;
const FIELD_MEMORY: f64 = 400.0;
const POPULARITY_MEMORY: f64 = 4000.0;

/// One value per sense. How many there are is up to the genome.
pub type Obs = Vec<f64>;

/// Observations over which the typical width of a field is learned, and the finest it can get.
const WIDTH_MEMORY: f64 = 1000.0;
const NOISE_FLOOR: f64 = 0.03 * 0.03;

/// Prior over where receptive fields lie. It is itself learned: the centre and spread of
/// everything the agent has sensed so far. A channel that never varies then costs a new cell
/// nothing, and a channel that varies a lot leaves room for many cells.
#[derive(Clone)]
pub struct Ground {
    pub n: f64,
    pub mean: Obs,
    pub var: Obs,
}

impl Ground {
    fn new(senses: &[Sense]) -> Self {
        let expected = |k: Kind| match k {
            Kind::Taste | Kind::Whiff => 0.25,
            Kind::Light | Kind::Warm => 0.4,
            _ => 0.0,
        };
        Ground { n: 4.0, mean: senses.iter().map(|s| expected(s.kind)).collect(), var: vec![0.1; senses.len()] }
    }

    fn see(&mut self, o: &Obs) {
        self.n = (self.n + 1.0).min(3000.0);
        let k = 1.0 / self.n;
        for d in 0..o.len() {
            let dx = o[d] - self.mean[d];
            self.mean[d] += k * dx;
            self.var[d] += k * (dx * (o[d] - self.mean[d]) - self.var[d]);
        }
    }
}

/// Everything a cell's receptive field is judged against.
#[derive(Clone)]
pub struct Prior {
    pub acuity: Obs,
    /// Variance within a field, shared by all cells. Starts at the innate acuity and is
    /// sharpened by experience, so distinctions get finer the longer an agent lives.
    pub width: Obs,
    pub ground: Ground,
}

impl Prior {
    /// Pseudo-observations behind the prior centre: narrow fields in a wide world count for little.
    fn kappa0(&self, d: usize) -> f64 {
        self.width[d] / (self.ground.var[d] + self.width[d])
    }

    /// Pool how far observations fall from the cell that explains them.
    fn learn_width(&mut self, o: &Obs, centre: &[f32], w: f64) {
        for d in 0..o.len() {
            let innate = self.acuity[d] * self.acuity[d];
            let dx = (o[d] - centre[d] as f64).powi(2);
            self.width[d] += w / WIDTH_MEMORY * (dx - self.width[d]);
            self.width[d] = self.width[d].clamp(NOISE_FLOOR, innate);
        }
    }
}

/// What a receptive field has seen: sufficient statistics of a diagonal Gaussian
/// whose centre is unknown and whose width is the agent's.
#[derive(Clone, Default)]
pub struct Field {
    pub n: f64,
    /// Observations per channel. Lower than `n` on a sense this lineage has only just evolved.
    pub k: Vec<f64>,
    pub mean: Vec<f64>,
    pub ss: Vec<f64>,
}

impl Field {
    fn new(d: usize) -> Self {
        Field { n: 0.0, k: vec![0.0; d], mean: vec![0.0; d], ss: vec![0.0; d] }
    }

    fn add(&mut self, o: &Obs, w: f64) {
        if self.k.is_empty() {
            *self = Field::new(o.len());
        }
        self.n += w;
        for d in 0..o.len() {
            self.k[d] += w;
            let dx = o[d] - self.mean[d];
            self.mean[d] += dx * w / self.k[d];
            self.ss[d] += w * dx * (o[d] - self.mean[d]);
        }
    }

    fn scale(&mut self, k: f64) {
        self.n *= k;
        self.k.iter_mut().for_each(|n| *n *= k);
        self.ss.iter_mut().for_each(|s| *s *= k);
    }

    fn join(&mut self, o: &Field) {
        if o.n <= 0.0 {
            return;
        }
        if self.n <= 0.0 {
            *self = o.clone();
            return;
        }
        for d in 0..self.k.len() {
            let n = self.k[d] + o.k[d];
            if n > 0.0 {
                let dm = o.mean[d] - self.mean[d];
                self.ss[d] += o.ss[d] + self.k[d] * o.k[d] / n * dm * dm;
                self.mean[d] += dm * o.k[d] / n;
                self.k[d] = n;
            }
        }
        self.n += o.n;
    }

    /// The same history seen through other senses: `from[d]` is where channel `d` was before.
    fn through(&self, from: &[Option<usize>]) -> Field {
        let pick = |v: &[f64]| from.iter().map(|f| f.map_or(0.0, |i| v[i])).collect();
        Field { n: self.n, k: pick(&self.k), mean: pick(&self.mean), ss: pick(&self.ss) }
    }

    /// ln p(everything seen), with the field's centre integrated out.
    fn ln_evidence(&self, p: &Prior) -> f64 {
        let mut l = 0.0;
        for d in 0..self.k.len() {
            let (w, k0, n) = (p.width[d], p.kappa0(d), self.k[d]);
            let k = k0 + n;
            let dm = self.mean[d] - p.ground.mean[d];
            l -= 0.5 * n * (std::f64::consts::TAU * w).ln();
            l -= 0.5 * (self.ss[d] + k0 * n / k * dm * dm) / w;
            l += 0.5 * (k0 / k).ln();
        }
        l
    }
}

/// Half of a cell that may be about to divide: its own guess at a narrower cause, with its own
/// record of what followed. If the two halves explain the data better apart, the cell divides.
#[derive(Clone, Default)]
pub struct Nucleus {
    seed: Obs,
    pub field: Field,
    rows: Vec<Row>,
}

impl Nucleus {
    fn distance(&self, o: &Obs, p: &Prior) -> f64 {
        let c = if self.field.n < 1.5 { &self.seed } else { &self.field.mean };
        // Unseeded halves have no opinion, and tie.
        o.iter().zip(c).zip(&p.width).map(|((o, c), w)| (o - c).powi(2) / w).sum()
    }
}

#[derive(Clone, Copy)]
pub struct Edge {
    pub to: usize,
    pub n: f64,
}

/// What a cell believes one action leads to.
#[derive(Clone, Default)]
pub struct Row {
    pub n: f64,
    pub next: Vec<Edge>,
    pub flux: f64,
    /// Experience behind that, as it stood when it was last `seen`. It fades with time.
    pub flux_n: f64,
    pub seen: u32,
    /// Where the forward model says this would lead: a few likely cells. Refreshed now and then.
    pub guess: Vec<(usize, f64)>,
    /// Information still to be gained about where this leads, and the evidence it was computed from.
    novelty: (f64, f64),
}

impl Row {
    pub fn add(&mut self, to: usize, w: f64) {
        self.n += w;
        match self.next.iter_mut().find(|e| e.to == to) {
            Some(e) => e.n += w,
            None => self.next.push(Edge { to, n: w }),
        }
        if self.n > ROW_MEMORY {
            self.scale(ROW_MEMORY / self.n);
        }
    }

    pub fn scale(&mut self, k: f64) {
        for e in self.next.iter_mut() {
            e.n *= k;
        }
        self.next.retain(|e| e.n > 0.02);
        self.n = self.next.iter().map(|e| e.n).sum();
    }

    fn learn_flux(&mut self, x: f64, w: f64) {
        self.flux_n = (self.flux_n + w).min(ROW_MEMORY);
        self.flux += (x - self.flux) * w / self.flux_n.max(1e-9);
    }

    /// Point every edge at a renumbered cell; `None` means the cell is gone.
    pub fn remap(&mut self, f: impl Fn(usize) -> Option<usize>) {
        self.guess.clear();
        self.novelty.1 = 0.0;
        let old = std::mem::take(&mut self.next);
        self.n = 0.0;
        for e in old {
            if let Some(to) = f(e.to) {
                self.n += e.n;
                match self.next.iter_mut().find(|x| x.to == to) {
                    Some(x) => x.n += e.n,
                    None => self.next.push(Edge { to, n: e.n }),
                }
            }
        }
    }
}

/// One hidden state, which is also one cell of the body.
#[derive(Clone)]
pub struct Cell {
    pub field: Field,
    pub nuclei: [Nucleus; 2],
    /// How often this state has been occupied (popularity in the hierarchical Dirichlet process).
    pub visits: f64,
    pub rows: Vec<Row>,
    /// Expected free energy from here on, per energy knot. Lower is better.
    pub value: Values,
    // Derived from the statistics above by `settle`.
    var: Obs,
    ln_z: f64,
    pub novelty: f64,
    // Body.
    pub id: u32,
    pub mother: u32,
    pub x: f64,
    pub y: f64,
    pub px: f64,
    pub py: f64,
    /// The line of the skeleton it gathers around.
    pub line: usize,
    pub born: u32,
}

impl Cell {
    /// Appear on the outer side of the mother cell.
    fn leave(&mut self, m: &Cell) {
        let r = (m.x * m.x + m.y * m.y).sqrt();
        let a = if r > 0.05 { m.y.atan2(m.x) } else { self.id as f64 * 2.4 };
        self.x = m.x + 0.12 * a.cos();
        self.y = m.y + 0.12 * a.sin();
        self.px = m.x;
        self.py = m.y;
    }

    fn blank(id: u32, tick: u32, senses: usize, acts: usize) -> Self {
        Cell {
            field: Field::new(senses),
            nuclei: Default::default(),
            visits: 0.0,
            rows: vec![Row::default(); acts],
            value: [0.0; KN],
            var: vec![1.0; senses],
            ln_z: 0.0,
            novelty: 0.0,
            id,
            mother: id,
            x: 0.0,
            y: 0.0,
            px: 0.0,
            py: 0.0,
            line: 0,
            born: tick,
        }
    }

    /// Recompute the posterior predictive density from the statistics.
    fn settle(&mut self, p: &Prior) {
        self.ln_z = 0.0;
        self.novelty = 0.0;
        for d in 0..self.var.len() {
            let k = p.kappa0(d) + self.field.k[d];
            self.var[d] = p.width[d] * (1.0 + 1.0 / k);
            self.ln_z -= 0.5 * (std::f64::consts::TAU * self.var[d]).ln();
            // Expected information gain about the field's centre from one more visit.
            self.novelty += 0.5 * (1.0 + 1.0 / k).ln();
        }
    }

    /// Posterior mean of the field's centre on channel `d`.
    pub fn centre(&self, g: &Prior, d: usize) -> f64 {
        let k0 = g.kappa0(d);
        (k0 * g.ground.mean[d] + self.field.k[d] * self.field.mean[d]) / (k0 + self.field.k[d])
    }

    fn see(&mut self, g: &Prior, o: &Obs, w: f64) {
        self.field.add(o, w);
        if self.field.n > FIELD_MEMORY {
            self.field.scale(FIELD_MEMORY / self.field.n);
        }
        self.settle(g);
    }

    /// Start a new guess at how this cell might be two: pull its halves apart along one channel,
    /// preferring channels on which the cell is wider than a cell ought to be.
    fn reseed(&mut self, g: &Prior, rng: &mut Rng) {
        let w: Vec<f64> = (0..self.var.len()).map(|d| (self.field.ss[d] / self.field.n.max(1.0) + 1e-6) / g.width[d]).collect();
        let d = rng.pick(&w);
        let sd = (self.field.ss[d] / self.field.n.max(1.0)).sqrt().max(0.5 * g.width[d].sqrt());
        self.nuclei = Default::default();
        for (k, nucleus) in self.nuclei.iter_mut().enumerate() {
            nucleus.seed = self.field.mean.clone();
            nucleus.rows = vec![Row::default(); self.rows.len()];
            nucleus.seed[d] += if k == 0 { -sd } else { sd };
        }
    }

    /// ln p(data | two cells) - ln p(data | one cell), for the data seen since the last reseed.
    fn split_gain(&self, p: &Prior, g: &Genome, m: usize) -> f64 {
        let [a, b] = &self.nuclei;
        if a.field.n < 3.0 || b.field.n < 3.0 {
            return f64::NEG_INFINITY;
        }
        let mut one = a.field.clone();
        one.join(&b.field);
        let mut gain = a.field.ln_evidence(p) + b.field.ln_evidence(p) - one.ln_evidence(p);
        for u in 0..self.rows.len() {
            let mut row = a.rows[u].clone();
            for e in &b.rows[u].next {
                row.add(e.to, e.n);
            }
            gain += row_evidence(&a.rows[u], g.t[BETA], m) + row_evidence(&b.rows[u], g.t[BETA], m) - row_evidence(&row, g.t[BETA], m);
        }
        gain + partition_prior(g.t[ALPHA], a.field.n, b.field.n)
    }
}

/// Chinese-restaurant prior odds of two groups against one.
fn partition_prior(alpha: f64, a: f64, b: f64) -> f64 {
    alpha.ln() + ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b)
}

/// ln evidence of one Dirichlet-multinomial transition row whose base measure is flat over the
/// `m` states known so far plus one unknown.
fn row_evidence(row: &Row, beta: f64, m: usize) -> f64 {
    let b = beta / (m as f64 + 1.0);
    let mut l = ln_gamma(beta) - ln_gamma(beta + row.n);
    for e in &row.next {
        l += ln_gamma(b + e.n) - ln_gamma(b);
    }
    l
}

/// What perception did on one tick. All in nats.
#[derive(Clone, Copy, Default)]
pub struct Percept {
    /// Variational free energy after inference: complexity - accuracy.
    pub free_energy: f64,
    pub complexity: f64,
    pub accuracy: f64,
    /// Free energy that would have remained without the cell just grown (0 if none was).
    pub saved: f64,
    /// Level-0 cells and context cells instantiated on this tick.
    pub grown: usize,
    /// The model wanted a new state but the body could not afford one.
    pub stunted: bool,
}

/// Terms of the expected free energy of one action, as last evaluated. `p` sums over every policy
/// that starts with the action; the other terms belong to the best of them.
#[derive(Clone, Copy, Default)]
pub struct Prospect {
    pub risk: f64,
    pub salience: f64,
    pub novelty: f64,
    pub future: f64,
    pub total: f64,
    pub p: f64,
    /// The probability it would have if nothing were worth finding out.
    pub sober: f64,
}

pub struct Mind {
    pub genome: Genome,
    pub prior: Prior,
    pub cells: Vec<Cell>,
    /// Q(s): sparse posterior over hidden states, most probable first.
    pub belief: Vec<(usize, f64)>,
    /// Context levels. The last one is always a candidate that has not yet earned its place.
    pub levels: Vec<Level>,
    /// What each action does in general: the prior for transitions not yet experienced.
    pub forward: Vec<Forward>,
    /// The act used for going places, repeated in the longer policies.
    pub(crate) gait: usize,
    pub last: Obs,
    /// Value of "somewhere typical", for transitions never seen.
    pub vbar: Values,
    /// Handicap for control experiments: plans as if all cells were one, the average of them.
    pub blurred: bool,
    /// Scratch: expected free energy per act and energy level.
    pub(crate) cost: Vec<Values>,
    pub prospects: Vec<Prospect>,
    /// How much the last act owes to curiosity: 0 if it would have been as likely without, 1 if it would
    /// not have been done.
    pub whim: f64,
    pub popularity_total: f64,
    /// Which half of which cell the last observation fell to.
    half: Option<(usize, usize)>,
    /// Centre, inverse variance and normaliser of every field, laid out for fast scanning.
    stride: usize,
    centres: Vec<f32>,
    inverse: Vec<f32>,
    ln_z: Vec<f32>,
    trans: Vec<f64>,
    guess: Vec<f64>,
    base: Vec<f64>,
    joint: Vec<f64>,
    pub(crate) pred: Vec<f64>,
    pub(crate) touched: Vec<usize>,
    pub(crate) next_id: u32,
    pub(crate) clock: usize,
    now: u32,
    /// Body plan, grown from the genes for the present number of cells.
    pub skeleton: Skeleton,
    pub form: Form,
    pub(crate) beat: usize,
}

impl Mind {
    pub fn new(genome: Genome) -> Self {
        let acuity: Obs = genome.senses.iter().map(|s| s.acuity).collect();
        let (senses, acts) = (genome.senses.len(), genome.acts.len());
        Mind {
            prior: Prior { width: acuity.iter().map(|a| a * a).collect(), acuity, ground: Ground::new(&genome.senses) },
            gait: genome.gait(),
            stride: senses.div_ceil(4) * 4,
            genome,
            cells: Vec::new(),
            belief: Vec::new(),
            levels: vec![Level::new()],
            forward: vec![Forward::new(senses); acts],
            last: vec![0.0; senses],
            vbar: [0.0; KN],
            blurred: false,
            cost: Vec::new(),
            prospects: vec![Prospect::default(); acts],
            whim: 0.0,
            popularity_total: 0.0,
            half: None,
            centres: Vec::new(),
            inverse: Vec::new(),
            ln_z: Vec::new(),
            trans: Vec::new(),
            guess: Vec::new(),
            base: Vec::new(),
            joint: Vec::new(),
            pred: Vec::new(),
            touched: Vec::new(),
            next_id: 0,
            clock: 0,
            now: 0,
            skeleton: Skeleton::default(),
            form: Form::default(),
            beat: 0,
        }
    }

    /// Cells of the body: hidden states at every level that has earned its place.
    pub fn size(&self) -> usize {
        self.cells.len() + self.levels.iter().filter(|l| l.live).map(|l| l.cells.len()).sum::<usize>()
    }

    /// Levels of the model: 1 for the sensorimotor level, plus the live contexts above it.
    pub fn depth(&self) -> usize {
        1 + self.levels.iter().filter(|l| l.live).count()
    }

    fn fresh_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    pub fn senses(&self) -> usize {
        self.prior.acuity.len()
    }

    pub fn acts(&self) -> usize {
        self.forward.len()
    }

    pub(crate) fn blank(&self, id: u32, tick: u32) -> Cell {
        Cell::blank(id, tick, self.senses(), self.acts())
    }

    /// ln p(o) under a field that has seen nothing: the prior predictive.
    fn ln_unborn(&self, o: &Obs) -> f64 {
        let (p, g) = (&self.prior, &self.prior.ground);
        let mut l = 0.0;
        for d in 0..o.len() {
            let var = p.width[d] * (1.0 + 1.0 / p.kappa0(d));
            l -= 0.5 * ((o[d] - g.mean[d]).powi(2) / var + (std::f64::consts::TAU * var).ln());
        }
        l
    }

    /// Bring the scanning layout of cell `s` up to date with its statistics.
    fn publish(&mut self, s: usize) {
        let (n, at) = ((s + 1) * self.stride, s * self.stride);
        if self.centres.len() < n {
            self.centres.resize(n, 0.0);
            self.inverse.resize(n, 0.0);
            self.ln_z.resize(s + 1, 0.0);
        }
        let c = &self.cells[s];
        for d in 0..c.var.len() {
            self.centres[at + d] = c.centre(&self.prior, d) as f32;
            self.inverse[at + d] = (0.5 / c.var[d]) as f32;
        }
        self.ln_z[s] = c.ln_z as f32;
    }

    pub(crate) fn centre_of(&self, s: usize) -> &[f32] {
        &self.centres[s * self.stride..s * self.stride + self.senses()]
    }

    fn padded(&self, o: impl Iterator<Item = f64>) -> Vec<f32> {
        let mut v = Vec::with_capacity(self.stride);
        v.extend(o.map(|x| x as f32));
        v.resize(self.stride, 0.0);
        v
    }

    /// Infer the hidden state behind `o`, given that `u` was the last action and `flux` was what
    /// it did to body energy; learn from it; and grow if a state that does not exist yet explains
    /// `o` better than all existing ones together. `afford` is how many cells the body can pay for.
    pub fn perceive(&mut self, o: &Obs, u: usize, flux: f64, mut afford: usize, tick: u32) -> Percept {
        let mut out = Percept::default();
        self.prior.ground.see(o);
        self.now = tick;
        let bins = o.len() as f64 * RESOLUTION.ln();
        let ln_unborn = self.ln_unborn(o);

        if self.cells.is_empty() {
            // The zygote: one cell, one belief.
            let id = self.fresh_id();
            let mut c = self.blank(id, tick);
            c.see(&self.prior, o, 1.0);
            c.visits = 1.0;
            self.popularity_total = 1.0;
            self.cells.push(c);
            self.belief = vec![(0, 1.0)];
            self.sync_centres();
            self.last.clone_from(o);
            out.free_energy = -ln_unborn - bins;
            out.accuracy = -out.free_energy;
            out.grown = 1;
            return out;
        }

        // Empirical prior: where the last belief and action lead, P(s' | s, u).
        // Whatever a row does not know falls back on the base measure.
        let n = self.cells.len();
        let (alpha, beta) = (self.genome.t[ALPHA], self.genome.t[BETA]);
        self.trans.clear();
        self.trans.resize(n, 0.0);
        let mut w = 0.0;
        for &(s, q) in &self.belief {
            let row = &self.cells[s].rows[u];
            let z = row.n + beta;
            w += q * beta / z;
            for e in &row.next {
                self.trans[e.to] += q * e.n / z;
            }
        }

        // Half of the base measure is the forward model's guess, made from the last sensation.
        let last: Vec<f32> = self.last.iter().map(|&x| x as f32).collect();
        let mut mean = Vec::new();
        self.forward[u].predict(&last, &mut mean);
        self.guess_from(&mean, u);

        // The other half: overall popularity, or, once a context level is live, what that
        // context leads the agent to expect. Both reserve mass for a state never met.
        let total = self.popularity_total + alpha;
        let pop_new = alpha / total;
        self.base.clear();
        self.base.extend(self.cells.iter().map(|c| c.visits / total));
        let ctx_new = self.levels[0].predict(&self.base, pop_new);
        let live = self.levels[0].live;

        // Joint density of each hypothesis, scaled by the best likelihood for numerical safety.
        self.joint.clear();
        let mut top = ln_unborn;
        let seen = self.padded(o.iter().copied());
        let fields = self.centres.chunks_exact(self.stride).zip(self.inverse.chunks_exact(self.stride));
        for ((c, k), z) in fields.zip(&self.ln_z) {
            let l = (z - quadratic(&seen, c, k)) as f64;
            top = top.max(l);
            self.joint.push(l);
        }
        let lik = self.joint.clone();
        let (mut z_pop, mut z_ctx, mut z) = (0.0, 0.0, 0.0);
        let mut accuracy = 0.0;
        for s in 0..n {
            let ln_lik = lik[s];
            let lik = (ln_lik - top).exp();
            let known = self.trans[s] + w * GENERAL * self.guess[s];
            let p_pop = known + w * (1.0 - GENERAL) * self.base[s];
            let p_ctx = known + w * (1.0 - GENERAL) * self.levels[0].expects(s);
            z_pop += p_pop * lik;
            z_ctx += p_ctx * lik;
            let j = if live { p_ctx } else { p_pop } * lik;
            self.joint[s] = j;
            z += j;
            accuracy += j * ln_lik;
        }
        let lik_new = (ln_unborn - top).exp();
        let w = w * (1.0 - GENERAL);
        let new = w * if live { ctx_new } else { pop_new } * lik_new;
        // Prequential test of the context level: did it predict better than plain popularity?
        self.levels[0].weigh((z_ctx + w * ctx_new * lik_new).ln() - (z_pop + w * pop_new * lik_new).ln());

        // At the optimum, F = -ln p(o) under the hypotheses that exist.
        let f_without = -(z.ln() + top) - bins;

        // Growth. "None of my cells, but one I do not have yet" is a hypothesis like any other;
        // when it is the most probable one, instantiating it lowers free energy by ln(1 + new/z).
        if new > z {
            if afford > 0 {
                afford -= 1;
                out.grown += 1;
                out.saved = (1.0 + new / z).ln();
                let mother = (0..n).max_by(|&a, &b| lik[a].total_cmp(&lik[b])).unwrap();
                self.bud_off(mother, tick);
                self.joint.push(new);
                accuracy += new * ln_unborn;
                z += new;
            } else {
                out.stunted = true;
            }
        }

        let previous = std::mem::take(&mut self.belief);
        self.belief = top_k(&self.joint, SUPPORT);
        let kept: f64 = self.belief.iter().map(|b| b.1).sum();
        self.belief.iter_mut().for_each(|b| b.1 /= kept);
        out.free_energy = f_without - out.saved;
        out.accuracy = accuracy / z + bins;
        out.complexity = out.free_energy + out.accuracy;

        self.learn(o, u, flux, &previous);

        // Pass the inferred state upward; contexts update on their own, slower clock.
        let seen = self.belief[0].0;
        out.grown += self.contextualise(seen, afford, tick);
        out
    }

    fn learn(&mut self, o: &Obs, u: usize, flux: f64, previous: &[(usize, f64)]) {
        for i in 0..self.belief.len() {
            let (s, q) = self.belief[i];
            if q < 0.02 {
                continue;
            }
            let at = s * self.stride;
            self.prior.learn_width(o, &self.centres[at..at + o.len()], q);
            self.cells[s].see(&self.prior, o, q);
            self.cells[s].visits += q;
            self.publish(s);
        }
        self.popularity_total += 1.0;
        if self.popularity_total > POPULARITY_MEMORY {
            let k = POPULARITY_MEMORY / self.popularity_total;
            self.cells.iter_mut().for_each(|c| c.visits *= k);
            self.popularity_total *= k;
        }
        // The halves of the most probable cell each take the observations nearest to them.
        let s = self.belief[0].0;
        let half = {
            let c = &self.cells[s];
            (c.nuclei[1].distance(o, &self.prior) < c.nuclei[0].distance(o, &self.prior)) as usize
        };
        if let Some((from, k)) = self.half {
            if let Some(row) = self.cells[from].nuclei[k].rows.get_mut(u) {
                row.add(s, 1.0);
            }
        }
        self.cells[s].nuclei[half].field.add(o, 1.0);
        self.half = Some((s, half));
        for &(s, q) in previous {
            if q < 0.02 {
                continue;
            }
            for &(t, r) in &self.belief {
                if q * r >= 0.02 {
                    self.cells[s].rows[u].add(t, q * r);
                }
            }
            let keep = self.keep(self.cells[s].rows[u].seen);
            if q > 0.5 {
                let row = &self.cells[s].rows[u];
                let (general, n) = (flux - self.forward[u].flux(self.centre_of(s)), row.flux_n * keep);
                self.forward[u].compare(general, (n > 0.8).then_some((flux - row.flux, n)));
            }
            let row = &mut self.cells[s].rows[u];
            row.flux_n *= keep;
            row.seen = self.now;
            row.learn_flux(flux, q);
        }
        let keep = self.keep(self.forward[u].seen);
        let forward = &mut self.forward[u];
        forward.wear(keep);
        forward.seen = self.now;
        forward.learn(&self.last, o, flux);
        self.last.clone_from(o);
    }

    /// Growth by surprise. The closest existing cell gives its beliefs about what actions do,
    /// weakly held, to a daughter whose receptive field starts at the surprising observation.
    fn bud_off(&mut self, mother: usize, tick: u32) -> usize {
        let id = self.fresh_id();
        let mut c = self.blank(id, tick);
        {
            let m = &self.cells[mother];
            c.mother = m.id;
            c.value = m.value;
            for (u, row) in m.rows.iter().enumerate() {
                let keep = (1.0 / row.n.max(1.0)).min(1.0);
                c.rows[u] = row.clone();
                c.rows[u].scale(keep);
                c.rows[u].flux_n = row.flux_n.min(1.0);
            }
            c.leave(m);
        }
        c.settle(&self.prior);
        self.cells.push(c);
        self.publish(self.cells.len() - 1);
        self.cells.len() - 1
    }

    /// Growth by evidence. If the two halves of the cell the agent is in explain what it has seen
    /// better as two causes than as one, the cell divides. Returns true if it did.
    pub fn divide(&mut self, tick: u32, rng: &mut Rng) -> bool {
        let Some(&(s, _)) = self.belief.first() else { return false };
        // Seeds that coincide have never been set: place them, then let the halves gather data.
        let [a, b] = &self.cells[s].nuclei;
        if a.seed == b.seed {
            self.cells[s].reseed(&self.prior, rng);
            self.half = None;
            return false;
        }
        let n = a.field.n + b.field.n;
        if n < 8.0 {
            return false;
        }
        let gain = self.cells[s].split_gain(&self.prior, &self.genome, self.cells.len());
        if gain <= 0.0 {
            if n > 80.0 {
                self.cells[s].reseed(&self.prior, rng);
                self.half = None;
            }
            return false;
        }
        let id = self.fresh_id();
        let mut a = self.cells[s].clone();
        let [na, nb] = std::mem::take(&mut a.nuclei);
        let share = nb.field.n / (na.field.n + nb.field.n);
        let mut b = self.blank(id, tick);
        b.mother = a.id;
        b.value = a.value;
        b.visits = a.visits * share;
        a.visits *= 1.0 - share;
        for u in 0..a.rows.len() {
            // Each daughter keeps what its half saw, plus a weak memory of the undivided cell.
            let mut weak = a.rows[u].clone();
            weak.scale((1.0 / weak.n.max(1.0)).min(1.0));
            b.rows[u].flux = weak.flux;
            b.rows[u].seen = weak.seen;
            b.rows[u].flux_n = weak.flux_n.min(2.0);
            a.rows[u].flux_n = weak.flux_n.min(2.0);
            for (cell, half) in [(&mut a, &na), (&mut b, &nb)] {
                cell.rows[u].next = half.rows[u].next.clone();
                cell.rows[u].n = half.rows[u].n;
                for e in &weak.next {
                    cell.rows[u].add(e.to, e.n);
                }
            }
        }
        a.field = na.field;
        b.field = nb.field;
        b.leave(&a);
        let t = self.cells.len();
        self.cells[s] = a;
        self.cells.push(b);
        // Whatever used to lead to the mother now leads to either daughter.
        for c in self.cells.iter_mut() {
            for r in c.rows.iter_mut().chain(c.nuclei.iter_mut().flat_map(|k| k.rows.iter_mut())) {
                if let Some(e) = r.next.iter_mut().find(|e| e.to == s) {
                    let moved = e.n * share;
                    e.n -= moved;
                    r.next.push(Edge { to: t, n: moved });
                }
            }
        }
        self.levels[0].split_child(s, t, share);
        self.sync_centres();
        // The belief follows whichever daughter took the last observation.
        if let Some((c, 1)) = self.half {
            if c == s {
                self.belief[0].0 = t;
            }
        }
        self.half = None;
        true
    }

    fn contextualise(&mut self, seen: usize, afford: usize, tick: u32) -> usize {
        let total = self.popularity_total.max(1e-9);
        self.base.clear();
        self.base.extend(self.cells.iter().map(|c| c.visits / total));
        let mut cx = Cx {
            alpha: self.genome.t[ALPHA],
            beta: self.genome.t[BETA],
            afford,
            tick,
            next_id: &mut self.next_id,
        };
        let grown = Level::climb(&mut self.levels, seen, &self.base, &mut cx);
        Level::settle_depth(&mut self.levels);
        grown
    }

    /// Bayesian model reduction. Two cells whose data are better explained by one are fused; both
    /// evidences are exact, so the decision is just the sign of a free energy difference.
    /// Returns true if the body lost a cell.
    pub fn reduce(&mut self, rng: &mut Rng) -> bool {
        // Contexts change `TAU` times more slowly than cells, so they are looked at less often.
        if rng.below(TAU) == 0 {
            return self.reduce_contexts(rng);
        }
        let n = self.cells.len();
        if n < 3 {
            return false;
        }
        let i = rng.below(n);
        let mut best = (f64::INFINITY, i);
        for j in 0..n {
            if j != i {
                let mut d2 = 0.0;
                for (d, (a, b)) in self.centre_of(i).iter().zip(self.centre_of(j)).enumerate() {
                    let dm = (a - b) as f64;
                    d2 += dm * dm / (self.cells[i].var[d] + self.cells[j].var[d]);
                }
                if d2 < best.0 {
                    best = (d2, j);
                }
            }
        }
        let j = best.1;
        // Give young cells time to show that they differ.
        if self.cells[i].field.n < 10.0 || self.cells[j].field.n < 10.0 {
            return false;
        }
        if self.merge_gain(i, j) > 0.0 {
            let (keep, gone) = if self.cells[i].visits >= self.cells[j].visits { (i, j) } else { (j, i) };
            self.fuse(keep, gone);
            return true;
        }
        false
    }

    /// The same for one random pair of contexts on one random level.
    fn reduce_contexts(&mut self, rng: &mut Rng) -> bool {
        let at = rng.below(self.levels.len());
        let n = self.levels[at].cells.len();
        if n < 3 {
            return false;
        }
        let (i, j) = (rng.below(n), rng.below(n));
        let visits = |k: usize| self.levels[at].cells[k].visits;
        if i == j || visits(i).min(visits(j)) < 4.0 {
            return false;
        }
        let (keep, gone) = if visits(i) >= visits(j) { (i, j) } else { (j, i) };
        let below = if at == 0 { self.cells.len() } else { self.levels[at - 1].cells.len() };
        // A candidate level is not tissue, so simplifying it gives nothing back.
        Level::reduce(&mut self.levels, at, keep, gone, self.genome.t[ALPHA], below) && self.levels[at].live
    }

    /// ln p(data | one cell) - ln p(data | two cells), including the prior over partitions.
    pub fn merge_gain(&self, i: usize, j: usize) -> f64 {
        let (g, p) = (&self.genome, &self.prior);
        let (a, b) = (&self.cells[i], &self.cells[j]);
        let mut one = a.field.clone();
        one.join(&b.field);
        let mut gain = one.ln_evidence(p) - a.field.ln_evidence(p) - b.field.ln_evidence(p);
        let m = self.cells.len();
        for (ra, rb) in a.rows.iter().zip(&b.rows) {
            if ra.n + rb.n < 1e-6 {
                continue;
            }
            // Edges into either cell will be edges into the fused one.
            let mut rm = ra.clone();
            for e in &rb.next {
                rm.next.push(*e);
            }
            rm.n = ra.n + rb.n;
            rm.remap(|t| Some(if t == j { i } else { t }));
            gain += row_evidence(&rm, g.t[BETA], m - 1) - row_evidence(ra, g.t[BETA], m) - row_evidence(rb, g.t[BETA], m);
            // Consequences for the body count too: a Gaussian with the precision of one feeding bout.
            let (na, nb) = (ra.flux_n, rb.flux_n);
            if na + nb > 0.0 {
                let d = (ra.flux - rb.flux) / FLUX_SCALE;
                gain -= 0.5 * na * nb / (na + nb) * d * d;
            }
        }
        gain - partition_prior(g.t[ALPHA], a.field.n, b.field.n)
    }

    fn fuse(&mut self, keep: usize, gone: usize) {
        let g = self.cells[gone].clone();
        let (now, memory) = (self.now, self.genome.t[MEMORY]);
        {
            let k = &mut self.cells[keep];
            k.field.join(&g.field);
            k.visits += g.visits;
            k.nuclei = Default::default();
            for (a, b) in k.rows.iter_mut().zip(&g.rows) {
                for e in &b.next {
                    a.add(e.to, e.n);
                }
                // What is known of either as of now.
                let left = |r: &Row| r.flux_n * (-(now.saturating_sub(r.seen) as f64) / memory).exp();
                let (na, nb) = (left(a), left(b));
                if na + nb > 0.0 {
                    a.flux = (a.flux * na + b.flux * nb) / (na + nb);
                }
                a.flux_n = (na + nb).min(ROW_MEMORY);
                a.seen = now;
            }
            k.settle(&self.prior);
        }
        self.remove(gone, Some(keep));
    }

    /// A starving body digests the cell it has the least evidence for.
    pub fn shed(&mut self) {
        if self.cells.len() > 3 {
            let gone = (0..self.cells.len())
                .filter(|&i| self.belief.iter().all(|b| b.0 != i))
                .min_by(|&a, &b| self.cells[a].visits.total_cmp(&self.cells[b].visits));
            if let Some(gone) = gone {
                self.popularity_total -= self.cells[gone].visits;
                self.remove(gone, None);
            }
        }
    }

    /// Delete a cell (the last one takes its index) and repair every reference to it.
    fn remove(&mut self, gone: usize, heir: Option<usize>) {
        let last = self.cells.len() - 1;
        let new_index = |i: usize| if i == last { gone } else { i };
        let map = |i: usize| if i == gone { heir.map(new_index) } else { Some(new_index(i)) };
        self.cells.swap_remove(gone);
        for c in self.cells.iter_mut() {
            for r in c.rows.iter_mut().chain(c.nuclei.iter_mut().flat_map(|k| k.rows.iter_mut())) {
                if r.next.iter().any(|e| e.to == gone || e.to == last) || r.guess.iter().any(|e| e.0 == gone || e.0 == last) {
                    r.remap(map);
                }
            }
        }
        let old = std::mem::take(&mut self.belief);
        for (s, q) in old {
            if let Some(t) = map(s) {
                match self.belief.iter_mut().find(|b| b.0 == t) {
                    Some(b) => b.1 += q,
                    None => self.belief.push((t, q)),
                }
            }
        }
        self.half = self.half.and_then(|(c, k)| if c == gone { None } else { map(c).map(|c| (c, k)) });
        self.levels[0].remap_children(map);
        self.sync_centres();
    }

    fn sync_centres(&mut self) {
        let n = self.cells.len();
        self.centres.truncate(n * self.stride);
        self.inverse.truncate(n * self.stride);
        self.ln_z.truncate(n);
        for s in 0..n {
            self.cells[s].settle(&self.prior);
            self.publish(s);
        }
    }

    /// A child's prior: the parent's best-supported beliefs, held weakly, under mutated
    /// hyperparameters, seen through whatever senses and acts the child has. Contexts are not
    /// inherited; every individual develops its own depth.
    pub fn bud(&self, keep: usize, tick: u32, heir: Offspring) -> Mind {
        let mut order: Vec<usize> = (0..self.cells.len()).collect();
        order.sort_by(|&a, &b| self.cells[b].visits.total_cmp(&self.cells[a].visits));
        order.truncate(keep.max(1));
        let mut index = vec![None; self.cells.len()];
        for (new, &old) in order.iter().enumerate() {
            index[old] = Some(new);
        }
        let mut child = Mind::new(heir.genome);
        child.skeleton = Skeleton::grow(&child.genome.shoots, order.len());
        child.prior.ground.n = self.prior.ground.n.min(100.0);
        for (d, from) in heir.senses.iter().enumerate() {
            if let Some(i) = *from {
                child.prior.ground.mean[d] = self.prior.ground.mean[i];
                child.prior.ground.var[d] = self.prior.ground.var[i];
                child.prior.width[d] = self.prior.width[i].min(child.prior.width[d]);
                child.last[d] = self.last[i];
            }
        }
        for (u, from) in heir.acts.iter().enumerate() {
            if let Some(i) = *from {
                child.forward[u] = self.forward[i].through(&heir.senses);
            }
        }
        for (new, &old) in order.iter().enumerate() {
            let m = &self.cells[old];
            let id = child.fresh_id();
            let mut c = child.blank(id, tick);
            c.field = m.field.through(&heir.senses);
            c.field.scale((8.0 / c.field.n.max(1e-9)).min(1.0));
            c.value = m.value;
            c.visits = m.visits.min(8.0);
            c.rows = heir.acts.iter().map(|from| from.map_or(Row::default(), |i| m.rows[i].clone())).collect();
            for r in c.rows.iter_mut() {
                r.remap(|i| index[i]);
                let k = (6.0 / r.n.max(1e-9)).min(1.0);
                r.scale(k);
                r.flux_n = r.flux_n.min(6.0);
            }
            // Along the body plan, a little to either side; it relaxes from there.
            let (x, y) = child.skeleton.seat(new, order.len());
            let a = new as f64 * 2.399_963;
            (c.x, c.y) = (x + 0.2 * a.cos(), y + 0.2 * a.sin());
            (c.px, c.py) = (c.x, c.y);
            child.popularity_total += c.visits;
            child.cells.push(c);
        }
        child.belief = vec![(0, 1.0)];
        child.vbar = self.vbar;
        child.sync_centres();
        child
    }

    /// Expected information gain about where (s, u) leads, from trying it once more:
    /// E[ KL( Dir(c + outcome) || Dir(c) ) ], in closed form.
    pub fn row_novelty(&self, s: usize, u: usize) -> f64 {
        let row = &self.cells[s].rows[u];
        let beta = self.genome.t[BETA];
        let m = self.cells.len() as f64 + 1.0;
        let b = beta / m;
        let c0 = row.n + beta;
        let gain = |c: f64| digamma(c + 1.0) - c.ln();
        // Pseudo-counts: experience, plus the forward model's guess, plus a flat remainder.
        let (b, general) = if row.guess.is_empty() { (b, 0.0) } else { (b * (1.0 - GENERAL), beta * GENERAL) };
        let guessed = |to: usize| row.guess.iter().find(|g| g.0 == to).map_or(0.0, |g| general * g.1);
        let mut h = 0.0;
        let mut seen = row.next.len();
        for e in &row.next {
            let c = e.n + b + guessed(e.to);
            h += c / c0 * gain(c);
        }
        for &(to, q) in &row.guess {
            if row.next.iter().all(|e| e.to != to) {
                let c = b + general * q;
                h += c / c0 * gain(c);
                seen += 1;
            }
        }
        h += (m - seen as f64).max(0.0) * b / c0 * gain(b);
        h -= gain(c0);
        h.max(0.0)
    }

    /// How much of what was known at tick `seen` still counts.
    pub(crate) fn keep(&self, seen: u32) -> f64 {
        (-(self.now.saturating_sub(seen) as f64) / self.genome.t[MEMORY]).exp()
    }

    /// How much a mind that wonders (`WONDER`) would like to know where the act leads from here.
    /// Recomputed once the row has learned something.
    pub(crate) fn novelty(&mut self, s: usize, u: usize) -> f64 {
        let (r, wonder) = (&self.cells[s].rows[u], self.genome.t[WONDER]);
        if wonder <= 0.0 {
            return 0.0;
        }
        let stamp = 1.0 + r.n + r.guess.len() as f64 * 1e-3;
        if (r.novelty.1 - stamp).abs() > 0.02 * stamp {
            self.cells[s].rows[u].novelty = (wonder * self.row_novelty(s, u), stamp);
        }
        self.cells[s].rows[u].novelty.0
    }

    /// Expected change in body energy: this row's experience, shrunk toward what the forward
    /// model expects of such a situation.
    pub fn flux(&self, s: usize, u: usize) -> f64 {
        let r = &self.cells[s].rows[u];
        let general = self.forward[u].flux(self.centre_of(s));
        if self.blurred {
            return general;
        }
        let (n, k) = (r.flux_n * self.keep(r.seen), self.forward[u].strength());
        (r.flux * n + k * general) / (n + k)
    }

    /// How unsure that estimate is, as a variance in units of the noise of a single look. It shrinks as
    /// the act is used, here most of all, and grows back with time.
    pub fn doubt(&self, s: usize, u: usize) -> f64 {
        let (r, f) = (&self.cells[s].rows[u], &self.forward[u]);
        let (n, k) = (if self.blurred { 0.0 } else { r.flux_n * self.keep(r.seen) }, f.strength());
        1.0 / (n + k) + (k / (n + k)).powi(2) * f.doubt(self.centre_of(s), self.keep(f.seen))
    }

    /// How often what is learned about act `u` in cell `s` will be of use, counting later occasions
    /// for less: from the next tick on for as long as one stays, and whenever one comes back. News
    /// about a grip can be used on the next bite. News about leaving comes when one has left.
    pub fn uses(&self, s: usize, u: usize) -> f64 {
        let (c, h) = (&self.cells[s], self.genome.horizon());
        let back = |r: &Row| r.next.iter().find(|e| e.to == s).map_or(0.0, |e| e.n);
        let (n, again) = c.rows.iter().fold((1e-9, 0.0), |(n, b), r| (n + r.n, b + back(r)));
        let stay = again / n;
        // An act never tried here is taken to keep one here as often as the others do.
        let here = (back(&c.rows[u]) + stay) / (c.rows[u].n + 1.0);
        let share = (c.visits / self.popularity_total.max(1.0)).min(1.0);
        h * here / (1.0 - h * stay) + share * h * h / (1.0 - h)
    }

    /// ln fit of every cell's field to a sensation predicted `steps` ahead by action `u`.
    fn fit(&mut self, mean: &[f32], u: usize, steps: f64) {
        let n = self.senses();
        let k = self.padded((0..n).map(|d| 0.5 / (self.prior.width[d] + steps * self.forward[u].var[d])));
        let mean = self.padded(mean[..n].iter().map(|&x| x as f64));
        self.guess.clear();
        self.guess.extend(self.centres.chunks_exact(self.stride).map(|c| -quadratic(&mean, c, &k) as f64));
    }

    /// Spread the forward model's prediction over the cells whose fields it falls into.
    fn guess_from(&mut self, mean: &[f32], u: usize) {
        self.fit(mean, u, 1.0);
        if !self.guess.is_empty() {
            normalise_ln(&mut self.guess);
        }
    }

    /// The forward model's guess for action `u` from sensation `o`, as a few likely cells.
    pub(crate) fn guess_top(&mut self, o: &[f32], u: usize) -> Vec<(usize, f64)> {
        let mut mean = Vec::new();
        self.forward[u].predict(o, &mut mean);
        self.place(&mean, u, 1.0)
    }

    /// The few cells that a sensation imagined `steps` ahead would most likely fall into.
    pub(crate) fn place(&mut self, o: &[f32], u: usize, steps: f64) -> Vec<(usize, f64)> {
        self.fit(o, u, steps);
        let mut g = top_k(&self.guess, 4);
        let (best, mut z) = (g[0].1, 0.0);
        for x in g.iter_mut() {
            x.1 = (x.1 - best).exp();
            z += x.1;
        }
        g.iter_mut().for_each(|x| x.1 /= z);
        g
    }

    /// Lower bound on the information a look at the next observation gives about the next hidden
    /// state: Kolchinsky & Tracey's pairwise estimator with the Bhattacharyya distance.
    pub(crate) fn state_information(&self, q: &[(usize, f64)]) -> f64 {
        let mut overlap: Vec<f64> = q.iter().map(|x| x.1).collect();
        for (a, &(i, p)) in q.iter().enumerate() {
            for (b, &(j, r)) in q.iter().enumerate().skip(a + 1) {
                let same = self.affinity(i, j);
                overlap[a] += r * same;
                overlap[b] += p * same;
            }
        }
        q.iter().zip(&overlap).map(|(x, o)| -x.1 * o.ln()).sum::<f64>().max(0.0)
    }

    fn affinity(&self, i: usize, j: usize) -> f64 {
        let (a, b) = (&self.cells[i], &self.cells[j]);
        let mut e = 0.0;
        let mut v = 1.0;
        for (d, (x, y)) in self.centre_of(i).iter().zip(self.centre_of(j)).enumerate() {
            let dm = (x - y) as f64;
            let s = a.var[d] + b.var[d];
            e -= 0.25 * dm * dm / s;
            v *= 4.0 * a.var[d] * b.var[d] / (s * s);
        }
        e.exp() * v.sqrt().sqrt()
    }
}

/// Noise scale of energy flux, as a fraction of body capacity per tick.
const FLUX_SCALE: f64 = 0.01;

/// Sum of k (a - b)^2 in four lanes. All slices have the same length, a multiple of four.
#[inline]
fn quadratic(a: &[f32], b: &[f32], k: &[f32]) -> f32 {
    let mut sum = [0.0f32; 4];
    for ((a, b), k) in a.chunks_exact(4).zip(b.chunks_exact(4)).zip(k.chunks_exact(4)) {
        for i in 0..4 {
            let x = a[i] - b[i];
            sum[i] += x * x * k[i];
        }
    }
    sum.iter().sum()
}

/// The `k` largest entries, largest first.
fn top_k(w: &[f64], k: usize) -> Vec<(usize, f64)> {
    let mut best: Vec<(usize, f64)> = Vec::with_capacity(k + 1);
    // What the next one has to beat. Most entries fail here, and that is all they cost.
    let mut bar = f64::NEG_INFINITY;
    for (i, &x) in w.iter().enumerate() {
        if x > bar || best.len() < k {
            let at = best.partition_point(|b| b.1 >= x);
            best.insert(at, (i, x));
            best.truncate(k);
            if best.len() == k {
                bar = best[k - 1].1;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs(a: f64, b: f64) -> Obs {
        vec![a, b, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0]
    }

    #[test]
    fn starts_as_one_cell_and_grows_only_for_distinct_causes() {
        let mut rng = Rng::new(3);
        let mut m = Mind::new(Genome::founder());
        for t in 0..400 {
            let c = if (t / 5) % 2 == 0 { 0.0 } else { 0.9 };
            let o = obs(c + 0.02 * rng.normal(), 0.02 * rng.normal());
            m.perceive(&o, REST, 0.0, 99, t);
        }
        assert_eq!(m.cells.len(), 2, "two causes, two cells");
    }

    #[test]
    fn free_energy_decomposes_and_falls_with_learning() {
        let mut rng = Rng::new(4);
        let mut m = Mind::new(Genome::founder());
        let mut early = 0.0;
        let mut late = 0.0;
        for t in 0..2000 {
            let phase = (t % 4) as f64 / 4.0;
            let o = obs(phase + 0.02 * rng.normal(), 0.8 * (phase * 6.28).sin() + 0.02 * rng.normal());
            let p = m.perceive(&o, REST, 0.0, 99, t);
            if t > 1 {
                assert!((p.free_energy - (p.complexity - p.accuracy)).abs() < 1e-9);
                assert!(p.complexity > -1e-6, "KL cannot be negative: {}", p.complexity);
            }
            if (2..102).contains(&t) {
                early += p.free_energy;
            }
            if t >= 1900 {
                late += p.free_energy;
            }
        }
        assert!(late < early - 100.0, "early {early:.1}, late {late:.1}");
    }

    /// Two causes too alike to surprise the agent into growing, but told apart by evidence.
    #[test]
    fn divides_a_cell_that_turns_out_to_be_two() {
        let mut rng = Rng::new(3);
        let mut m = Mind::new(Genome::founder());
        let (mut born, mut split) = (0, 0);
        for t in 0..400 {
            let side = if rng.f() < 0.5 { -1.0 } else { 1.0 };
            let mut o = vec![0.0; m.senses()];
            for d in 0..4 {
                o[d] = side * 1.2 * m.prior.acuity[d] + 0.03 * rng.normal();
            }
            born += m.perceive(&o, REST, 0.0, 99, t).grown;
            split += m.divide(t, &mut rng) as usize;
            m.reduce(&mut rng);
        }
        assert_eq!((born, split, m.cells.len()), (1, 1, 2));
    }

    #[test]
    fn fuses_cells_that_mean_the_same() {
        let mut rng = Rng::new(5);
        let mut m = Mind::new(Genome::founder());
        let o = obs(0.4, 0.0);
        m.perceive(&o, REST, 0.0, 9, 0);
        m.bud_off(0, 0);
        m.bud_off(0, 0);
        for t in 0..60 {
            let j = |r: &mut Rng| 0.05 * r.normal();
            let (a, b, c) = (obs(0.4 + j(&mut rng), j(&mut rng)), obs(0.4 + j(&mut rng), j(&mut rng)), obs(0.4, 0.9 + j(&mut rng)));
            let g = m.prior.clone();
            m.cells[0].see(&g, &a, 1.0);
            m.cells[1].see(&g, &b, 1.0);
            m.cells[2].see(&g, &c, 1.0);
            let _ = t;
        }
        m.sync_centres();
        assert!(m.merge_gain(0, 1) > 0.0);
        assert!(m.merge_gain(0, 2) < 0.0);
        m.fuse(0, 1);
        assert_eq!(m.cells.len(), 2);
    }

    #[test]
    fn novelty_and_doubt_shrink_with_experience() {
        let mut m = Mind::new(Genome::founder());
        m.perceive(&obs(0.0, 0.0), REST, 0.0, 9, 0);
        let mut last = (m.row_novelty(0, FORWARD), m.doubt(0, FORWARD));
        for _ in 0..20 {
            m.cells[0].rows[FORWARD].add(0, 1.0);
            m.cells[0].rows[FORWARD].learn_flux(0.0, 1.0);
            let now = (m.row_novelty(0, FORWARD), m.doubt(0, FORWARD));
            assert!(now.0 < last.0 && now.1 < last.1);
            last = now;
        }
    }

    #[test]
    fn what_was_not_tried_for_long_becomes_doubtful_again() {
        let mut m = Mind::new(Genome::founder());
        let o = obs(0.0, 0.0);
        for t in 0..60 {
            m.perceive(&o, if t % 2 == 0 { REST } else { FORWARD }, 0.0, 0, t);
        }
        let fresh = m.doubt(0, FORWARD);
        for t in 60..2000 {
            m.perceive(&o, REST, 0.0, 0, t);
        }
        let (stale, known) = (m.doubt(0, FORWARD), m.doubt(0, REST));
        assert!(stale > 5.0 * fresh && stale > 5.0 * known, "fresh {fresh}, stale {stale}, known {known}");
        // Certainty fades, the belief itself does not.
        assert!(m.flux(0, FORWARD).abs() < 1e-3);
    }

    #[test]
    fn dirichlet_information_gain_matches_direct_kl() {
        // Row with two known successors, checked against the KL formula term by term.
        let mut m = Mind::new(Genome::founder());
        m.perceive(&obs(0.0, 0.0), REST, 0.0, 9, 0);
        m.bud_off(0, 0);
        let mut row = Row::default();
        row.add(0, 3.0);
        row.add(1, 1.5);
        m.cells[0].rows[LEFT] = row;
        let c = [3.0 + 1.0 / 3.0, 1.5 + 1.0 / 3.0, 1.0 / 3.0];
        let c0: f64 = c.iter().sum();
        let mut want = 0.0;
        for i in 0..3 {
            let mut post = c;
            post[i] += 1.0;
            let mut kl = ln_gamma(c0 + 1.0) - ln_gamma(c0);
            for k in 0..3 {
                kl += ln_gamma(c[k]) - ln_gamma(post[k]) + (post[k] - c[k]) * (digamma(post[k]) - digamma(c0 + 1.0));
            }
            want += c[i] / c0 * kl;
        }
        assert!((m.row_novelty(0, LEFT) - want).abs() < 1e-6);
    }
}
