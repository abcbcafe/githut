//! Depth. A context level is an infinite hidden Markov model whose data are the states of the
//! level below, read in windows of `TAU` steps. It therefore runs `TAU` times slower, and since
//! every level only ever sees "a sequence of states", the same code stacks without limit.
//!
//! A level talks downward through one thing: the *base measure* of the level below, i.e. what to
//! expect wherever the level below has no direct experience of its own.
//!
//! The top level is always a candidate. It listens and learns but is not part of the body. It is
//! admitted when the evidence says predictions are better with it than without it, and at that
//! moment a new candidate starts listening to it.

use crate::math::{ln_gamma, normalise_ln};
use crate::mind::Row;

/// Steps of the level below per step of this one.
pub const TAU: usize = 6;
/// Nats of accumulated evidence needed to admit a level (odds of about 400 : 1), or to drop it.
const ADMIT: f64 = 6.0;
const DROP: f64 = -3.0;
/// Weight of the fallback inside a context: contexts are vague about states they rarely saw.
const DELTA: f64 = 2.0;
/// Chance that the next window belongs to no known context.
const UNKNOWN: f64 = 0.05;
const EMIT_MEMORY: f64 = 2000.0;
const POPULARITY_MEMORY: f64 = 2000.0;

pub struct Cx<'a> {
    pub alpha: f64,
    pub beta: f64,
    pub afford: usize,
    pub tick: u32,
    pub next_id: &'a mut u32,
}

/// One hidden cause of a stretch of experience.
#[derive(Clone)]
pub struct Context {
    /// How often each state below occurred while this context held.
    pub emit: Vec<(usize, f64)>,
    pub total: f64,
    pub next: Row,
    pub visits: f64,
    pub id: u32,
    pub born: u32,
    pub x: f64,
    pub y: f64,
    pub px: f64,
    pub py: f64,
}

impl Context {
    fn count(&self, child: usize) -> f64 {
        self.emit.iter().find(|e| e.0 == child).map_or(0.0, |e| e.1)
    }

    fn add(&mut self, child: usize, w: f64) {
        self.total += w;
        match self.emit.iter_mut().find(|e| e.0 == child) {
            Some(e) => e.1 += w,
            None => self.emit.push((child, w)),
        }
        if self.total > EMIT_MEMORY {
            let k = EMIT_MEMORY / self.total;
            self.emit.iter_mut().for_each(|e| e.1 *= k);
            self.emit.retain(|e| e.1 > 0.02);
            self.total = self.emit.iter().map(|e| e.1).sum();
        }
    }
}

#[derive(Clone)]
pub struct Level {
    pub cells: Vec<Context>,
    /// Q(z) for the current window, updated at every step of the level below.
    pub belief: Vec<f64>,
    /// The rest of the belief: "this is none of the contexts I know". It expects whatever is
    /// popular overall, so a level is never confidently wrong for long.
    pub unknown: f64,
    /// Accumulated ln evidence for having this level rather than not.
    pub lbf: f64,
    pub live: bool,
    pub popularity_total: f64,
    window: Vec<usize>,
    /// Posterior at the end of the last window.
    last: Vec<(usize, f64)>,
    /// What this level currently predicts for the level below.
    down: Vec<f64>,
}

impl Level {
    pub fn new() -> Self {
        Level {
            cells: Vec::new(),
            belief: Vec::new(),
            unknown: 1.0,
            lbf: 0.0,
            live: false,
            popularity_total: 0.0,
            window: Vec::new(),
            last: Vec::new(),
            down: Vec::new(),
        }
    }

