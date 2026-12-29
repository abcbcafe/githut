//! The body is the model. Every cell of the generative model has a place in the body, near the cells
//! it expects to follow it and pushed away from the ones it overlaps. What the body looks like as a
//! whole is in the genes: they grow limbs along a skeleton of lines, and the cells sit in the limbs
//! like nuclei in a fungus, more than one abreast where a limb is thick. A drop, a worm, a star, a
//! ring and a coral differ only in where the lines run. Contexts sit where their states are.

use crate::genome::{Genome, Shoot, LOOSE};
use crate::mind::Mind;

/// Distance at which neighbouring cells touch, in a body that is neither loose nor dense.
pub const PITCH: f64 = 0.62;
/// Ground that one cell covers when packed.
const ROOM: f64 = 0.87 * PITCH * PITCH;
/// No limb is thinner than this, in cells. The tissue goes on where there is no cell.
const THIN: f64 = 0.3;
/// Lines a skeleton may consist of. A limit of the computer; it takes hundreds of cells to reach.
const LINES: usize = 240;

/// The skeleton: straight pieces, each `(x, y, dx, dy)` in the body's frame, head towards +x.
#[derive(Clone, Default)]
pub struct Skeleton {
    pub lines: Vec<[f64; 4]>,
    /// Thickness of the limb at both ends of each line.
    pub thick: Vec<[f64; 2]>,
    /// Where the lines are growing to.
    goal: Vec<[f64; 4]>,
    /// Distance between cells that share the limbs evenly, relative to a tight packing.
    spread: f64,
    /// Number of cells it was grown for.
    size: usize,
}

/// A copy of a shoot.
struct Limb {
    girth: f64,
    lines: Vec<[f64; 4]>,
}

impl Limb {
    /// Grow in a direction that bends as it goes. Up to a full turn the bend is even, which closes
    /// a ring; beyond that it tightens towards the base, which winds a spiral.
    fn grow(x: f64, y: f64, way: f64, length: f64, girth: f64, curl: f64) -> Limb {
        let n = ((curl.abs() / 0.5).ceil() as usize).clamp(1, 28);
        let even = (1.5 - 0.5 * curl.abs() / std::f64::consts::TAU).clamp(0.5, 1.0);
        let step = length / n as f64;
        let (mut px, mut py) = (x, y);
        let lines = (0..n)
            .map(|i| {
                let a = way + curl * ((i as f64 + 0.5) / n as f64).powf(even);
                let l = [px, py, step * a.cos(), step * a.sin()];
                px += l[2];
                py += l[3];
                l
            })
            .collect();
        Limb { girth, lines }
    }

    /// Point and direction at a fraction of the length.
    fn at(&self, u: f64) -> (f64, f64, f64) {
        let k = u.clamp(0.0, 1.0) * self.lines.len() as f64;
        let i = (k as usize).min(self.lines.len() - 1);
        let [x, y, dx, dy] = self.lines[i];
        let f = k - i as f64;
        (x + f * dx, y + f * dy, dy.atan2(dx))
    }
}

/// How many cells it takes to fill a skeleton at some scale, counting ground covered twice only
/// once. A thin limb takes fewer. Stops counting soon after `enough`.
fn room(lines: &[[f64; 4]], girths: &[f64], scale: f64, enough: usize, seats: &mut Vec<(i32, i32, i32)>) -> f64 {
    seats.clear();
    for ([x, y, dx, dy], girth) in lines.iter().zip(girths) {
        let far = (scale * dx.hypot(*dy)).max(1e-9);
        let along = (far / PITCH).ceil();
        let across = (scale * girth / PITCH).round().max(1.0);
        let thin = -(100.0 * (scale * girth / PITCH).clamp(THIN, 1.0)) as i32;
        if seats.len() as f64 + along * across > 6.0 * enough as f64 + 50.0 {
            return f64::INFINITY;
        }
        for i in 0..along as usize {
            for j in 0..across as usize {
                let (u, v) = ((i as f64 + 0.5) / along, (j as f64 - 0.5 * (across - 1.0)) * PITCH);
                let (px, py) = (scale * (x + u * dx) - v * scale * dy / far, scale * (y + u * dy) + v * scale * dx / far);
                seats.push(((px / PITCH).round() as i32, (py / PITCH).round() as i32, thin));
            }
        }
    }
    // Of several limbs in one place, the thickest counts.
    seats.sort_unstable();
    seats.dedup_by_key(|s| (s.0, s.1));
    // Cells pack a little closer than the squares they were counted on.
    seats.iter().map(|s| -s.2 as f64 / 100.0).sum::<f64>() / 0.87
}

