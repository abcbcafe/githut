//! The smallest world in which acting well has to be discovered.

use crate::genome::Genome;
use crate::math::Rng;
use crate::mind::*;

/// A corridor. Feeding works only at the far end; the agent is told nothing. Returns the step of
/// the first meal, and whether it was still alive after 1000 steps. NaN curiosity: random acts.
pub fn corridor(places: usize, curiosity: f64, seed: u64) -> (u64, bool) {
    let mut rng = Rng::new(seed);
    let mut m = Mind::new(Genome::founder());
    let (mut at, mut energy) = (0usize, 0.6f64);
    let (mut u, mut flux) = (REST, 0.0);
    let mut first = 1000u64;
    for t in 0..1000 {
        let mut o = vec![0.0; m.senses()];
        o[LIGHT] = 0.5;
        o[SMELL_AHEAD] = at as f64 / (places - 1) as f64 * 2.0 - 1.0;
        o[SMELL_SIDE] = if at % 2 == 0 { 0.7 } else { -0.7 };
        o[GUT] = (flux / 0.02f64).tanh();
        o.iter_mut().for_each(|x| *x += 0.03 * rng.normal());
        m.perceive(&o, u, flux, 99, t);
        m.divide(t, &mut rng);
        m.reduce(&mut rng);
        u = if curiosity.is_nan() { rng.below(m.acts()) } else { m.act(energy, curiosity, &mut rng) };
        let before = energy;
        energy -= 0.004;
        match u {
            FORWARD => at = (at + 1).min(places - 1),
            LEFT => at = at.saturating_sub(1),
            FEED if at == places - 1 => {
                energy += 0.05;
                first = first.min(t as u64);
            }
            _ => {}
        }
        energy = energy.clamp(0.0, 1.0);
        flux = energy - before;
        if energy <= 0.0 {
            return (first, false);
        }
    }
    (first, true)
}
