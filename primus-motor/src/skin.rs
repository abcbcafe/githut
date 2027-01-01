//! The skin: one smooth membrane around all the cells and limbs of a body. It is for the eye only; the
//! world knows nothing of it.
//!
//! Discs and limbs -> distance to the nearest of them -> true depth under the surface -> softened ->
//! the outline traced. The page gets the depth as a texture, which it lights and bends, and the
//! outline as points, which is where hairs, feet and spines grow.

/// The largest picture of a skin, in points along one side.
pub const SIDE: usize = 128;
/// Numbers per point of the outline: place, way out, and the phase of a wave running round it.
pub const RIM: usize = 5;
/// Room around the body for its glow and its shadow.
const MARGIN: f32 = 0.9;
/// Gaps narrower than twice this are filled.
const WEB: f32 = 0.16;
/// Distance between points of the picture, unless the body is too large for that.
const FINE: f32 = 0.1;

/// A round piece: place and radius.
pub type Disc = [f32; 3];
/// A piece of limb: start, course, radius at both ends.
pub type Cone = [f32; 6];

#[derive(Default)]
pub struct Skin {
    /// Depth under the surface, negative outside, row by row.
    pub depth: Vec<f32>,
    pub wide: usize,
    pub high: usize,
    /// Where the first point is, and the distance between points.
    pub x0: f32,
    pub y0: f32,
    pub step: f32,
    pub rim: Vec<f32>,
}

impl Skin {
    pub fn around(discs: &[Disc], cones: &[Cone]) -> Skin {
        let mut box_ = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let ends = cones.iter().flat_map(|c| [[c[0], c[1], c[4]], [c[0] + c[2], c[1] + c[3], c[5]]]);
        for [x, y, r] in discs.iter().copied().chain(ends) {
            box_ = [box_[0].min(x - r), box_[1].min(y - r), box_[2].max(x + r), box_[3].max(y + r)];
        }
        if box_[0] > box_[2] {
            return Skin::default();
        }
        let (w, h) = (box_[2] - box_[0] + 2.0 * MARGIN, box_[3] - box_[1] + 2.0 * MARGIN);
        let step = FINE.max(w.max(h) / (SIDE - 1) as f32);
        let mut s = Skin {
            wide: ((w / step) as usize + 2).min(SIDE),
            high: ((h / step) as usize + 2).min(SIDE),
            x0: box_[0] - MARGIN,
            y0: box_[1] - MARGIN,
            step,
            ..Skin::default()
        };
        s.fill(discs, cones);
        s.deepen();
        for _ in 0..3 {
            s.soften();
        }
        s.trace();
        s
    }

    /// Depth under the surface of the nearest piece, as far as the pieces themselves reach.
    fn fill(&mut self, discs: &[Disc], cones: &[Cone]) {
        self.depth = vec![f32::MIN; self.wide * self.high];
        for &[x, y, r] in discs {
            let r = r + WEB;
            self.stamp([x - r, y - r, x + r, y + r], |u, v| r - ((u - x).powi(2) + (v - y).powi(2)).sqrt());
        }
        for &[x, y, dx, dy, r, q] in cones {
            let (most, len2) = (r.max(q) + WEB, (dx * dx + dy * dy).max(1e-9));
            let span = [x.min(x + dx) - most, y.min(y + dy) - most, x.max(x + dx) + most, y.max(y + dy) + most];
            self.stamp(span, |u, v| {
                let t = (((u - x) * dx + (v - y) * dy) / len2).clamp(0.0, 1.0);
                r + (q - r) * t + WEB - ((u - x - t * dx).powi(2) + (v - y - t * dy).powi(2)).sqrt()
            });
        }
    }

