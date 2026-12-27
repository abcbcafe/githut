//! The body is the model. Every cell of the generative model has a place in the body, pulled toward
//! the cells it expects to follow it and pushed away from the ones it overlaps, so that the shape
//! of an organism is the shape of what it has learned. Contexts sit where their states are.

use crate::mind::{Mind, U};

/// Distance at which neighbouring cells touch.
pub const PITCH: f64 = 0.62;

impl Mind {
    pub fn settle_body(&mut self) {
        let n = self.cells.len();
        for c in self.cells.iter_mut() {
            c.px = c.x;
            c.py = c.y;
        }
        // Neighbour search on a small grid over the body.
        let reach = self.cells.iter().map(|c| c.x.abs().max(c.y.abs())).fold(0.0, f64::max) + PITCH;
        let side = ((2.0 * reach / PITCH) as usize + 1).min(256);
        let size = 2.0 * reach / side as f64;
        let slot = |x: f64, y: f64| {
            let f = |v: f64| (((v + reach) / size) as usize).min(side - 1);
            (f(x), f(y))
        };
        let mut head = vec![u32::MAX; side * side];
        let mut link = vec![u32::MAX; n];
        for (i, c) in self.cells.iter().enumerate() {
            let (a, b) = slot(c.x, c.y);
            link[i] = head[b * side + a];
            head[b * side + a] = i as u32;
        }
        let mut force = vec![(0.0f64, 0.0f64); n];
        for i in 0..n {
            let (x, y) = (self.cells[i].px, self.cells[i].py);
            // A steady pull inward, not one that grows with distance: large bodies stay loose.
            let pull = 0.012 / x.hypot(y).max(1.0);
            let (mut fx, mut fy) = (-pull * x, -pull * y);
            let (a, b) = slot(x, y);
            for gy in b.saturating_sub(1)..=(b + 1).min(side - 1) {
                for gx in a.saturating_sub(1)..=(a + 1).min(side - 1) {
                    let mut j = head[gy * side + gx];
                    while j != u32::MAX {
                        let o = &self.cells[j as usize];
                        if j as usize != i {
                            let (dx, dy) = (x - o.px, y - o.py);
                            let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                            if d < PITCH {
                                let k = 0.42 * (PITCH - d) / d;
                                fx += k * dx;
                                fy += k * dy;
                            }
                        }
                        j = link[j as usize];
                    }
                }
            }
            // The strongest expectation is a tendon.
            let mut tie = (0.0, i);
            for u in 0..U {
                for e in &self.cells[i].rows[u].next {
                    if e.to != i && e.n > tie.0 {
                        tie = (e.n, e.to);
                    }
                }
            }
            if tie.1 != i {
                let o = &self.cells[tie.1];
                let (dx, dy) = (o.px - x, o.py - y);
                let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                if d > PITCH {
                    let k = 0.012 * (d - PITCH) / d;
                    fx += k * dx;
                    fy += k * dy;
                    force[tie.1].0 -= k * dx;
                    force[tie.1].1 -= k * dy;
                }
            }
            force[i].0 += fx;
            force[i].1 += fy;
        }
        for (c, (fx, fy)) in self.cells.iter_mut().zip(force) {
            let m = (fx * fx + fy * fy).sqrt().max(1e-9);
            let k = (0.25 / m).min(1.0);
            c.x += fx * k;
            c.y += fy * k;
        }

        // Contexts drift to the middle of the states they stand for, one level after another.
        let mut below: Vec<(f64, f64)> = self.cells.iter().map(|c| (c.x, c.y)).collect();
        for l in self.levels.iter_mut() {
            let mut here = Vec::with_capacity(l.cells.len());
            for c in l.cells.iter_mut() {
                let (mut x, mut y, mut z) = (0.0, 0.0, 1e-9);
                for &(s, w) in &c.emit {
                    if let Some(p) = below.get(s) {
                        x += w * p.0;
                        y += w * p.1;
                        z += w;
                    }
                }
                let fresh = c.x == 0.0 && c.y == 0.0;
                let k = if fresh { 1.0 } else { 0.08 };
                c.px = if fresh { x / z } else { c.x };
                c.py = if fresh { y / z } else { c.y };
                c.x += k * (x / z - c.x);
                c.y += k * (y / z - c.y);
                here.push((c.x, c.y));
            }
            below = here;
        }
    }
}
