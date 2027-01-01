//! Acting: policies are inferred, not looked up. The expected free energy of an action is
//!
//!   G(u) =   risk       KL[ Q(energy' | u) || P(energy | preferences) ]
//!          + horizon * E[ G from there on, as things look now ]
//!          - curiosity  how much lower that will be for knowing what the act turned out to do
//!
//! and an action is drawn from Q(u) = softmax( -precision * G(u) ).
//!
//! Curiosity is not a taste for news as such. Trying an act moves the estimate of what it does for the
//! body by an amount that can be worked out beforehand, `s`: much if the mind is unsure of it here,
//! little if it knows. Most such news changes nothing. It is worth something if it could put another act
//! first, and it is worth it as often as the same choice will come up again:
//!
//!   uses * E[ max(0, news - gap) ],   news ~ N(0, s^2),   gap = what parts the act from its best rival.
//!
//! This is what planning on to the situations in which one will have learned comes to, one look ahead
//! and in closed form (decision theory knows it as the knowledge gradient). It is in the same nats as
//! hunger, so nobody has to say how many nats of news a nat of hunger is worth.
//!
//! The textbook term, information gained as such, is still there for the outside: where acts lead
//! (novelty) and where one is (salience). It counts by a factor that is inherited (`WONDER`) and
//! starts at 0. For what acts do for the body it was worth nothing: it fades long before a choice is
//! settled, and it likes to know useless things as much as useful ones (see the README).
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

use crate::genome::{BETA, CURIOSITY, PRECISION, WONDER};
use crate::math::Rng;
use crate::mind::{Mind, Prospect, Values, GENERAL, KN};

/// Cells refreshed per tick in addition to the ones currently believed in: a quarter of them, up to
/// this many.
const REFRESH: usize = 14;

/// Policies are sequences. Besides "do u, then whatever the cells suggest", the agent considers
/// "do u, then keep going (with the act this body travels by) for this many steps". One step is
/// often too small to make a difference that any cell can represent; several are not.
const STRIDES: [usize; 3] = [2, 5, 12];

/// And before travelling it may do u more than once. With food behind you one turn brings you no nearer.
const TIMES: [usize; 3] = [1, 3, 6];

/// Policies that start with the same act.
const POLICIES: usize = 1 + TIMES.len() * STRIDES.len();

/// E[ max(0, x - gap) ] for x ~ N(0, s^2).
fn surpass(s: f64, gap: f64) -> f64 {
    if s <= 0.0 {
        return 0.0;
    }
    let z = gap / s;
    let density = (-0.5 * z * z).exp() / std::f64::consts::TAU.sqrt();
    // The normal tail by a logistic fit that is never off by more than 0.00015.
    let beyond = 1.0 / (1.0 + (1.5976 * z + 0.07056 * z * z * z).exp());
    (s * (density - z * beyond)).max(0.0)
}

/// Position on the energy axis: lower knot and fraction toward the next.
#[inline]
fn locate(e: f64) -> (usize, f64) {
    let x = e.clamp(0.0, 1.0) * (KN - 1) as f64;
    let i = (x as usize).min(KN - 2);
    (i, x - i as f64)
}

#[inline]
fn at(v: &Values, (i, f): (usize, f64)) -> f64 {
    (v[i] + (v[i + 1] - v[i]) * f as f32) as f64
}

/// exp(-x) for x >= 0 by eight squarings: within 0.2 % where it matters and cheap in bulk.
#[inline]
fn fade(x: f32) -> f32 {
    let mut y = (1.0 - x / 256.0).max(0.0);
    for _ in 0..8 {
        y *= y;
    }
    y
}

impl Mind {
    /// An empty body is a surprise that lasts: hunger at zero, for the whole horizon.
    fn death(&self) -> f64 {
        self.genome.hunger(0.0) / (1.0 - self.genome.horizon())
    }

    /// Probability of each act, given the expected free energy of the policies that start with it.
    fn weigh(&self, scores: &[[f64; POLICIES]]) -> Vec<f64> {
        let best = scores.iter().flatten().cloned().fold(f64::INFINITY, f64::min);
        let precision = self.genome.t[PRECISION];
        let w: Vec<f64> = scores.iter().map(|s| s.iter().map(|g| (-precision * (g - best)).exp()).sum()).collect();
        let z: f64 = w.iter().sum();
        w.into_iter().map(|w| w / z).collect()
    }