impl Skeleton {
    /// The body plan for a body of `n` cells. Small bodies are simple: an order of branching only
    /// appears once there are cells enough to fill it.
    pub fn grow(shoots: &[Shoot], n: usize) -> Skeleton {
        // How many orders this body can afford.
        let mut orders = 0;
        let (mut copies, mut total, mut lines) = (1.0, 0.0, 0.0);
        for (k, s) in shoots.iter().enumerate() {
            copies *= if k == 0 { 1.0 } else { 2.0 } * s.fold.round();
            total += copies;
            lines += copies * (s.curl.abs() / 0.5).ceil().clamp(1.0, 28.0);
            if k > 0 && (total > n as f64 || lines > LINES as f64) {
                break;
            }
            orders += 1;
        }
        let mut all: Vec<Limb> = Vec::new();
        let mut from = 0;
        for (k, s) in shoots.iter().take(orders).enumerate() {
            let (length, fold) = (s.length, s.fold.round());
            // Many arms around one middle have to be thin to be told apart.
            let girth = s.length * s.girth * if k == 0 { (4.0 / fold).min(1.0) } else { 1.0 };
            let to = all.len();
            if k == 0 {
                if fold == 2.0 {
                    // Left and right are mirror images. Bent back they make a bell or a boomerang.
                    for side in [1.0, -1.0] {
                        let way = side * (std::f64::consts::FRAC_PI_2 + s.angle);
                        all.push(Limb::grow(0.0, 0.0, way, length, girth, side * s.curl));
                    }
                } else {
                    for i in 0..fold as usize {
                        // A single axis runs from the head backwards.
                        let way = s.angle + std::f64::consts::PI + std::f64::consts::TAU * i as f64 / fold;
                        all.push(Limb::grow(0.0, 0.0, way, length, girth, s.curl));
                    }
                }
                continue;
            }
            for i in from..to {
                for j in 0..fold as usize {
                    let u = s.from + (1.0 - s.from) * (j as f64 + 0.5) / fold;
                    let (x, y, way) = all[i].at(u);
                    for side in [1.0, -1.0] {
                        all.push(Limb::grow(x, y, way + side * s.angle, length, girth, side * s.curl));
                    }
                }
            }
            from = to;
        }
        let girths: Vec<f64> = all.iter().flat_map(|l| l.lines.iter().map(|_| l.girth)).collect();
        // Limbs taper from base to tip.
        let ends: Vec<(f64, f64, f64)> = all.iter().flat_map(|l| (0..l.lines.len()).map(|i| (l.girth, i as f64 / l.lines.len() as f64, (i + 1) as f64 / l.lines.len() as f64))).collect();
        let mut lines: Vec<[f64; 4]> = all.into_iter().flat_map(|l| l.lines).collect();
        // The scale at which the limbs have room for just these cells.
        let (mut low, mut high) = (0.02f64, 60.0f64);
        let mut seats = Vec::new();
        for _ in 0..11 {
            let mid = (low * high).sqrt();
            if room(&lines, &girths, mid, n, &mut seats) < n as f64 {
                low = mid;
            } else {
                high = mid;
            }
        }
        // Cells that would sit tightly side by side, against the cells there are.
        room(&lines, &girths, low, 4 * n, &mut seats);
        let spread = (seats.len() as f64 / 0.87 / n as f64).clamp(1.0, 2.0);
        lines.iter_mut().flatten().for_each(|x| *x *= low);
        let thick = ends.iter().map(|(girth, a, b)| [a, b].map(|u| (low * girth).max(THIN * PITCH) * (1.0 - 0.45 * u))).collect();
        // Balance it on the middle of the body.
        let (mut x, mut y, mut z) = (0.0, 0.0, 1e-9);
        for l in &lines {
            let w = l[2].hypot(l[3]);
            x += w * (l[0] + 0.5 * l[2]);
            y += w * (l[1] + 0.5 * l[3]);
            z += w;
        }
        for l in lines.iter_mut() {
            l[0] -= x / z;
            l[1] -= y / z;
        }
        Skeleton { goal: lines.clone(), lines, thick, spread, size: n }
    }

    /// Take over a new plan. Limbs that are already there grow into their new places and new ones
    /// sprout from where they are attached.
    fn turn_into(&mut self, mut new: Skeleton) {
        for (i, l) in new.lines.iter_mut().enumerate() {
            *l = self.lines.get(i).copied().unwrap_or([l[0], l[1], 0.0, 0.0]);
        }
        *self = new;
    }

    fn stretch(&mut self) {
        for (l, g) in self.lines.iter_mut().flatten().zip(self.goal.iter().flatten()) {
            *l += 0.12 * (g - *l);
        }
    }