    /// Prepare the base measure for the level below: P(s) = sum over z of Q(z) P(s | z).
    /// `pop` is the plain popularity it would otherwise use. Returns the mass on a new state.
    pub fn predict(&mut self, pop: &[f64], pop_new: f64) -> f64 {
        self.down.clear();
        if self.cells.is_empty() {
            self.down.extend_from_slice(pop);
            return pop_new;
        }
        let mut back = self.unknown;
        for (c, &q) in self.cells.iter().zip(&self.belief) {
            back += q * DELTA / (c.total + DELTA);
        }
        self.down.extend(pop.iter().map(|p| back * p));
        for (c, &q) in self.cells.iter().zip(&self.belief) {
            if q > 1e-4 {
                let k = q / (c.total + DELTA);
                for &(s, n) in &c.emit {
                    self.down[s] += k * n;
                }
            }
        }
        back * pop_new
    }

    pub fn expects(&self, s: usize) -> f64 {
        self.down[s]
    }

    pub fn weigh(&mut self, evidence: f64) {
        // Leaky and bounded, so that a level can lose its place when the world changes.
        self.lbf = (self.lbf * 0.9995 + evidence.clamp(-3.0, 3.0)).clamp(-20.0, 60.0);
    }

    /// Feed one state to the lowest context level and let completed windows rise.
    pub fn climb(levels: &mut [Level], seen: usize, pop: &[f64], cx: &mut Cx) -> usize {
        let Some((me, above)) = levels.split_first_mut() else { return 0 };
        me.filter(seen, pop);
        me.window.push(seen);
        if me.window.len() < TAU {
            return 0;
        }
        let (winner, mut grown) = me.close_window(pop, above.first_mut(), cx);
        if me.live {
            let total = me.popularity_total.max(1e-9);
            let my_pop: Vec<f64> = me.cells.iter().map(|c| c.visits / total).collect();
            grown += Level::climb(above, winner, &my_pop, cx);
        }
        grown
    }

    /// Within a window the context is constant, so evidence simply accumulates.
    fn filter(&mut self, seen: usize, pop: &[f64]) {
        self.unknown *= pop[seen];
        let mut z = self.unknown;
        for (c, q) in self.cells.iter().zip(self.belief.iter_mut()) {
            *q *= (c.count(seen) + DELTA * pop[seen]) / (c.total + DELTA);
            z += *q;
        }
        if z > 0.0 {
            self.belief.iter_mut().for_each(|q| *q /= z);
            self.unknown /= z;
        }
    }