    /// Average prospects of a typical state: what an unknown transition is worth.
    fn refresh_typical(&mut self) {
        let mut v = [0.0f32; KN];
        let mut z = 1e-9;
        for c in &self.cells {
            let w = c.visits as f32;
            for k in 0..KN {
                v[k] += w * c.value[k];
            }
            z += c.visits;
        }
        self.vbar = v.map(|x| x / z as f32);
    }

    /// What being in cell `s` promises. A mind that takes its cells for one sees no difference.
    fn worth(&self, s: usize) -> &Values {
        if self.blurred { &self.vbar } else { &self.cells[s].value }
    }

    /// One Bellman-like backup of the risk ahead of cell `s`, for every energy level.
    fn refresh(&mut self, s: usize) {
        let acts = self.acts();
        for u in 0..acts {
            // The guess only matters while experience is thin, and changes slowly.
            let row = &self.cells[s].rows[u];
            let stale = row.guess.is_empty() || (self.clock + s + 7 * u) % 16 == 0;
            if stale && row.n < 20.0 * self.genome.t[BETA] {
                let o = self.centre_of(s).to_vec();
                self.cells[s].rows[u].guess = self.guess_top(&o, u);
            }
        }
        let g = &self.genome;
        let (beta, precision) = (g.t[BETA], g.t[PRECISION] as f32);
        let (horizon, death) = (g.horizon() as f32, self.death() as f32);
        let hunger: Values = std::array::from_fn(|k| g.hunger(k as f64 / (KN - 1) as f64) as f32);
        // Expected free energy of every act at every energy level, and the least of them.
        let mut cost = std::mem::take(&mut self.cost);
        cost.clear();
        let mut best = [f32::INFINITY; KN];
        for u in 0..acts {
            let row = &self.cells[s].rows[u];
            let z = row.n + beta;
            let w = beta / z;
            let (known, open) = if row.guess.is_empty() { (0.0, w) } else { (w * GENERAL, w * (1.0 - GENERAL)) };
            // Average the successors' values first; interpolation along energy is linear anyway.
            let mut future = self.vbar.map(|v| open as f32 * v);
            for e in &row.next {
                let p = e.n / z;
                let v = self.worth(e.to);
                for k in 0..KN {
                    future[k] += p as f32 * v[k];
                }
            }
            for &(to, q) in &row.guess {
                let (p, v) = ((known * q) as f32, self.worth(to));
                for k in 0..KN {
                    future[k] += p * v[k];
                }
            }
            let flux = (self.flux(s, u) * (KN - 1) as f64) as f32;
            let ahead: Values = std::array::from_fn(|k| hunger[k] + horizon * future[k]);
            let mut row: Values = [death; KN];
            for (k, c) in row.iter_mut().enumerate().skip(1) {
                let x = k as f32 + flux;
                if x > 0.0 {
                    let i = (x as usize).min(KN - 2);
                    let f = (x - i as f32).min(1.0);
                    *c = ahead[i] + (ahead[i + 1] - ahead[i]) * f;
                }
            }
            for k in 0..KN {
                best[k] = best[k].min(row[k]);
            }
            cost.push(row);
        }
        let (mut z, mut m) = ([0.0f32; KN], [0.0f32; KN]);
        for row in &cost {
            for k in 0..KN {
                let p = fade(precision * (row[k] - best[k]));
                z[k] += p;
                m[k] += p * row[k];
            }
        }
        let v = &mut self.cells[s].value;
        for k in 0..KN {
            v[k] = m[k] / z[k];
        }
        v[0] = death;
        self.cost = cost;
    }

    /// Expected free energy of travelling on from an imagined sensation, for each stride.
    pub fn stride(&mut self, mut o: Vec<f32>, mut energy: f64) -> [f64; STRIDES.len()] {
        let death = self.death();
        let horizon = self.genome.horizon();
        let gait = self.gait;
        let mut out = [death; STRIDES.len()];
        let mut next = Vec::with_capacity(o.capacity());
        let (mut paid, mut discount, mut k) = (0.0, 1.0, 0);
        for step in 1..=STRIDES[STRIDES.len() - 1] {
            let flux = self.forward[gait].predict(&o, &mut next);
            std::mem::swap(&mut o, &mut next);
            o.iter_mut().for_each(|x| *x = x.clamp(-1.0, 1.0));
            energy += flux;
            if energy <= 0.0 {
                break;
            }
            paid += discount * self.genome.hunger(energy.min(1.0));
            discount *= horizon;
            if step == STRIDES[k] {
                let p = locate(energy);
                let value: f64 = self.place(&o, gait, step as f64).into_iter().map(|(s, q)| q * at(self.worth(s), p)).sum();
                out[k] = paid + discount * value;
                k += 1;
            }
        }
        out
    }

