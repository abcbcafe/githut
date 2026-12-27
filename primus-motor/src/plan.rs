//! Acting: policies are inferred, not looked up. The expected free energy of an action is
//!
//!   G(u) =   risk       KL[ Q(energy' | u) || P(energy | preferences) ]
//!          - salience   I( o' ; s' | u )        what a look would reveal about where I am
//!          - novelty    I( o' ; theta | u )     what trying would teach me about how things work
//!          + horizon * E[ G from there on ]
//!
//! and an action is drawn from Q(u) = softmax( -precision * G(u) ).
//!
//! There is no preference over anything outside the body, so ambiguity about the outside enters
//! only through salience: with flat preferences, risk + ambiguity = -salience + constant.
//! Body energy is sensed directly and its predicted change is a point estimate, so risk reduces to
//! the surprise of the predicted energy under the preference.
//!
//! The tail is a backward induction over cells: G(s, e) for each hidden state and body energy,
//! treating the future state as known (as sophisticated inference does at its leaves). Only the
//! first step uses the full belief. A bounded number of cells is refreshed per tick, so a mind can
//! grow without slowing down its owner's planning.

use crate::math::Rng;
use crate::mind::{Mind, Obs, Prospect, FORWARD, GENERAL, KN, U};

/// Cells refreshed per tick in addition to the ones currently believed in.
const REFRESH: usize = 14;

/// Policies are sequences. Besides "do u, then whatever the cells suggest", the agent considers
/// "do u, then keep going forward for this many steps". One step is often too small to make a
/// difference that any cell can represent; several are not.
const STRIDES: [usize; 3] = [2, 5, 12];

/// Position on the energy axis: lower knot and fraction toward the next.
#[inline]
fn locate(e: f64) -> (usize, f64) {
    let x = e.clamp(0.0, 1.0) * (KN - 1) as f64;
    let i = (x as usize).min(KN - 2);
    (i, x - i as f64)
}

#[inline]
fn at(v: &[f64; KN], (i, f): (usize, f64)) -> f64 {
    v[i] + (v[i + 1] - v[i]) * f
}

impl Mind {
    /// An empty body is a surprise that lasts: hunger at zero, for the whole horizon.
    fn death(&self) -> f64 {
        self.genome.hunger(0.0) / (1.0 - self.genome.horizon)
    }

    /// Average prospects of a typical state: what an unknown transition is worth.
    fn refresh_typical(&mut self) {
        let mut v = [0.0; KN];
        let mut nov = 0.0;
        let mut z = 1e-9;
        for c in &self.cells {
            for k in 0..KN {
                v[k] += c.visits * c.value[k];
            }
            nov += c.visits * c.novelty;
            z += c.visits;
        }
        self.vbar = v.map(|x| x / z);
        self.nbar = nov / z;
    }