    /// The end of a window is one tick of this level: infer, grow, learn, and predict the next.
    fn close_window(&mut self, pop: &[f64], above: Option<&mut Level>, cx: &mut Cx) -> (usize, usize) {
        let window = std::mem::take(&mut self.window);
        let n = self.cells.len();

        let total = self.popularity_total + cx.alpha;
        let pop_new = cx.alpha / total;
        let mine: Vec<f64> = self.cells.iter().map(|c| c.visits / total).collect();
        let mut trans = vec![0.0; n];
        let mut w = if self.last.is_empty() { 1.0 } else { 0.0 };
        for &(z, q) in &self.last {
            let row = &self.cells[z].next;
            let k = row.n + cx.beta;
            w += q * cx.beta / k;
            for e in &row.next {
                trans[e.to] += q * e.n / k;
            }
        }

        // ln P(window | z), Pólya-urn style: each symbol sharpens expectations for the next.
        let bag = |emit: &dyn Fn(usize) -> f64, total: f64| -> f64 {
            let mut l = 0.0;
            for (t, &s) in window.iter().enumerate() {
                let seen = window[..t].iter().filter(|&&x| x == s).count() as f64;
                l += ((emit(s) + seen + DELTA * pop[s].max(1e-6)) / (total + t as f64 + DELTA)).ln();
            }
            l
        };
        let lik: Vec<f64> = self.cells.iter().map(|c| bag(&|s| c.count(s), c.total)).collect();
        let lik_new = bag(&|_| 0.0, 0.0);

        // With and without the level above; the difference is its evidence.
        let score = |base: &dyn Fn(usize) -> f64, base_new: f64| -> (Vec<f64>, f64) {
            let mut j: Vec<f64> = (0..n).map(|z| (trans[z] + w * base(z)).max(1e-300).ln() + lik[z]).collect();
            j.push((w * base_new).max(1e-300).ln() + lik_new);
            let l = normalise_ln(&mut j);
            (j, l)
        };
        let (mut post, l_pop) = score(&|z| mine[z], pop_new);
        if let Some(up) = above {
            let up_new = up.predict(&mine, pop_new);
            let (p, l_ctx) = score(&|z| up.expects(z), up_new);
            if self.live {
                up.weigh(l_ctx - l_pop);
            }
            if up.live {
                post = p;
            }
        }

        // Same rule as for cells: a context is born when it is the best explanation available.
        // A candidate level is only an idea, so it grows for free; a live one is tissue.
        let mut grown = 0;
        let q_new = post.pop().unwrap();
        let wants = n == 0 || post.iter().all(|&q| q < q_new);
        if wants && (n == 0 || !self.live || cx.afford > 0) {
            if self.live && n > 0 {
                cx.afford -= 1;
                grown = 1;
            }
            self.cells.push(Context {
                emit: Vec::new(),
                total: 0.0,
                next: Row::default(),
                visits: 0.0,
                id: *cx.next_id,
                born: cx.tick,
                x: 0.0,
                y: 0.0,
                px: 0.0,
                py: 0.0,
            });
            *cx.next_id += 1;
            post.push(q_new);
        }
        let z: f64 = post.iter().sum();
        post.iter_mut().for_each(|q| *q /= z.max(1e-300));

        let mut winner = 0;
        let mut now = Vec::new();
        for (i, &q) in post.iter().enumerate() {
            if q > post[winner] {
                winner = i;
            }
            if q > 0.05 {
                now.push((i, q));
            }
        }
        for &(i, q) in &now {
            for &s in &window {
                self.cells[i].add(s, q);
            }
            self.cells[i].visits += q;
        }
        for &(i, q) in &self.last {
            for &(j, r) in &now {
                self.cells[i].next.add(j, q * r);
            }
        }
        self.popularity_total += 1.0;
        if self.popularity_total > POPULARITY_MEMORY {
            let k = POPULARITY_MEMORY / self.popularity_total;
            self.cells.iter_mut().for_each(|c| c.visits *= k);
            self.popularity_total *= k;
        }

        // Prior for the next window.
        let n = self.cells.len();
        let total = self.popularity_total.max(1e-9);
        self.belief.clear();
        self.belief.resize(n, 0.0);
        for &(z, q) in &now {
            let row = &self.cells[z].next;
            let k = row.n + cx.beta;
            for e in &row.next {
                self.belief[e.to] += q * e.n / k;
            }
            for (b, c) in self.belief.iter_mut().zip(&self.cells) {
                *b += q * cx.beta / k * c.visits / total;
            }
        }
        self.belief.iter_mut().for_each(|b| *b *= 1.0 - UNKNOWN);
        self.unknown = UNKNOWN;
        self.last = now;
        (winner, grown)
    }

    /// Admit the candidate if it has earned it, and start a new one above; drop levels that no
    /// longer pay their way. There is no maximum.
    pub fn settle_depth(levels: &mut Vec<Level>) {
        for i in 0..levels.len() {
            if levels[i].live && levels[i].lbf < DROP {
                levels[i].live = false;
                levels[i].lbf = 0.0;
                levels.truncate(i + 1);
                return;
            }
        }
        let top = levels.last_mut().unwrap();
        if top.lbf > ADMIT && top.cells.len() >= 2 {
            top.live = true;
            levels.push(Level::new());
        }
    }