    /// The nearest point on one line.
    #[inline]
    fn onto(&self, line: usize, x: f64, y: f64) -> (f64, f64) {
        let [lx, ly, dx, dy] = self.lines[line];
        let u = (((x - lx) * dx + (y - ly) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        (lx + u * dx - x, ly + u * dy - y)
    }

    /// The best line for a cell at some place: a near one, but rather one with vacancies, so that
    /// cells creep from crowded limbs into empty ones. `crowd` is cells per place on each line.
    fn nearest(&self, x: f64, y: f64, crowd: &[f64]) -> usize {
        let far = |i: usize| {
            let (dx, dy) = self.onto(i, x, y);
            (dx.hypot(dy) + 0.4) * crowd[i].clamp(0.3, 3.0)
        };
        (0..self.lines.len()).map(|i| (far(i), i)).fold((f64::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a }).1
    }

    /// A place for the `i`th of `n` cells, spread evenly along all the lines.
    pub fn seat(&self, i: usize, n: usize) -> (f64, f64) {
        let total: f64 = self.lines.iter().map(|l| l[2].hypot(l[3])).sum();
        let mut u = total * (i as f64 + 0.5) / n as f64;
        for l in &self.lines {
            let w = l[2].hypot(l[3]);
            if u <= w {
                let f = u / w.max(1e-9);
                return (l[0] + f * l[2], l[1] + f * l[3]);
            }
            u -= w;
        }
        (0.0, 0.0)
    }
}

/// What the shape of a body amounts to, relative to a round one with as many cells.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// Farthest that any part of it gets from its middle.
    pub reach: f64,
    /// How far ahead of the middle the mouth is.
    pub nose: f64,
    /// Width across the direction of travel: what the water has to get around.
    pub slip: f64,
    /// How far its tissue is from the middle, typically, in units of the world: what has to be
    /// swung through the water to turn.
    pub swing: f64,
}

impl Default for Form {
    fn default() -> Self {
        Form { reach: 0.5, nose: 0.3, slip: 1.0, swing: 0.3 }
    }
}

impl Mind {
    pub fn settle_body(&mut self) {
        let n = self.cells.len();
        // A body does not change its plan for every cell that comes or goes.
        if self.skeleton.size == 0 || self.skeleton.size.abs_diff(n) > self.skeleton.size / 16 {
            self.skeleton.turn_into(Skeleton::grow(&self.genome.shoots, n));
            self.cells.iter_mut().for_each(|c| c.line = c.line.min(self.skeleton.lines.len() - 1));
        }
        self.beat = self.beat.wrapping_add(1);
        self.skeleton.stretch();
        // How crowded each line is, against an even share of the tissue.
        let mut crowd = vec![0.0; self.skeleton.lines.len()];
        self.cells.iter().for_each(|c| crowd[c.line] += 1.0);
        let tissue = |(l, w): (&[f64; 4], &[f64; 2])| l[2].hypot(l[3]) * (w[0] + w[1]);
        let all: f64 = self.skeleton.goal.iter().zip(&self.skeleton.thick).map(tissue).sum();
        for (c, x) in crowd.iter_mut().zip(self.skeleton.goal.iter().zip(&self.skeleton.thick)) {
            *c /= (n as f64 * tissue(x) / all).max(1e-6);
        }
        // Cells make room for each other until they are spread over all the limbs.
        let loose = self.genome.t[LOOSE];
        let touch = PITCH * loose;
        let pitch = touch * self.skeleton.spread;
        for c in self.cells.iter_mut() {
            c.px = c.x;
            c.py = c.y;
        }
        // Neighbour search on a small grid over the body.
        let reach = self.cells.iter().map(|c| c.x.abs().max(c.y.abs())).fold(0.0, f64::max) + pitch;
        let side = ((2.0 * reach / pitch) as usize + 1).min(256);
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
            // A steady pull to the skeleton, not one that grows with distance: cells pile up around
            // it like water, level out along it, and stay soft. Which line is nearest rarely
            // changes, so it is looked up only now and then.
            if i % 8 == self.beat % 8 {
                self.cells[i].line = self.skeleton.nearest(x / loose, y / loose, &crowd);
            }
            let (sx, sy) = self.skeleton.onto(self.cells[i].line, x / loose, y / loose);
            let off = loose * sx.hypot(sy);
            let w = self.skeleton.thick[self.cells[i].line];
            // Outside the limb it is a leash.
            let out = (off - 0.25 * loose * (w[0] + w[1]) - 0.15).max(0.0);
            let pull = loose * (0.03 / off.max(0.5) + 0.3 * out / off.max(0.05));
            let (mut fx, mut fy) = (pull * sx, pull * sy);
            let (a, b) = slot(x, y);
            for gy in b.saturating_sub(1)..=(b + 1).min(side - 1) {
                for gx in a.saturating_sub(1)..=(a + 1).min(side - 1) {
                    let mut j = head[gy * side + gx];
                    while j != u32::MAX {
                        let o = &self.cells[j as usize];
                        if j as usize != i {
                            let (dx, dy) = (x - o.px, y - o.py);
                            let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                            if d < pitch {
                                // Hard where they overlap, faint beyond.
                                let k = (0.42 * (touch - d).max(0.0) + 0.04 * (pitch - d.max(touch))) / d;
                                fx += k * dx;
                                fy += k * dy;
                            }
                        }
                        j = link[j as usize];
                    }
                }
            }
            // The strongest expectation is a tendon, too weak to bend the body: neighbours in the
            // mind trade places until they are neighbours in the flesh.
            let mut tie = (0.0, i);
            for row in &self.cells[i].rows {
                for e in &row.next {
                    if e.to != i && e.n > tie.0 {
                        tie = (e.n, e.to);
                    }
                }
            }
            if tie.1 != i {
                let o = &self.cells[tie.1];
                let (dx, dy) = (o.px - x, o.py - y);
                let d = (dx * dx + dy * dy).sqrt().max(1e-3);
                if d > pitch {
                    let k = 0.012 * (d - pitch).min(0.8) / d;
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

        self.form = self.measure();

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

    /// A body of `n` cells that never thought anything, at rest: for looking at what genes grow.
    pub fn cast(genome: Genome, n: usize) -> Mind {
        let mut m = Mind::new(genome);
        m.skeleton = Skeleton::grow(&m.genome.shoots, n);
        for i in 0..n {
            let mut c = m.blank(i as u32, 0);
            (c.x, c.y) = m.skeleton.seat(i, n);
            c.x += 0.3 * (i as f64 * 2.4).cos();
            c.y += 0.3 * (i as f64 * 2.4).sin();
            m.cells.push(c);
        }
        for _ in 0..400 {
            m.settle_body();
        }
        m
    }

    /// Points along all limbs, at most `step` apart and including both ends.
    pub fn limbs(&self, step: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
        let loose = self.genome.t[LOOSE];
        self.skeleton.lines.iter().flat_map(move |&[x, y, dx, dy]| {
            let n = (loose * dx.hypot(dy) / step).ceil().max(1.0);
            (0..=n as usize).map(move |i| (loose * (x + dx * i as f64 / n), loose * (y + dy * i as f64 / n)))
        })
    }

    fn measure(&self) -> Form {
        let n = self.cells.len() as f64;
        // A round body has a mean square of a quarter of its area over pi. A real one
        // is pressed together a little; everything is measured against that, plus a cell's width.
        let round = 0.19 * n * ROOM / std::f64::consts::PI + 0.08;
        let (mut xx, mut yy, mut far, mut nose) = (0.08, 0.08, 0.0f64, 0.0f64);
        for c in &self.cells {
            xx += c.x * c.x / n;
            yy += c.y * c.y / n;
            far = far.max(c.x * c.x + c.y * c.y);
            if c.y.abs() < 0.7 {
                nose = nose.max(c.x);
            }
        }
        // Bare limbs have to be dragged through the water too.
        let (mut long, mut bare, mut k) = (0.0, 0.0, 1e-9);
        for (x, y) in self.limbs(1.0) {
            long += x * x;
            bare += y * y;
            k += 1.0;
            far = far.max(x * x + y * y);
            if y.abs() < 0.4 {
                nose = nose.max(x);
            }
        }
        // No upper limit: in an earlier version there was one, and evolution grew right past it.
        Form {
            reach: far.sqrt() + 0.4,
            nose: nose + 0.3,
            slip: (yy.max(bare / k) / round).sqrt().max(0.4),
            swing: (xx + yy).max((long + bare) / k).sqrt(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    #[test]
    fn skeletons_have_room_for_their_cells_whatever_the_genes() {
        let mut rng = Rng::new(5);
        for _ in 0..60 {
            let g = (0..150).fold(Genome::founder(), |g, _| g.bud(None, 2.0, &mut rng).genome);
            for n in [1, 3, 17, 120, 900] {
                let s = Skeleton::grow(&g.shoots, n);
                assert!(!s.lines.is_empty() && s.lines.len() <= LINES + 28, "{} lines", s.lines.len());
                assert!(s.lines.iter().flatten().all(|x| x.is_finite()));
                let (x, y) = s.seat(n / 2, n);
                assert!(x.hypot(y) < 1.0 + n as f64 * PITCH, "{n} cells reach {}", x.hypot(y));
            }
        }
    }
}