    /// What it is worth to find out more about each act where one is, given what each of them costs as
    /// far as one knows: how much free energy it is expected to save later.
    fn insight(&self, energy: f64, costs: &[f64]) -> Vec<f64> {
        // Nats per unit of energy, as far as the horizon reaches.
        let (i, _) = locate(energy);
        let slope = ((self.vbar[i] - self.vbar[i + 1]) as f64 * (KN - 1) as f64).max(0.0);
        let about = |f: &dyn Fn(usize) -> f64| self.belief.iter().map(|&(s, q)| q * f(s)).sum::<f64>();
        (0..costs.len())
            .map(|u| {
                let doubt = about(&|s| self.doubt(s, u));
                let news = slope * self.forward[u].within.sqrt() * doubt / (1.0 + doubt).sqrt();
                let rival = (0..costs.len()).filter(|&v| v != u).map(|v| costs[v]).fold(f64::INFINITY, f64::min);
                self.genome.t[CURIOSITY] * about(&|s| self.uses(s, u)) * surpass(news, (costs[u] - rival).abs())
            })
            .collect()
    }

    /// Infer what to do. `curiosity` scales everything that is worth doing for the sake of finding
    /// out; the theory says 1, and any other value is an ablation.
    pub fn act(&mut self, energy: f64, curiosity: f64, rng: &mut Rng) -> usize {
        self.refresh_typical();
        self.clock += 1;
        for i in 0..self.belief.len() {
            let s = self.belief[i].0;
            // Successors first, so that news travels back to where the agent stands.
            for u in 0..self.acts() {
                if let Some(e) = self.cells[s].rows[u].next.iter().max_by(|a, b| a.n.total_cmp(&b.n)) {
                    let to = e.to;
                    if i == 0 {
                        self.refresh(to);
                    }
                }
            }
            self.refresh(s);
        }
        for _ in 0..(self.cells.len() / 4).clamp(3, REFRESH) {
            let s = rng.below(self.cells.len());
            self.refresh(s);
        }

        let death = self.death();
        let horizon = self.genome.horizon();
        let (beta, wonder) = (self.genome.t[BETA], self.genome.t[WONDER]);
        let acts = self.acts();
        let mut prospects = vec![Prospect::default(); acts];
        self.pred.clear();
        self.pred.resize(self.cells.len(), 0.0);
        let now: Vec<f32> = self.last.iter().map(|&x| x as f32).collect();
        #[allow(clippy::needless_range_loop)]
        for u in 0..acts {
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
            let mut q: Vec<(usize, f64)> = Vec::with_capacity(self.touched.len());
            for &t in &self.touched {
                let r = self.pred[t];
                self.pred[t] = 0.0;
                future += r * at(self.worth(t), p);
                novelty += r * self.cells[t].novelty * wonder;
                q.push((t, r));
            }
            q.sort_by(|a, b| b.1.total_cmp(&a.1));
            q.truncate(8);
            let mass: f64 = q.iter().map(|x| x.1).sum();
            q.iter_mut().for_each(|x| x.1 /= mass);
            out.salience = if wonder > 0.0 { wonder * mass * self.state_information(&q) } else { 0.0 };
            out.novelty = novelty;
            out.risk = self.genome.hunger(e1.clamp(0.0, 1.0));
            out.future = horizon * future;
            out.total = if e1 <= 0.0 { death } else { out.risk + out.future };
        }

        // Score the longer policies with the forward model and sum them into their first action.
        let mut scores = vec![[f64::INFINITY; POLICIES]; acts];
        for u in 0..acts {
            scores[u][0] = prospects[u].total;
            let mut next = Vec::new();
            let flux = self.forward[u].predict(&now, &mut next);
            let (mut e, mut paid, mut discount, mut done, mut ahead) = (energy + flux, 0.0, horizon, 1, Vec::new());
            for (r, &times) in TIMES.iter().enumerate() {
                while done < times {
                    let flux = self.forward[u].predict(&next, &mut ahead);
                    std::mem::swap(&mut next, &mut ahead);
                    next.iter_mut().for_each(|x| *x = x.clamp(-1.0, 1.0));
                    e += flux;
                    paid += discount * if e > 0.0 { self.genome.hunger(e.min(1.0)) } else { death };
                    discount *= horizon;
                    done += 1;
                }
                if e <= 0.0 {
                    break;
                }
                for (i, far) in self.stride(next.clone(), e).into_iter().enumerate() {
                    let tail = paid + discount * far;
                    let g = prospects[u].risk + tail;
                    scores[u][1 + r * STRIDES.len() + i] = g;
                    if g < prospects[u].total {
                        prospects[u].total = g;
                        prospects[u].future = tail;
                    }
                }
            }
        }
        // So much for what the acts are worth as things look now. Then what is worth finding out.
        let costs: Vec<f64> = prospects.iter().map(|p| p.total).collect();
        let sober = self.weigh(&scores);
        for (u, worth) in self.insight(energy, &costs).into_iter().enumerate() {
            let p = &mut prospects[u];
            p.novelty += worth;
            let bonus = curiosity * (p.salience + p.novelty);
            p.total -= bonus;
            scores[u].iter_mut().for_each(|g| *g -= bonus);
        }
        let w = self.weigh(&scores);
        for (p, (&w, &sober)) in prospects.iter_mut().zip(w.iter().zip(&sober)) {
            (p.p, p.sober) = (w, sober);
        }
        self.prospects = prospects;
        let u = rng.pick(&w);
        self.whim = (1.0 - sober[u] / w[u].max(1e-12)).max(0.0);
        u
    }
}

