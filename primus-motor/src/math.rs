//! The few pieces of numerics the model needs, written out so the crate has no dependencies.

/// xoshiro256++ seeded through splitmix64. Deterministic: one seed, one world.
#[derive(Clone)]
pub struct Rng {
    s: [u64; 4],
}

/// Length of a vector. `f64::hypot` is exact to the last digit, and in WebAssembly that costs a tenth of
/// every tick.
pub fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut next = || {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Rng { s: [next(), next(), next(), next()] }
    }

    pub fn next_u64(&mut self) -> u64 {
        let s = &mut self.s;
        let out = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }

    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.f() * n as f64) as usize
    }

    /// Standard normal (Box–Muller).
    pub fn normal(&mut self) -> f64 {
        let r = (-2.0 * (1.0 - self.f()).ln()).sqrt();
        r * (std::f64::consts::TAU * self.f()).cos()
    }

    /// Draw an index in proportion to non-negative weights.
    pub fn pick(&mut self, w: &[f64]) -> usize {
        let mut t = self.f() * w.iter().sum::<f64>();
        for (i, &x) in w.iter().enumerate() {
            t -= x;
            if t < 0.0 {
                return i;
            }
        }
        w.len() - 1
    }
}

/// ln Γ(x) for x > 0: shift up by recurrence, then Stirling's series.
pub fn ln_gamma(mut x: f64) -> f64 {
    let mut shift = 0.0;
    while x < 7.0 {
        shift -= x.ln();
        x += 1.0;
    }
    let i = 1.0 / x;
    let i2 = i * i;
    shift + (x - 0.5) * x.ln() - x
        + 0.918_938_533_204_672_7
        + i * (1.0 / 12.0 - i2 * (1.0 / 360.0 - i2 * (1.0 / 1260.0 - i2 / 1680.0)))
}

/// ψ(x) = d/dx ln Γ(x) for x > 0.
pub fn digamma(mut x: f64) -> f64 {
    let mut r = 0.0;
    while x < 7.0 {
        r -= 1.0 / x;
        x += 1.0;
    }
    let i = 1.0 / x;
    let i2 = i * i;
    r + x.ln() - 0.5 * i - i2 * (1.0 / 12.0 - i2 * (1.0 / 120.0 - i2 / 252.0))
}

/// Turn log weights into probabilities in place; returns ln Σ exp(w).
pub fn normalise_ln(w: &mut [f64]) -> f64 {
    let m = w.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mut z = 0.0;
    for x in w.iter_mut() {
        *x = (*x - m).exp();
        z += *x;
    }
    for x in w.iter_mut() {
        *x /= z;
    }
    m + z.ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamma_family_matches_known_values() {
        assert!((ln_gamma(5.0) - 24f64.ln()).abs() < 1e-9);
        assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-9);
        assert!((digamma(1.0) + 0.577_215_664_901_532_9).abs() < 1e-9);
        let h = 1e-5;
        let num = (ln_gamma(2.3 + h) - ln_gamma(2.3 - h)) / (2.0 * h);
        assert!((num - digamma(2.3)).abs() < 1e-6);
    }

    #[test]
    fn normal_has_unit_moments() {
        let mut r = Rng::new(1);
        let xs: Vec<f64> = (0..200_000).map(|_| r.normal()).collect();
        let m = xs.iter().sum::<f64>() / xs.len() as f64;
        let v = xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / xs.len() as f64;
        assert!(m.abs() < 0.01 && (v - 1.0).abs() < 0.02);
    }
}