    /// One Bellman-like backup of the expected free energy at cell `s`, for every energy level.
    fn refresh(&mut self, s: usize, curiosity: f64) {
        for u in 0..U {
            // The guess only matters while experience is thin, and changes slowly.
            let row = &self.cells[s].rows[u];
            let stale = row.guess.is_empty() || (self.clock + s + 7 * u) % 16 == 0;
            if stale && row.n < 20.0 * self.genome.beta {
                let o = self.centre_of(s);
                self.cells[s].rows[u].guess = self.guess_top(&o, u);
            }
        }
        let novelty: [f64; U] = std::array::from_fn(|u| self.novelty(s, u));
        let g = &self.genome;
        let death = self.death();
        let mut cost = [[0.0; U]; KN];
        for u in 0..U {
            let row = &self.cells[s].rows[u];
            let z = row.n + g.beta;
            let w = g.beta / z;
            let flux = self.flux(s, u);
            let mut gain = novelty[u] + w * self.nbar;
            for e in &row.next {
                gain += e.n / z * self.cells[e.to].novelty;
            }
            let (known, open) = if row.guess.is_empty() { (0.0, w) } else { (w * GENERAL, w * (1.0 - GENERAL)) };
            // Average the successors' values first; interpolation along energy is linear anyway.
            let mut future = self.vbar.map(|v| open * v);
            let successors = row.next.iter().map(|e| (e.to, e.n / z)).chain(row.guess.iter().map(|&(to, q)| (to, known * q)));
            for (to, p) in successors {
                for (f, v) in future.iter_mut().zip(&self.cells[to].value) {
                    *f += p * v;
                }
            }
            for k in 1..KN {
                let e1 = k as f64 / (KN - 1) as f64 + flux;
                cost[k][u] = if e1 <= 0.0 {
                    death
                } else {
                    g.hunger(e1.min(1.0)) - curiosity * gain + g.horizon * at(&future, locate(e1))
                };
            }
        }
        let precision = g.precision;
        let v = &mut self.cells[s].value;
        v[0] = death;
        for k in 1..KN {
            let best = cost[k].iter().cloned().fold(f64::INFINITY, f64::min);
            let (mut z, mut m) = (0.0, 0.0);
            for &c in &cost[k] {
                let gap = precision * (c - best);
                if gap < 15.0 {
                    let p = (-gap).exp();
                    z += p;
                    m += p * c;
                }
            }
            v[k] = m / z;
        }
    }

    /// Expected free energy of walking straight on from an imagined sensation, for each stride.
    pub fn stride(&mut self, mut o: Obs, mut energy: f64, curiosity: f64) -> [f64; STRIDES.len()] {
        let death = self.death();
        let horizon = self.genome.horizon;
        let mut out = [death; STRIDES.len()];
        let (mut paid, mut discount, mut k) = (0.0, 1.0, 0);
        for step in 1..=STRIDES[STRIDES.len() - 1] {
            let (next, flux) = self.forward[FORWARD].predict(&o);
            o = next.map(|x| x.clamp(-1.0, 1.0));
            energy += flux;
            if energy <= 0.0 {
                break;
            }
            paid += discount * self.genome.hunger(energy.min(1.0));
            discount *= horizon;
            if step == STRIDES[k] {
                let p = locate(energy);
                let (mut value, mut gain) = (0.0, 0.0);
                for (s, q) in self.place(&o, FORWARD, step as f64) {
                    value += q * at(&self.cells[s].value, p);
                    gain += q * (self.novelty(s, FORWARD) + self.cells[s].novelty);
                }
                // What is learned on the way, taking the far end as typical of it.
                let learned = curiosity * gain * (1.0 - discount) / (1.0 - horizon);
                out[k] = paid - learned + discount * value;
                k += 1;
            }
        }
        out
    }

