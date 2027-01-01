//! The smallest world in which acting well has to be discovered.

use crate::genome::{Act, Genome};
use crate::math::Rng;
use crate::mind::*;
use crate::world::opens;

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

/// Two larders with a coat each, and a mind that is carried from one to the other every now and then.
/// It has as many grips as it is given, evenly spread. One opens a coat best, its neighbours on the
/// wheel do fairly well and the others badly. Which is which depends on the coat and changes with time.
/// Returns how far it got its food open, on average, as a share of what its best grip would have done.
pub fn larder(grips: usize, curiosity: f64, seed: u64) -> f64 {
    const TICKS: u32 = 2000;
    let mut rng = Rng::new(seed);
    let mut g = Genome::founder();
    let feed = g.acts[FEED];
    g.acts.retain(|a| a.feed == 0.0);
    g.acts.extend((0..grips).map(|k| Act { id: 100 + k as u32, grip: k as f64 / grips as f64, ..feed }));
    let mut m = Mind::new(g);
    let (mut energy, mut u, mut flux, mut at) = (0.6f64, REST, 0.0f64, 0);
    let mut locks = [rng.f(), rng.f()];
    let (mut opened, mut could) = (0.0, 0.0);
    for t in 0..TICKS {
        let mut o = vec![0.0; m.senses()];
        o[FOOD] = 0.8;
        o[COAT] = if at == 0 { 1.0 } else { -1.0 };
        o[GUT] = (flux / 0.02).tanh();
        o.iter_mut().for_each(|x| *x += 0.03 * rng.normal());
        m.perceive(&o, u, flux, 99, t);
        m.divide(t, &mut rng);
        m.reduce(&mut rng);
        u = if curiosity.is_nan() { rng.below(m.acts()) } else { m.act(energy, curiosity, &mut rng) };
        let (before, act) = (energy, m.genome.acts[u]);
        // A full body burns more than an empty one, so a fair grip feeds it and a good one fills it.
        energy -= (0.0025 + 0.025 * energy) * act.effort();
        if act.feed > 0.5 {
            let open = opens(act.grip, locks[at]);
            energy += 0.04 * open;
            opened += open;
            could += m.genome.acts.iter().filter(|a| a.feed > 0.5).map(|a| opens(a.grip, locks[at])).fold(0.0, f64::max);
        }
        energy = energy.clamp(0.02, 1.0);
        flux = energy - before;
        if rng.f() < 1.0 / 60.0 {
            at = 1 - at;
        }
        if rng.f() < 1.0 / 350.0 {
            locks[rng.below(2)] = rng.f();
        }
    }
    opened / f64::max(could, 1e-9)
}