#[cfg(test)]
mod tests {
    use super::surpass;
    use crate::genome::Genome;
    use crate::math::Rng;
    use crate::mind::{Mind, FEED, FOOD};
    use crate::trials::{corridor, larder};

    /// The claim the whole simulator rests on: same body, same corridor, but one infers what to do and
    /// the other throws dice. It holds for a short corridor; see `lab corridor` for long ones.
    ///
    /// This used to demand that a mind without curiosity does worse. It no longer does: a hungry mind
    /// tries what it does not know because everything it does know costs energy.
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
        let (curious, random) = (survivors(1.0), survivors(f64::NAN));
        println!("of {RUNS}: curious {curious}, random {random}");
        assert!(curious >= 144, "curious agents should almost always survive: {curious}");
        assert!(random <= 8, "{random}");
    }

    /// What is known to work is good enough to live on here, so hunger does not ask for more. Only a
    /// mind to which it is worth something to know looks whether another grip does better.
    #[test]
    fn curiosity_finds_the_better_grip() {
        // Most lives find it either way. Over 240 seeds the difference was 0.029 ± 0.009, and it came from
        // the lives that got stuck with a fair grip: 26 with curiosity, 44 without.
        let opened = |c: f64| (0..60).map(|seed| larder(3, c, seed)).sum::<f64>() / 60.0;
        let (curious, sober, random) = (opened(1.0), opened(0.0), opened(f64::NAN));
        println!("opened: curious {curious:.3}, without curiosity {sober:.3}, random {random:.3}");
        assert!(curious > sober + 0.01 && sober > random + 0.2, "{curious} {sober} {random}");
    }

    #[test]
    fn news_is_worth_something_only_if_it_could_change_ones_mind() {
        // A rival as good: half of the mean absolute deviation. One out of reach: nothing.
        assert!((surpass(1.0, 0.0) - 0.39894).abs() < 1e-4);
        assert!((surpass(1.0, 1.0) - 0.08332).abs() < 2e-4);
        assert!(surpass(1.0, 6.0) < 1e-6 && surpass(0.0, 0.0) == 0.0);
    }

    /// The control that asks what cells are worth to the mind: they differ, but it cannot tell.
    #[test]
    fn a_mind_that_takes_its_cells_for_one_expects_the_same_everywhere() {
        let mut rng = Rng::new(3);
        let mut m = Mind::new(Genome::founder());
        for t in 0..400u32 {
            let good = t / 20 % 2 == 0;
            let mut o = vec![0.0; m.senses()];
            o[FOOD] = if good { 0.9 } else { -0.9 };
            m.perceive(&o, FEED, if good { 0.02 } else { -0.01 }, 99, t);
            m.divide(t, &mut rng);
            m.act(0.5, 1.0, &mut rng);
        }
        assert!(m.cells.len() > 1);
        let differ = |m: &Mind| (1..m.cells.len()).any(|s| m.worth(s) != m.worth(0));
        assert!(differ(&m));
        m.blurred = true;
        assert!(!differ(&m));
    }
}