    fn stamp(&mut self, span: [f32; 4], depth: impl Fn(f32, f32) -> f32) {
        let at = |v: f32, from: f32, n: usize, up: f32| (((v - from) / self.step + up).max(0.0) as usize).min(n - 1);
        let (i0, i1) = (at(span[0], self.x0, self.wide, -1.0), at(span[2], self.x0, self.wide, 2.0));
        let (j0, j1) = (at(span[1], self.y0, self.high, -1.0), at(span[3], self.y0, self.high, 2.0));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let d = depth(self.x0 + i as f32 * self.step, self.y0 + j as f32 * self.step);
                let here = &mut self.depth[j * self.wide + i];
                *here = here.max(d);
            }
        }
    }

    /// Inside a heap of discs the nearest disc says little about how deep a point lies. Measure again
    /// from the surface of the heap, in two sweeps that hand distances on from point to point.
    fn deepen(&mut self) {
        let (w, h) = (self.wide, self.high);
        let (side, slant) = (self.step * 0.96, self.step * 1.36);
        let inside = |d: f32| d > 0.0;
        let mut far = vec![f32::MAX; w * h];
        for j in 0..h {
            for i in 0..w {
                let (k, d) = (j * w + i, self.depth[j * w + i]);
                let edge = (i > 0 && inside(self.depth[k - 1]) != inside(d))
                    || (i + 1 < w && inside(self.depth[k + 1]) != inside(d))
                    || (j > 0 && inside(self.depth[k - w]) != inside(d))
                    || (j + 1 < h && inside(self.depth[k + w]) != inside(d));
                if edge {
                    far[k] = d.abs().min(self.step);
                }
            }
        }
        for j in 0..h {
            for i in 0..w {
                let k = j * w + i;
                let mut best = far[k];
                if i > 0 {
                    best = best.min(far[k - 1] + side);
                }
                if j > 0 {
                    best = best.min(far[k - w] + side);
                    if i > 0 {
                        best = best.min(far[k - w - 1] + slant);
                    }
                    if i + 1 < w {
                        best = best.min(far[k - w + 1] + slant);
                    }
                }
                far[k] = best;
            }
        }
        for j in (0..h).rev() {
            for i in (0..w).rev() {
                let k = j * w + i;
                let mut best = far[k];
                if i + 1 < w {
                    best = best.min(far[k + 1] + side);
                }
                if j + 1 < h {
                    best = best.min(far[k + w] + side);
                    if i + 1 < w {
                        best = best.min(far[k + w + 1] + slant);
                    }
                    if i > 0 {
                        best = best.min(far[k + w - 1] + slant);
                    }
                }
                far[k] = best;
            }
        }
        // The pieces were drawn a little too thick; taking that off again leaves the gaps filled.
        for (d, f) in self.depth.iter_mut().zip(far) {
            *d = if inside(*d) { f } else { -f } - WEB;
        }
    }

    /// Blend every point with its neighbours, along the rows and then across them.
    fn soften(&mut self) {
        let (w, h) = (self.wide, self.high);
        for row in self.depth.chunks_exact_mut(w) {
            let mut before = row[0];
            for i in 0..w {
                let here = row[i];
                let after = row[(i + 1).min(w - 1)];
                row[i] = 0.25 * before + 0.5 * here + 0.25 * after;
                before = here;
            }
        }
        let mut before = self.depth[..w].to_vec();
        for j in 0..h {
            for i in 0..w {
                let here = self.depth[j * w + i];
                let after = self.depth[(j + 1).min(h - 1) * w + i];
                self.depth[j * w + i] = 0.25 * before[i] + 0.5 * here + 0.25 * after;
                before[i] = here;
            }
        }
    }

    /// Depth at any place, between the points of the picture.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let u = ((x - self.x0) / self.step).clamp(0.0, self.wide as f32 - 1.001);
        let v = ((y - self.y0) / self.step).clamp(0.0, self.high as f32 - 1.001);
        let (i, j) = (u as usize, v as usize);
        let (u, v, k) = (u - i as f32, v - j as f32, j * self.wide + i);
        let d = &self.depth;
        (d[k] * (1.0 - u) + d[k + 1] * u) * (1.0 - v) + (d[k + self.wide] * (1.0 - u) + d[k + self.wide + 1] * u) * v
    }

    /// Follow the surface round, keeping the inside on the left, and set points along it at equal
    /// distances. A ring has two outlines.
    fn trace(&mut self) {
        let (w, h) = (self.wide, self.high);
        const NONE: u32 = u32::MAX;
        // Every line between two neighbouring points has a number: to the right of k is 2k, above it 2k + 1.
        let mut next = vec![NONE; 2 * w * h];
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                let k = j * w + i;
                let corner = |k: usize| (self.depth[k] > 0.0) as usize;
                let (low, right, top, left) = (2 * k, 2 * (k + 1) + 1, 2 * (k + w), 2 * k + 1);
                let mut go = |from: usize, to: usize| next[from] = to as u32;
                match corner(k) + 2 * corner(k + 1) + 4 * corner(k + w + 1) + 8 * corner(k + w) {
                    1 => go(low, left),
                    2 => go(right, low),
                    3 => go(right, left),
                    4 => go(top, right),
                    5 => {
                        go(low, left);
                        go(top, right)
                    }
                    6 => go(top, low),
                    7 => go(top, left),
                    8 => go(left, top),
                    9 => go(low, top),
                    10 => {
                        go(right, low);
                        go(left, top)
                    }
                    11 => go(right, top),
                    12 => go(left, right),
                    13 => go(low, right),
                    14 => go(left, low),
                    _ => {}
                }
            }
        }
        let crossing = |line: u32| {
            let k = line as usize / 2;
            let (i, j) = ((k % w) as f32, (k / w) as f32);
            let (a, b) = (self.depth[k], self.depth[if line % 2 == 0 { k + 1 } else { k + w }]);
            let t = a / (a - b);
            let (i, j) = if line % 2 == 0 { (i + t, j) } else { (i, j + t) };
            [self.x0 + i * self.step, self.y0 + j * self.step]
        };
        let mut rim = Vec::new();
        let mut path: Vec<[f32; 2]> = Vec::new();
        for start in 0..next.len() {
            let mut line = start as u32;
            path.clear();
            while next[line as usize] != NONE {
                path.push(crossing(line));
                line = std::mem::replace(&mut next[line as usize], NONE);
            }
            let hop = |k: usize| {
                let (a, b) = (path[k], path[(k + 1) % path.len()]);
                ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
            };
            let length: f32 = (0..path.len()).map(hop).sum();
            if length < 1.0 {
                continue;
            }
            let n = (length / 0.28).round().clamp(8.0, 360.0);
            let waves = (length / 2.6).round().max(1.0);
            let (mut k, mut gone) = (0, 0.0);
            for m in 0..n as usize {
                let want = length * m as f32 / n;
                while gone + hop(k) < want && k + 1 < path.len() {
                    gone += hop(k);
                    k += 1;
                }
                let (a, b, t) = (path[k], path[(k + 1) % path.len()], ((want - gone) / hop(k).max(1e-9)).min(1.0));
                let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                let e = 1.5 * self.step;
                let (u, v) = (self.at(x - e, y) - self.at(x + e, y), self.at(x, y - e) - self.at(x, y + e));
                let z = (u * u + v * v).sqrt().max(1e-9);
                rim.extend([x, y, u / z, v / z, std::f32::consts::TAU * waves * m as f32 / n]);
            }
        }
        self.rim = rim;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(n: usize, r: f32) -> Vec<Disc> {
        (0..n).map(|k| (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [r * c, r * s, 0.5]).collect()
    }

    #[test]
    fn a_disc_has_the_depth_and_the_outline_of_a_disc() {
        let s = Skin::around(&[[2.0, -1.0, 1.5]], &[]);
        // Softening takes the top off.
        assert!((1.2..1.55).contains(&s.at(2.0, -1.0)), "depth {}", s.at(2.0, -1.0));
        assert!(s.at(4.2, -1.0) < 0.0);
        for p in s.rim.chunks(RIM) {
            let (x, y) = (p[0] - 2.0, p[1] + 1.0);
            let r = (x * x + y * y).sqrt();
            assert!((r - 1.5).abs() < 0.08, "radius {r}");
            assert!((p[2] * x + p[3] * y) / r > 0.97, "the way out points out");
        }
    }

    #[test]
    fn neighbouring_cells_share_one_skin() {
        // Bare discs leave a notch between them that is 0.6 times as high as they are.
        let s = Skin::around(&[[0.0, 0.0, 0.5], [0.8, 0.0, 0.5], [1.6, 0.0, 0.5]], &[]);
        let notch = |x: f32| (0..100).map(|k| k as f32 * 0.01).find(|&y| s.at(x, y) < 0.0).unwrap();
        assert!(notch(0.4) > 0.78 * notch(0.8), "{} against {}", notch(0.4), notch(0.8));
        let starts = s.rim.chunks(RIM).filter(|p| p[4] == 0.0).count();
        assert_eq!(starts, 1, "one body, one outline");
    }

    #[test]
    fn a_ring_keeps_its_hole() {
        let s = Skin::around(&ring(14, 2.0), &[]);
        assert!(s.at(0.0, 0.0) < 0.0 && s.at(2.0, 0.0) > 0.3);
        assert_eq!(s.rim.chunks(RIM).filter(|p| p[4] == 0.0).count(), 2);
        // Inside the hole the way out of the body is towards the middle.
        assert!(s.rim.chunks(RIM).any(|p| p[0].hypot(p[1]) < 1.7 && p[0] * p[2] + p[1] * p[3] < 0.0));
    }

    #[test]
    fn limbs_taper_and_large_bodies_still_fit() {
        let s = Skin::around(&[[0.0, 0.0, 1.0]], &[[0.0, 0.0, 20.0, 0.0, 0.8, 0.3]]);
        assert!(s.wide <= SIDE && s.high <= SIDE && s.depth.len() == s.wide * s.high);
        assert!(s.at(4.0, 0.0) > s.at(16.0, 0.0) && s.at(16.0, 0.0) > 0.0);
        assert!(s.at(4.0, 1.4) < 0.0);
        assert_eq!(Skin::around(&[], &[]).depth.len(), 0);
    }
}