    /// Infer what to do. `curiosity` scales both epistemic terms; the theory says 1, and any other
    /// value is an ablation.
    pub fn act(&mut self, energy: f64, curiosity: f64, rng: &mut Rng) -> usize {
        self.refresh_typical();
        self.clock += 1;
        for i in 0..self.belief.len() {
            let s = self.belief[i].0;
            // Successors first, so that news travels back to where the agent stands.
            for u in 0..U {
                if let Some(e) = self.cells[s].rows[u].next.iter().max_by(|a, b| a.n.total_cmp(&b.n)) {
                    let to = e.to;
                    if i == 0 {
                        self.refresh(to, curiosity);
                    }
                }
            }
            self.refresh(s, curiosity);
        }
        for _ in 0..REFRESH {
            let s = rng.below(self.cells.len());
            self.refresh(s, curiosity);
        }

        let death = self.death();
        let horizon = self.genome.horizon;
        let beta = self.genome.beta;
        let mut prospects = [Prospect::default(); U];
        self.pred.clear();
        self.pred.resize(self.cells.len(), 0.0);
        #[allow(clippy::needless_range_loop)]
        for u in 0..U {
            let out = &mut prospects[u];
            let mut unknown = 0.0;
            let mut novelty = 0.0;
            let mut flux = 0.0;
            self.touched.clear();
            for i in 0..self.belief.len() {
                let (s, q) = self.belief[i];
                novelty += q * self.novelty(s, u);
                let row = &self.cells[s].rows[u];
                let z = row.n + beta;
                unknown += q * beta / z;
                flux += q * self.flux(s, u);
                for e in &row.next {
                    if self.pred[e.to] == 0.0 {
                        self.touched.push(e.to);
                    }
                    self.pred[e.to] += q * e.n / z;
                }
            }
            let now = self.last;
            for (to, g) in self.guess_top(&now, u) {
                if self.pred[to] == 0.0 {
                    self.touched.push(to);
                }
                self.pred[to] += unknown * GENERAL * g;
            }
            unknown *= 1.0 - GENERAL;
            let e1 = energy + flux;
            let p = locate(e1);
            let mut future = unknown * at(&self.vbar, p);
            novelty += unknown * self.nbar;
            let mut q: Vec<(usize, f64)> = Vec::with_capacity(self.touched.len());
            for &t in &self.touched {
                let r = self.pred[t];
                self.pred[t] = 0.0;
                future += r * at(&self.cells[t].value, p);
                novelty += r * self.cells[t].novelty;
                q.push((t, r));
            }
            q.sort_by(|a, b| b.1.total_cmp(&a.1));
            q.truncate(8);
            let mass: f64 = q.iter().map(|x| x.1).sum();
            q.iter_mut().for_each(|x| x.1 /= mass);
            out.salience = mass * self.state_information(&q);
            out.novelty = novelty;
            out.risk = self.genome.hunger(e1.clamp(0.0, 1.0));
            out.future = horizon * future;
            out.total = if e1 <= 0.0 {
                death
            } else {
                out.risk - curiosity * (out.salience + out.novelty) + out.future
            };
        }

        // Score the longer policies with the forward model and sum them into their first action.
        let mut scores = [[f64::INFINITY; 1 + STRIDES.len()]; U];
        for u in 0..U {
            scores[u][0] = prospects[u].total;
            let (next, flux) = self.forward[u].predict(&self.last);
            let known = prospects[u].risk - curiosity * (prospects[u].salience + prospects[u].novelty);
            for (i, tail) in self.stride(next, energy + flux, curiosity).into_iter().enumerate() {
                let g = known + horizon * tail;
                scores[u][1 + i] = g;
                if g < prospects[u].total {
                    prospects[u].total = g;
                    prospects[u].future = horizon * tail;
                }
            }
        }
        let best = scores.iter().flatten().cloned().fold(f64::INFINITY, f64::min);
        let w: [f64; U] =
            std::array::from_fn(|u| scores[u].iter().map(|g| (-self.genome.precision * (g - best)).exp()).sum());
        let z: f64 = w.iter().sum();
        for (p, w) in prospects.iter_mut().zip(&w) {
            p.p = w / z;
        }
        self.prospects = prospects;
        rng.pick(&w)
    }
}

#[cfg(test)]
mod tests {
    use crate::trials::corridor;

    /// The claim the whole simulator rests on, with its controls: same body, same corridor.
    /// It holds for a short corridor. In long ones curiosity costs more than it finds; see
    /// `lab corridor` and the README.
    #[test]
    fn finds_food_it_was_never_told_about() {
        const RUNS: u64 = 160;
        let survivors = |c: f64| -> usize {
            std::thread::scope(|scope| {
                let jobs: Vec<_> = (0..4)
                    .map(|k| scope.spawn(move || (k..RUNS).step_by(4).filter(|&s| corridor(6, c, s).1).count()))
                    .collect();
                jobs.into_iter().map(|j| j.join().unwrap()).sum()
            })
        };
        let (curious, incurious, random) = (survivors(1.0), survivors(0.0), survivors(f64::NAN));
        println!("of {RUNS}: curious {curious}, incurious {incurious}, random {random}");
        assert!(curious >= 144, "curious agents should almost always survive: {curious}");
        assert!(curious > incurious, "{curious} against {incurious}");
        assert!(random <= 8, "{random}");
    }
}
