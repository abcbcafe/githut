//! What an action does in general. One Bayesian linear regression per action predicts the next
//! sensation, and the change in body energy, from the current sensation. All cells share it: it is
//! the prior on transitions that no cell has experienced yet, so that having learned in one place
//! that turning left swings a smell to the right, an agent expects it everywhere.

use crate::mind::{Obs, D};

const X: usize = D + 1;
const Y: usize = D + 1;
/// Forgetting per sample: a lawful but drifting world.
const KEEP: f64 = 0.999;

#[derive(Clone)]
pub struct Forward {
    /// Predicts each sensory channel, then energy flux, from the channels and a constant.
    m: [[f64; X]; Y],
    /// Posterior covariance of the weights, up to the noise scale.
    p: [[f64; X]; X],
    /// Residual variance per output.
    pub var: [f64; Y],
    pub n: f64,
}

fn design(o: &Obs) -> [f64; X] {
    std::array::from_fn(|i| if i < D { o[i] } else { 1.0 })
}

impl Forward {
    /// Before any experience: things stay as they are, and nothing costs or feeds.
    pub fn new() -> Self {
        Forward {
            m: std::array::from_fn(|i| std::array::from_fn(|j| (i == j && i < D) as u8 as f64)),
            p: std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as u8 as f64)),
            var: std::array::from_fn(|i| if i < D { 0.08 } else { 1e-4 }),
            n: 0.0,
        }
    }

    pub fn predict(&self, o: &Obs) -> (Obs, f64) {
        let x = design(o);
        let y = |i: usize| -> f64 { (0..X).map(|j| self.m[i][j] * x[j]).sum() };
        (std::array::from_fn(y), y(D))
    }

    pub fn flux(&self, o: &Obs) -> f64 {
        self.m[D][D] + (0..D).map(|j| self.m[D][j] * o[j]).sum::<f64>()
    }

    /// Exact conjugate update (recursive least squares).
    pub fn learn(&mut self, o: &Obs, next: &Obs, flux: f64) {
        let x = design(o);
        let px: [f64; X] = std::array::from_fn(|i| (0..X).map(|j| self.p[i][j] * x[j]).sum());
        let s = KEEP + (0..X).map(|i| x[i] * px[i]).sum::<f64>();
        self.n = (self.n + 1.0).min(1000.0);
        let k = 1.0 / (self.n + 4.0);
        for i in 0..Y {
            let y = if i < D { next[i] } else { flux };
            let e = y - (0..X).map(|j| self.m[i][j] * x[j]).sum::<f64>();
            for j in 0..X {
                self.m[i][j] += e * px[j] / s;
            }
            self.var[i] += k * (e * e / s - self.var[i]);
        }
        for i in 0..X {
            for j in 0..X {
                // Keep the prior's worth of uncertainty in directions never excited.
                self.p[i][j] = (self.p[i][j] - px[i] * px[j] / s) / KEEP;
            }
            self.p[i][i] = self.p[i][i].min(1.0);
        }
    }
}

impl Default for Forward {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;
    use crate::mind::*;

    #[test]
    fn learns_that_turning_rotates_the_smell() {
        let mut rng = Rng::new(2);
        let mut f = Forward::new();
        for _ in 0..60 {
            let a = 6.283 * rng.f();
            let turn = |a: f64| {
                let mut o = [0.0; D];
                (o[SMELL_AHEAD], o[SMELL_SIDE]) = (a.cos(), a.sin());
                o
            };
            f.learn(&turn(a), &turn(a - 0.7), -0.002);
        }
        let mut o = [0.0; D];
        o[SMELL_AHEAD] = 1.0;
        let (p, flux) = f.predict(&o);
        assert!((p[SMELL_AHEAD] - 0.7f64.cos()).abs() < 0.03 && (p[SMELL_SIDE] + 0.7f64.sin()).abs() < 0.03, "{p:?}");
        assert!((flux + 0.002).abs() < 2e-4);
    }
}
