//! What an action does in general. One Bayesian linear regression per action predicts the next
//! sensation, and the change in body energy, from the current sensation. All cells share it: it is
//! the prior on transitions that no cell has experienced yet, so that having learned in one place
//! that turning left swings a smell to the right, an agent expects it everywhere.

use crate::mind::Obs;

/// Forgetting per sample: a lawful but drifting world.
const KEEP: f64 = 0.999;

#[derive(Clone)]
pub struct Forward {
    /// Number of senses. Rows and columns `0..d` are senses; `d` is the constant input and, among
    /// the outputs, energy flux.
    d: usize,
    /// Weights, one row of `d + 1` per output.
    m: Vec<f64>,
    /// The same weights in the order they are read: four outputs, input by input, then the next four.
    fast: Vec<f32>,
    /// Posterior covariance of the weights, up to the noise scale.
    p: Vec<f64>,
    /// Residual variance per output.
    pub var: Vec<f64>,
    pub n: f64,
    /// When this act was last used.
    pub seen: u32,
    /// Variance of what the act does for the body: from one look to the next in the same cell, and
    /// between what cells find and what this general model expects there.
    pub within: f64,
    between: f64,
    looks: (f64, f64),
}

/// Four-lane length of a sensation with its constant input.
fn padded(d: usize) -> usize {
    (d + 1).div_ceil(4) * 4
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl Forward {
    /// Before any experience: things stay as they are, and nothing costs or feeds.
    pub fn new(d: usize) -> Self {
        let x = d + 1;
        let unit = |i: usize| (i % (x + 1) == 0) as u8 as f64;
        let mut m: Vec<f64> = (0..x * x).map(unit).collect();
        m[x * x - 1] = 0.0;
        let var = (0..x).map(|i| if i < d { 0.08 } else { 1e-4 }).collect();
        let (fast, p) = (vec![0.0; x * padded(d)], (0..x * x).map(unit).collect());
        // At first one's own experience somewhere counts as much as two looks' worth of generalities.
        let mut f = Forward { d, m, fast, p, var, n: 0.0, seen: 0, within: 1e-4, between: 0.5e-4, looks: (8.0, 8.0) };
        f.transpose();
        f
    }

    fn transpose(&mut self) {
        let x = self.d + 1;
        for i in 0..x {
            for j in 0..x {
                self.fast[(i / 4 * x + j) * 4 + i % 4] = self.m[i * x + j] as f32;
            }
        }
    }

    /// The same knowledge for a body whose sense `i` used to be sense `from[i]`.
    pub fn through(&self, from: &[Option<usize>]) -> Forward {
        let mut f = Forward::new(from.len());
        let (x, old) = (f.d + 1, self.d + 1);
        let origin = |i: usize| if i < from.len() { from[i] } else { Some(self.d) };
        for i in 0..x {
            for j in 0..x {
                if let (Some(a), Some(b)) = (origin(i), origin(j)) {
                    f.p[i * x + j] = self.p[a * old + b];
                    f.m[i * x + j] = self.m[a * old + b];
                    // Two copies of one sense say the same thing; neither may count it twice.
                    let copies = (0..from.len()).filter(|&k| from[k] == Some(b)).count().max(1) as f64;
                    f.m[i * x + j] /= if j < f.d { copies } else { 1.0 };
                }
            }
            if let Some(a) = origin(i) {
                f.var[i] = self.var[a];
            }
            f.p[i * x + i] = f.p[i * x + i].max(0.02);
        }
        f.n = self.n.min(200.0);
        (f.within, f.between, f.looks) = (self.within, self.between, (self.looks.0.min(50.0), self.looks.1.min(50.0)));
        f.seen = self.seen;
        f.transpose();
        f
    }

    fn design(&self, o: &[f64]) -> Vec<f64> {
        let mut x = Vec::with_capacity(self.d + 1);
        x.extend_from_slice(o);
        x.push(1.0);
        x
    }

    /// The next sensation and energy flux. `next` may hold anything; it is overwritten, with zeros
    /// after the last sense so that it can be scanned four at a time.
    pub fn predict(&self, o: &[f32], next: &mut Vec<f32>) -> f64 {
        // Four outputs at a time, down all inputs, so that they can stay in one register.
        next.clear();
        for block in self.fast.chunks_exact(4 * (self.d + 1)) {
            let (weights, constant) = block.split_at(4 * self.d);
            let mut y: [f32; 4] = constant.try_into().unwrap();
            for (x, m) in o.iter().zip(weights.chunks_exact(4)) {
                for i in 0..4 {
                    y[i] += x * m[i];
                }
            }
            next.extend_from_slice(&y);
        }
        std::mem::take(&mut next[self.d]) as f64
    }

    pub fn flux(&self, o: &[f32]) -> f64 {
        let row = &self.m[self.d * (self.d + 1)..];
        row[self.d] + row.iter().zip(o).map(|(m, &o)| m * o as f64).sum::<f64>()
    }

    /// How uncertain the predicted flux is, as a variance in units of its noise, when `keep` of what was
    /// known at the last use still holds. One more look is worth 1/2 ln(1 + this) nats.
    pub fn doubt(&self, o: &[f32], keep: f64) -> f64 {
        let x: Vec<f64> = o[..self.d].iter().map(|&v| v as f64).chain([1.0]).collect();
        let known: f64 = self.p.chunks_exact(x.len()).zip(&x).map(|(row, a)| a * dot(row, &x)).sum();
        keep * known + (1.0 - keep) * dot(&x, &x)
    }

    /// Learn how much it matters where the act is done, from what it has just done in a cell: how far
    /// off the general model was, and, if the cell had seen the act before, how far off and how often.
    pub fn compare(&mut self, general: f64, local: Option<(f64, f64)>) {
        const LOOKS: f64 = 200.0;
        if let Some((error, n)) = local {
            self.looks.0 = (self.looks.0 + 1.0).min(LOOKS);
            self.within += (error * error / (1.0 + 1.0 / n) - self.within) / self.looks.0;
        }
        self.looks.1 = (self.looks.1 + 1.0).min(LOOKS);
        self.between += (general * general - self.within - self.between) / self.looks.1;
    }

    /// How many looks in one cell the general model is worth there. Many, if the act does the same
    /// everywhere; hardly any, if it all depends on the place.
    pub fn strength(&self) -> f64 {
        (self.within / self.between.max(0.02 * self.within)).clamp(0.05, 50.0)
    }

    /// Lose certainty, though not the beliefs themselves: move toward the uncertainty of the start.
    pub fn wear(&mut self, keep: f64) {
        self.p.iter_mut().for_each(|p| *p *= keep);
        self.p.iter_mut().step_by(self.d + 2).for_each(|p| *p += 1.0 - keep);
    }

    /// Exact conjugate update (recursive least squares).
    pub fn learn(&mut self, o: &Obs, next: &Obs, flux: f64) {
        let n = self.d + 1;
        let x = self.design(o);
        let px: Vec<f64> = self.p.chunks_exact(n).map(|row| dot(row, &x)).collect();
        let s = KEEP + dot(&x, &px);
        self.n = (self.n + 1.0).min(1000.0);
        let k = 1.0 / (self.n + 4.0);
        for (i, row) in self.m.chunks_exact_mut(n).enumerate() {
            let y = if i < self.d { next[i] } else { flux };
            let e = y - dot(row, &x);
            for (m, p) in row.iter_mut().zip(&px) {
                *m += e * p / s;
            }
            self.var[i] += k * (e * e / s - self.var[i]);
        }
        for (i, row) in self.p.chunks_exact_mut(n).enumerate() {
            for (p, q) in row.iter_mut().zip(&px) {
                // Keep the prior's worth of uncertainty in directions never excited.
                *p = (*p - px[i] * q / s) / KEEP;
            }
            row[i] = row[i].min(1.0);
        }
        self.transpose();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    fn taught() -> Forward {
        let mut rng = Rng::new(2);
        let mut f = Forward::new(3);
        for _ in 0..60 {
            let a = 6.283 * rng.f();
            let turn = |a: f64| vec![0.0, a.cos(), a.sin()];
            f.learn(&turn(a), &turn(a - 0.7), -0.002);
        }
        f
    }

    #[test]
    fn learns_that_turning_rotates_the_smell() {
        let mut p = Vec::new();
        let flux = taught().predict(&[0.0, 1.0, 0.0], &mut p);
        assert!((p[1] - 0.7f32.cos()).abs() < 0.03 && (p[2] + 0.7f32.sin()).abs() < 0.03, "{p:?}");
        assert!((flux + 0.002).abs() < 2e-4);
    }

    #[test]
    fn learns_whether_the_place_matters() {
        // Two acts, ten places the general model cannot tell apart. One act brings the same everywhere.
        let strength = |depends: f64| {
            let mut rng = Rng::new(4);
            let mut f = Forward::new(1);
            let worth: Vec<f64> = (0..10).map(|_| 0.02 * depends * rng.normal()).collect();
            let mut seen = [(0.0f64, 0.0f64); 10];
            for _ in 0..400 {
                let k = rng.below(10);
                let flux = worth[k] + 0.005 * rng.normal();
                let (mean, n) = seen[k];
                f.compare(flux - f.flux(&[0.0]), (n > 0.0).then_some((flux - mean, n)));
                f.learn(&vec![0.0], &vec![0.0], flux);
                seen[k] = (mean + (flux - mean) / (n + 1.0), n + 1.0);
            }
            f.strength()
        };
        let (same, depends) = (strength(0.0), strength(1.0));
        assert!(same > 10.0 && depends < 0.5, "{same} {depends}");
    }

    #[test]
    fn knowledge_survives_a_change_of_senses() {
        // The first sense is lost, a new one appears in front, and one is duplicated.
        let f = taught().through(&[None, Some(2), Some(1), Some(1)]);
        let mut p = Vec::new();
        f.predict(&[0.3, 0.0, 1.0, 1.0], &mut p);
        assert!((p[0] - 0.3).abs() < 1e-6, "an unknown sense stays as it is: {p:?}");
        assert!((p[1] + 0.7f32.sin()).abs() < 0.03 && (p[2] - 0.7f32.cos()).abs() < 0.03, "{p:?}");
    }
}