    /// Model reduction for contexts: fuse the pair (i, j) if one context explains both histories.
    pub fn reduce(levels: &mut [Level], at: usize, i: usize, j: usize, alpha: f64, children: usize) -> bool {
        let (me, above) = levels[at..].split_first_mut().unwrap();
        let (a, b) = (&me.cells[i], &me.cells[j]);
        let d = DELTA / children.max(1) as f64;
        let ev = |f: &dyn Fn(usize) -> f64, total: f64| -> f64 {
            let mut l = ln_gamma(DELTA) - ln_gamma(DELTA + total);
            for &(s, _) in a.emit.iter().chain(b.emit.iter().filter(|e| a.count(e.0) == 0.0)) {
                l += ln_gamma(d + f(s)) - ln_gamma(d);
            }
            l
        };
        let gain = ev(&|s| a.count(s) + b.count(s), a.total + b.total) - ev(&|s| a.count(s), a.total) - ev(&|s| b.count(s), b.total)
            - (alpha.ln() + ln_gamma(a.visits.max(0.1)) + ln_gamma(b.visits.max(0.1)) - ln_gamma(a.visits + b.visits + 0.1));
        if gain <= 0.0 {
            return false;
        }
        let gone = me.cells[j].clone();
        for &(s, w) in &gone.emit {
            me.cells[i].add(s, w);
        }
        for e in &gone.next.next {
            me.cells[i].next.add(e.to, e.n);
        }
        me.cells[i].visits += gone.visits;
        let last = me.cells.len() - 1;
        let new_index = |k: usize| if k == last { j } else { k };
        let map = |k: usize| Some(if k == j { new_index(i) } else { new_index(k) });
        me.cells.swap_remove(j);
        for c in me.cells.iter_mut() {
            c.next.remap(map);
        }
        let mass = me.belief[j];
        me.belief.swap_remove(j);
        me.belief[new_index(i)] += mass;
        let old = std::mem::take(&mut me.last);
        for (z, q) in old {
            let t = map(z).unwrap();
            match me.last.iter_mut().find(|e| e.0 == t) {
                Some(e) => e.1 += q,
                None => me.last.push((t, q)),
            }
        }
        if let Some(up) = above.first_mut() {
            up.remap_children(map);
        }
        true
    }

    /// A cell below divided; `share` of what it stood for now belongs to the newcomer.
    pub fn split_child(&mut self, mother: usize, daughter: usize, share: f64) {
        for c in self.cells.iter_mut() {
            if let Some(e) = c.emit.iter_mut().find(|e| e.0 == mother) {
                let moved = e.1 * share;
                e.1 -= moved;
                c.emit.push((daughter, moved));
            }
        }
    }

    /// The level below renumbered its cells.
    pub fn remap_children(&mut self, map: impl Fn(usize) -> Option<usize>) {
        for c in self.cells.iter_mut() {
            let old = std::mem::take(&mut c.emit);
            c.total = 0.0;
            for (s, n) in old {
                if let Some(t) = map(s) {
                    c.total += n;
                    match c.emit.iter_mut().find(|e| e.0 == t) {
                        Some(e) => e.1 += n,
                        None => c.emit.push((t, n)),
                    }
                }
            }
        }
        self.window = self.window.iter().filter_map(|&s| map(s)).collect();
    }
}

impl Default for Level {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    /// Two regimes over the same four symbols. Only the regime makes the next symbol predictable.
    #[test]
    fn a_level_is_admitted_when_there_is_context_and_not_otherwise() {
        for structured in [true, false] {
            let mut rng = Rng::new(9);
            let mut levels = vec![Level::new()];
            let mut id = 0;
            let pop = [0.25; 4];
            for t in 0..6000u32 {
                let regime = (t / 60) % 2;
                let s = if structured { (regime as usize) * 2 + rng.below(2) } else { rng.below(4) };
                levels[0].predict(&pop, 0.0);
                let e = levels[0].expects(s).ln() - pop[s].ln();
                levels[0].weigh(e);
                let mut cx = Cx { alpha: 1.0, beta: 1.0, afford: 9, tick: t, next_id: &mut id };
                Level::climb(&mut levels, s, &pop, &mut cx);
                Level::settle_depth(&mut levels);
            }
            assert_eq!(levels[0].live, structured);
        }
    }
}
