//! The environment: a torus of water, rock and food that would go on without anybody in it.
//!
//! Three foods grow in different places for different reasons. Algae need light and spread from
//! where they already are; mats grow around warm vents, which close as others open beside them;
//! detritus is whatever died or was wasted, carried off by the current. Daylight sweeps around the
//! world, the seasons tilt it north and south, and reefs divide it.

use crate::genome::{ALGAE, CHEM, DETRITUS, MAT};
use crate::math::{length, Rng};

pub const W: usize = 288;
pub const H: usize = 192;
pub const DAY: f64 = 900.0;
pub const YEAR: f64 = 12.0 * DAY;
/// Scents and currents live on a grid half as fine.
pub const CW: usize = W / 2;
pub const CH: usize = H / 2;
/// Points on the chemistry wheel at which scent is tracked.
pub const BINS: usize = 8;
/// Distances to rock are only known up to here.
const FAR: f32 = 10.0;
/// How fast bare vent ground grows over, per tick. At twice this the few vents yielded as much as all
/// the open water, and after 50,000 ticks they fed half to nine tenths of every world. Mats give more
/// energy than other food (`RICH` in `world.rs`) and grow the slower for it.
const MAT_GROWTH: f32 = 0.003;
const VENTS: usize = 8;
/// Whatever can be eaten in a region wears the coat of that region. Each of the coats gives way to
/// one grip, and once in this many ticks, on average, to another one from then on: rarely enough for
/// one life to find out, too often for a line of descent to be born knowing.
pub const COATS: usize = 6;
const SAME: f64 = 1500.0;
const TURN: f64 = std::f64::consts::TAU;

pub fn wrap(v: f64, n: usize) -> f64 {
    let v = v.rem_euclid(n as f64);
    if v < n as f64 { v } else { 0.0 }
}

/// Shortest signed difference on a ring.
pub fn ring(d: f64, n: usize) -> f64 {
    let n = n as f64;
    d - n * (d / n).round()
}

pub fn idx(x: i64, y: i64) -> usize {
    y.rem_euclid(H as i64) as usize * W + x.rem_euclid(W as i64) as usize
}

/// Bilinear weights of the four grid points around a position, on a grid of `w` by `h`.
#[inline]
fn around(x: f64, y: f64, w: usize, h: usize) -> [(usize, f32); 4] {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (a, b) = ((x - x0) as f32, (y - y0) as f32);
    let (i0, j0) = ((x0 as i64).rem_euclid(w as i64) as usize, (y0 as i64).rem_euclid(h as i64) as usize);
    let (i1, j1) = (if i0 + 1 == w { 0 } else { i0 + 1 }, if j0 + 1 == h { 0 } else { j0 + 1 });
    [(j0 * w + i0, (1.0 - a) * (1.0 - b)), (j0 * w + i1, a * (1.0 - b)), (j1 * w + i0, (1.0 - a) * b), (j1 * w + i1, a * b)]
}

pub fn sample(f: &[f32], x: f64, y: f64) -> f64 {
    around(x, y, W, H).iter().map(|&(i, w)| f[i] * w).sum::<f32>() as f64
}

/// Grid cells whose centres lie within `r` of a point.
pub fn disc(x: f64, y: f64, r: f64, mut f: impl FnMut(usize)) {
    let r = r.max(0.75);
    let (x0, x1) = ((x - r).floor() as i64, (x + r).ceil() as i64);
    let (y0, y1) = ((y - r).floor() as i64, (y + r).ceil() as i64);
    for j in y0..y1 {
        for i in x0..x1 {
            let (dx, dy) = (i as f64 + 0.5 - x, j as f64 + 0.5 - y);
            if dx * dx + dy * dy <= r * r {
                f(idx(i, j));
            }
        }
    }
}

/// A smooth random field that is periodic by construction: a few plane waves with whole numbers of
/// crests around the torus. Unit variance.
struct Waves(Vec<Wave>);

struct Wave {
    size: f64,
    kx: f64,
    ky: f64,
    phase: f64,
    drift: f64,
}

impl Waves {
    fn new(rng: &mut Rng, n: usize, low: f64, high: f64) -> Self {
        let mut w = Vec::new();
        while w.len() < n {
            let k = low + (high - low) * rng.f();
            let a = TURN * rng.f();
            let (kx, ky) = ((k * a.cos()).round(), (k * a.sin() * H as f64 / W as f64).round());
            if kx != 0.0 || ky != 0.0 {
                w.push(Wave { size: 1.0 / k, kx, ky, phase: TURN * rng.f(), drift: rng.normal() });
            }
        }
        let z = (w.iter().map(|w| w.size * w.size).sum::<f64>() / 2.0).sqrt();
        w.iter_mut().for_each(|w| w.size /= z);
        Waves(w)
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        self.0.iter().map(|w| w.size * (TURN * (w.kx * x + w.ky * y) + w.phase).cos()).sum()
    }
}

#[derive(Clone, Copy)]
pub struct Vent {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    /// Rises to 1 when the vent opens and falls to 0 when it closes.
    pub heat: f64,
    pub until: u64,
    /// Whether the vent that takes over from this one is open already.
    pub followed: bool,
}

pub struct Place {
    pub rng: Rng,
    /// 0 at the surface, 1 at the bottom. Light fades with it.
    pub depth: Vec<f32>,
    clear: Vec<f32>,
    pub rock: Vec<bool>,
    /// Distance to the nearest rock, up to `FAR`; negative inside.
    pub wall: Vec<f32>,
    pub warmth: Vec<f32>,
    /// Which coat food wears where, and the grip that opens each.
    pub coat: Vec<u8>,
    pub locks: [f64; COATS],
    /// Algae, detritus, mats.
    pub food: [Vec<f32>; 3],
    /// How much of the first and the last each spot can hold.
    room: Vec<f32>,
    bed: Vec<f32>,
    pub vents: Vec<Vent>,
    stream: Waves,
    pub flow: Vec<[f32; 2]>,
    /// How much of each neighbour's scent arrives per update: from left, right, below and above.
    mixing: Vec<[f32; 4]>,
    pub scent: Vec<[f32; BINS]>,
    source: Vec<[f32; BINS]>,
    scratch: Vec<[f32; BINS]>,
    pub sun: Vec<f32>,
    /// Leaves spread over each spot since the last tick. They share its light and shade the algae.
    pub canopy: Vec<f32>,
    pub tick: u64,
    /// Energy that came in as light and as heat.
    pub income: f64,
}

/// Which two bins a point on the wheel falls between, and how far along.
fn bin(at: f64) -> (usize, usize, f32) {
    let b = at.rem_euclid(1.0) * BINS as f64;
    let i = b as usize % BINS;
    (i, (i + 1) % BINS, b.fract() as f32)
}

impl Place {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EA);
        let (ground, ridge, gaps) = (Waves::new(&mut rng, 14, 1.0, 5.0), Waves::new(&mut rng, 12, 3.0, 8.0), Waves::new(&mut rng, 8, 2.0, 6.0));
        // Small enough that bodies often cross from one kind of ground to another, so that it pays to
        // remember what worked where.
        let regions = Waves::new(&mut rng, 8, 3.0, 7.0);
        let mut coat = vec![0; W * H];
        let mut depth = vec![0.0; W * H];
        let mut rock = vec![false; W * H];
        for y in 0..H {
            for x in 0..W {
                let (u, v) = ((x as f64 + 0.5) / W as f64, (y as f64 + 0.5) / H as f64);
                depth[y * W + x] = (0.5 + 0.30 * ground.at(u, v)).clamp(0.0, 1.0) as f32;
                coat[y * W + x] = ((0.5 * regions.at(u, v)).rem_euclid(1.0) * COATS as f64) as u8 % COATS as u8;
                rock[y * W + x] = ridge.at(u, v).abs() < 0.12 && gaps.at(u, v) > 0.0;
            }
        }
        let stream = Waves::new(&mut rng, 12, 1.0, 5.0);
        let mut p = Place {
            clear: depth.iter().map(|d| (-2.2 * d).exp()).collect(),
            room: vec![0.0; W * H],
            depth,
            rock,
            wall: vec![FAR; W * H],
            warmth: vec![0.4; W * H],
            coat,
            locks: std::array::from_fn(|_| rng.f()),
            food: std::array::from_fn(|_| vec![0.0; W * H]),
            bed: vec![0.0; W * H],
            vents: Vec::new(),
            stream,
            flow: vec![[0.0; 2]; CW * CH],
            mixing: vec![[0.0; 4]; CW * CH],
            scent: vec![[0.0; BINS]; CW * CH],
            source: vec![[0.0; BINS]; CW * CH],
            scratch: vec![[0.0; BINS]; CW * CH],
            sun: vec![1.0; W * H],
            canopy: vec![0.0; W * H],
            tick: 0,
            income: 0.0,
            rng,
        };
        p.survey();
        p.stream_on();
        for _ in 0..VENTS {
            let mut v = p.open_vent(None);
            v.heat = 1.0;
            p.vents.push(v);
        }
        p.stir();
        for i in 0..W * H {
            if !p.rock[i] {
                p.food[0][i] = 0.8 * p.room[i];
                p.food[1][i] = 0.05;
                p.food[2][i] = 0.8 * p.bed[i];
            }
        }
        for _ in 0..250 {
            p.spread_scent();
        }
        p
    }

    /// Measure how far every spot is from rock (two sweeps each way, twice around the torus), and
    /// where algae can grow.
    pub fn survey(&mut self) {
        for ((room, &d), &rock) in self.room.iter_mut().zip(&self.depth).zip(&self.rock) {
            *room = if rock { 0.0 } else { ((0.55 - d) / 0.25).clamp(0.0, 1.0) };
        }
        let wall = &mut self.wall;
        for (w, &r) in wall.iter_mut().zip(&self.rock) {
            *w = if r { -0.5 } else { FAR };
        }
        const SIDE: f32 = 1.0;
        const DIAG: f32 = std::f32::consts::SQRT_2;
        for _ in 0..2 {
            for k in 0..W * H {
                let (x, y) = ((k % W) as i64, (k / W) as i64);
                let d = [(-1, 0, SIDE), (0, -1, SIDE), (-1, -1, DIAG), (1, -1, DIAG)].iter().map(|&(i, j, c)| wall[idx(x + i, y + j)] + c).fold(wall[k], f32::min);
                wall[k] = d;
            }
            for k in (0..W * H).rev() {
                let (x, y) = ((k % W) as i64, (k / W) as i64);
                let d = [(1, 0, SIDE), (0, 1, SIDE), (1, 1, DIAG), (-1, 1, DIAG)].iter().map(|&(i, j, c)| wall[idx(x + i, y + j)] + c).fold(wall[k], f32::min);
                wall[k] = d;
            }
        }
        self.smooth();
        self.smooth();
    }

    /// Round off the corners that a square grid gives the reefs.
    fn smooth(&mut self) {
        let from = self.wall.clone();
        for k in 0..W * H {
            if from[k] < 4.0 {
                let (x, y) = ((k % W) as i64, (k / W) as i64);
                let f = |i, j| from[idx(x + i, y + j)];
                let (side, corner) = (f(1, 0) + f(-1, 0) + f(0, 1) + f(0, -1), f(1, 1) + f(-1, 1) + f(1, -1) + f(-1, -1));
                self.wall[k] = (4.0 * f(0, 0) + 2.0 * side + corner) / 16.0;
            }
        }
    }

    /// Put rock down, or take it away. Whatever grew there is gone.
    pub fn build(&mut self, x: f64, y: f64, r: f64, rock: bool) {
        let mut spots = Vec::new();
        disc(x, y, r, |i| spots.push(i));
        for i in spots {
            self.rock[i] = rock;
            if rock {
                self.food.iter_mut().for_each(|f| f[i] = 0.0);
            }
        }
        self.survey();
        self.stream_on();
    }

    /// A new vent opens in deep water, away from the others: beside `old` if there is such a place,
    /// so that whoever lived there can follow the warmth, or else anywhere.
    fn open_vent(&mut self, old: Option<(f64, f64)>) -> Vent {
        let mut v = Vent { x: 0.0, y: 0.0, r: 9.0 + 5.0 * self.rng.f(), heat: 0.0, until: 0, followed: false };
        for k in 0..120 {
            (v.x, v.y) = match old {
                Some((x, y)) if k < 60 => {
                    let (way, d) = (TURN * self.rng.f(), 18.0 + 16.0 * self.rng.f());
                    (wrap(x + d * way.cos(), W), wrap(y + d * way.sin(), H))
                }
                _ => (self.rng.f() * W as f64, self.rng.f() * H as f64),
            };
            let room = if old.is_some() && k < 60 { 30.0 } else { 45.0 };
            let apart = self.vents.iter().all(|o| Some((o.x, o.y)) == old || length(ring(o.x - v.x, W), ring(o.y - v.y, H)) > room);
            if apart && sample(&self.depth, v.x, v.y) > 0.55 && sample(&self.wall, v.x, v.y) > 2.0 {
                break;
            }
        }
        v.until = self.tick + ((12.0 + 18.0 * self.rng.f()) * DAY) as u64;
        v
    }

    /// Open a vent here, in place of the oldest one: hot at once, with a first tuft of mat.
    pub fn vent_at(&mut self, x: f64, y: f64) {
        let oldest = (0..self.vents.len()).filter(|&i| !self.vents[i].followed).min_by_key(|&i| self.vents[i].until).unwrap();
        self.vents[oldest] = Vent { x, y, r: 10.0, heat: 1.0, until: self.tick + (10.0 * DAY) as u64, followed: false };
        self.drop_food(2, x, y, 6.0, 0.4);
        self.stir();
    }

    /// Everything that changes slowly: vents, warmth, currents.
    fn stir(&mut self) {
        for i in 0..self.vents.len() {
            let v = &mut self.vents[i];
            let (open, closing) = (self.tick < v.until, self.tick >= v.until && !v.followed);
            v.heat += 0.03 * (open as u8 as f64 - v.heat);
            if closing {
                v.followed = true;
                let at = (v.x, v.y);
                let next = self.open_vent(Some(at));
                self.vents.push(next);
            }
        }
        self.vents.retain(|v| self.tick < v.until || v.heat > 0.02);
        let season = self.season();
        for y in 0..H {
            let base = 0.38 + 0.12 * (TURN * y as f64 / H as f64).cos() * season;
            for i in y * W..(y + 1) * W {
                self.warmth[i] = base as f32 - 0.10 * (self.depth[i] - 0.5);
            }
        }
        self.bed.fill(0.0);
        for v in &self.vents {
            let reach = (4.2 * v.r) as i64;
            for j in -reach..=reach {
                for i in -reach..=reach {
                    let (x, y) = (v.x as i64 + i, v.y as i64 + j);
                    let (dx, dy) = (x as f64 + 0.5 - v.x, y as f64 + 0.5 - v.y);
                    let d2 = (dx * dx + dy * dy) / (2.0 * v.r * v.r);
                    let k = idx(x, y);
                    if !self.rock[k] {
                        self.bed[k] = (self.bed[k] + (v.heat * (-d2).exp()) as f32).min(1.0);
                    }
                    self.warmth[k] = (self.warmth[k] + (0.42 * v.heat * (-0.6 * d2).exp()) as f32).min(1.0);
                }
            }
        }
        if self.tick % 100 == 0 {
            self.stream_on();
        }
    }

    /// The currents wander slowly.
    fn stream_on(&mut self) {
        for w in self.stream.0.iter_mut() {
            w.phase += 0.05 * w.drift;
        }
        for y in 0..CH {
            for x in 0..CW {
                let (u, v) = ((x as f64 + 0.5) / CW as f64, (y as f64 + 0.5) / CH as f64);
                let (mut dx, mut dy) = (0.0, 0.0);
                for w in &self.stream.0 {
                    let s = -w.size * (TURN * (w.kx * u + w.ky * v) + w.phase).sin();
                    dx += s * w.kx / W as f64;
                    dy += s * w.ky / H as f64;
                }
                // The curl of a stream function has no sources or sinks. Rock and depth slow the
                // water, so what it carries settles in the deep.
                let (px, py) = (2.0 * x as f64 + 1.0, 2.0 * y as f64 + 1.0);
                let k = 11.0 * (sample(&self.wall, px, py) / 4.0).clamp(0.0, 1.0) * (1.0 - 0.75 * sample(&self.depth, px, py));
                let f = [(k * dy).clamp(-0.6, 0.6) as f32, (-k * dx).clamp(-0.6, 0.6) as f32];
                self.flow[y * CW + x] = f;
            }
        }
        for y in 0..CH {
            for x in 0..CW {
                let i = y * CW + x;
                let open = |x: usize, y: usize| !self.rock[(2 * y) * W + 2 * x] as u8 as f32;
                let (l, r) = ((x + CW - 1) % CW, (x + 1) % CW);
                let (d, u) = ((y + CH - 1) % CH, (y + 1) % CH);
                let [a, b] = self.flow[i].map(|v| 0.4 * v);
                let here = open(x, y);
                let w = |blow: f32, open: f32| here * open * (0.2 + blow).clamp(0.02, 0.24);
                self.mixing[i] = [w(a, open(l, y)), w(-a, open(r, y)), w(b, open(x, d)), w(-b, open(x, u))];
            }
        }
    }

    pub fn season(&self) -> f64 {
        (TURN * self.tick as f64 / YEAR).sin()
    }

    /// Daylight at a longitude, 0..1. Noon travels around the world once a day.
    pub fn daylight(&self, x: f64) -> f64 {
        0.5 - 0.5 * (TURN * (self.tick as f64 / DAY + x / W as f64)).cos()
    }

    /// Light that reaches a body at a point.
    /// The coat of what grows here.
    pub fn coat(&self, x: f64, y: f64) -> usize {
        self.coat[idx(x.floor() as i64, y.floor() as i64)] as usize
    }

    pub fn light(&self, x: f64, y: f64) -> f64 {
        sample(&self.sun, wrap(x, W), wrap(y, H))
    }

    pub fn current(&self, x: f64, y: f64) -> (f64, f64) {
        let (mut u, mut v) = (0.0, 0.0);
        for (i, w) in around(0.5 * x, 0.5 * y, CW, CH) {
            u += self.flow[i][0] * w;
            v += self.flow[i][1] * w;
        }
        (u as f64, v as f64)
    }

    /// Scent of everything the given receptor weights respond to.
    pub fn smell(&self, x: f64, y: f64, receptor: &[f32; BINS]) -> f64 {
        let mut s = 0.0;
        for (i, w) in around(0.5 * x, 0.5 * y, CW, CH) {
            let c = &self.scent[i];
            s += w * c.iter().zip(receptor).map(|(c, r)| c * r).sum::<f32>();
        }
        s as f64
    }

    /// A body gives off the scent of its flesh.
    pub fn emit(&mut self, ground: &[u32], flesh: f64) {
        let (i, j, f) = bin(flesh);
        for &k in ground {
            let (x, y) = (k as usize % W, k as usize / W);
            let to = &mut self.source[y / 2 * CW + x / 2];
            // Four patches make a cell of the scent grid. Two ticks add up before it is spread.
            to[i] += 0.1 * (1.0 - f);
            to[j] += 0.1 * f;
        }
    }

    pub fn step(&mut self, sunlight: f64) {
        self.tick += 1;
        for k in 0..COATS {
            if self.rng.f() < 1.0 / SAME {
                self.locks[k] = self.rng.f();
            }
        }
        if self.tick % 20 == 0 {
            self.stir();
        }
        self.shine();
        self.grow(sunlight);
        if self.tick % 4 == 0 {
            self.drift();
        }
        if self.tick % 2 == 0 {
            self.spread_scent();
        }
    }

    fn shine(&mut self) {
        let across: Vec<f32> = (0..W).map(|x| self.daylight(x as f64 + 0.5) as f32).collect();
        let season = self.season();
        for (y, (sun, clear)) in self.sun.chunks_exact_mut(W).zip(self.clear.chunks_exact(W)).enumerate() {
            let tilt = (1.0 + 0.45 * season * (TURN * y as f64 / H as f64).cos()) as f32;
            for ((s, c), d) in sun.iter_mut().zip(clear).zip(&across) {
                *s = (tilt * c * d).min(1.0);
            }
        }
    }

    fn grow(&mut self, sunlight: f64) {
        let k = sunlight as f32;
        let [algae, detritus, mats] = &mut self.food;
        let foods = algae.iter_mut().zip(detritus).zip(mats);
        let ground = self.room.iter().zip(&self.bed).zip(&self.sun).zip(&self.canopy);
        // Totals in lanes, so that the loop can run several spots at a time.
        let mut income = [0.0f32; 8];
        for (i, (((algae, detritus), mats), (((&room, &bed), &sun), &canopy))) in foods.zip(ground).enumerate() {
            // Algae grow from algae, and a few always blow in. In the dark they waste away.
            let a = *algae;
            let sun = sun * (1.0 - 0.8 * canopy.min(1.0));
            let d = k * sun * (0.024 * a + 0.00135 * room) * (1.0 - a / room.max(0.02)).max(-1.0);
            let lost = 0.00025 * a;
            *algae = (a + d - lost).max(0.0);
            // Mats live on what the vents bring up, day and night.
            let m = *mats;
            let e = MAT_GROWTH * bed * (1.0 - m / bed.max(0.05)).max(0.0);
            let faded = 0.002 * (m - bed).max(0.0);
            *mats = m + e - faded;
            *detritus = *detritus * 0.9994 + lost + faded;
            income[i % 8] += d.max(0.0) + e;
        }
        let income: f32 = income.iter().sum();
        self.canopy.fill(0.0);
        self.income += income as f64;
    }

    /// The current carries loose matter. It piles up where the water is slow.
    fn drift(&mut self) {
        let mut next = vec![0.0f32; W * H];
        let from = &self.food[1];
        for y in 0..H {
            for x in 0..W {
                let i = y * W + x;
                let v = from[i];
                if v < 1e-6 {
                    continue;
                }
                let f = self.flow[(y / 2) * CW + x / 2];
                let (a, b) = ((1.2 * f[0]).clamp(-0.45, 0.45), (1.2 * f[1]).clamp(-0.45, 0.45));
                let tx = y * W + if a > 0.0 { (x + 1) % W } else { (x + W - 1) % W };
                let ty = if b > 0.0 { (y + 1) % H } else { (y + H - 1) % H } * W + x;
                let (gx, gy) = (if self.rock[tx] { 0.0 } else { a.abs() }, if self.rock[ty] { 0.0 } else { b.abs() });
                next[tx] += v * gx;
                next[ty] += v * gy;
                next[i] += v * (1.0 - gx - gy);
            }
        }
        self.food[1] = next;
    }

    /// Scent leaks out of its sources, spreads, blows with the current and fades. Rock stops it.
    /// Runs every other tick.
    fn spread_scent(&mut self) {
        // Food is a source; bodies have already added themselves.
        for (k, &at) in CHEM.iter().enumerate() {
            let (i, j, f) = bin(at);
            let food = &self.food[k];
            for y in 0..CH {
                for x in 0..CW {
                    let (a, b) = (2 * y * W + 2 * x, (2 * y + 1) * W + 2 * x);
                    let v = 0.25 * (food[a] + food[a + 1] + food[b] + food[b + 1]);
                    let s = &mut self.source[y * CW + x];
                    s[i] += v * (1.0 - f);
                    s[j] += v * f;
                }
            }
        }
        const FADE: f32 = 0.006;
        for y in 0..CH {
            let row = |y: usize| &self.scent[y * CW..(y + 1) * CW];
            let (down, me, up) = (row((y + CH - 1) % CH), row(y), row((y + 1) % CH));
            let here = y * CW..(y + 1) * CW;
            let out = self.scratch[here.clone()].iter_mut().zip(&self.mixing[here.clone()]).zip(&self.source[here]);
            for (x, ((out, w), s)) in out.enumerate() {
                let (l, r) = (&me[if x == 0 { CW - 1 } else { x - 1 }], &me[if x == CW - 1 { 0 } else { x + 1 }]);
                let (d, u, m) = (&down[x], &up[x], &me[x]);
                let keep = 1.0 - w[0] - w[1] - w[2] - w[3] - FADE;
                *out = std::array::from_fn(|k| keep * m[k] + w[0] * l[k] + w[1] * r[k] + w[2] * d[k] + w[3] * u[k] + FADE * s[k]);
            }
        }
        std::mem::swap(&mut self.scent, &mut self.scratch);
        self.source.iter_mut().for_each(|s| *s = [0.0; BINS]);
    }

    /// Leave an equal amount on each of some patches of ground.
    pub fn litter(&mut self, kind: usize, ground: &[u32], amount: f64) {
        for &k in ground {
            if !self.rock[k as usize] {
                let f = &mut self.food[kind][k as usize];
                *f = (*f + amount as f32).min(2.0);
            }
        }
    }

    pub fn drop_food(&mut self, kind: usize, x: f64, y: f64, r: f64, amount: f64) {
        let (food, rock) = (&mut self.food[kind], &self.rock);
        disc(x, y, r, |i| {
            if !rock[i] {
                food[i] = (food[i] + amount as f32).min(2.0);
            }
        });
    }

    /// Whether a point is open water, at least `room` from any rock.
    pub fn open(&self, x: f64, y: f64, room: f64) -> bool {
        sample(&self.wall, x, y) >= room
    }

    /// Which way is out of the rock near a point. Zero deep inside and far away.
    pub fn outward(&self, x: f64, y: f64) -> (f64, f64) {
        let gx = sample(&self.wall, wrap(x + 1.0, W), y) - sample(&self.wall, wrap(x - 1.0, W), y);
        let gy = sample(&self.wall, x, wrap(y + 1.0, H)) - sample(&self.wall, x, wrap(y - 1.0, H));
        let g = length(gx, gy);
        if g < 1e-3 { (0.0, 0.0) } else { (gx / g, gy / g) }
    }

    /// Slide a body of radius `r` out of the rock it has run into. Small bodies fit through gaps
    /// that large ones do not.
    pub fn clear_of_rock(&self, mut x: f64, mut y: f64, r: f64) -> (f64, f64) {
        let need = (0.7 * r).min(FAR as f64 - 1.5);
        for _ in 0..3 {
            let d = sample(&self.wall, x, y);
            if d >= need {
                break;
            }
            let (gx, gy) = self.outward(x, y);
            if (gx, gy) == (0.0, 0.0) {
                break;
            }
            let push = (need - d).min(1.0);
            x = wrap(x + push * gx, W);
            y = wrap(y + push * gy, H);
        }
        (x, y)
    }
}

/// How strongly a receptor tuned to a point responds to each scent bin.
pub fn receptor(tune: f64, focus: f64) -> [f32; BINS] {
    std::array::from_fn(|i| crate::genome::match_(i as f64 / BINS as f64, tune, focus) as f32)
}

/// Names of the foods, in the order of `Place::food`.
pub const FOODS: [(&str, f64); 3] = [("algae", ALGAE), ("detritus", DETRITUS), ("mats", MAT)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_world_keeps_its_foods_and_stays_finite() {
        let mut p = Place::new(5);
        let total = |p: &Place, k: usize| p.food[k].iter().map(|&f| f as f64).sum::<f64>();
        let before = [0, 1, 2].map(|k| total(&p, k));
        for _ in 0..4000 {
            p.step(1.0);
        }
        for k in 0..3 {
            let t = total(&p, k);
            assert!(t.is_finite() && t > 0.2 * before[k] && t < 30.0 * before[k], "food {k}: {} then {t}", before[k]);
        }
        assert!(p.scent.iter().flatten().all(|s| s.is_finite() && *s >= 0.0));
        let rock = p.rock.iter().filter(|r| **r).count() as f64 / (W * H) as f64;
        assert!((0.01..0.15).contains(&rock), "rock covers {rock}");
    }

    #[test]
    fn rock_pushes_bodies_out_and_stops_scent() {
        let mut p = Place::new(6);
        p.rock.iter_mut().for_each(|r| *r = false);
        p.survey();
        p.build(100.0, 100.0, 6.0, true);
        let (x, y) = (105.0, 100.0);
        let mut at = (x, y);
        for _ in 0..6 {
            at = p.clear_of_rock(at.0, at.1, 3.0);
        }
        assert!(sample(&p.wall, at.0, at.1) > 1.7 && at.0 > x, "{at:?}");
        assert!(p.scent[50 * CW + 50].iter().sum::<f32>() >= 0.0);
        assert!(p.mixing[50 * CW + 50].iter().all(|w| *w == 0.0));
    }

    #[test]
    fn a_vent_opened_by_hand_is_warm_at_once() {
        let mut p = Place::new(3);
        let (x, y) = (40.0, 40.0);
        let (before, n) = (sample(&p.warmth, x, y), p.vents.len());
        p.vent_at(x, y);
        assert!(sample(&p.warmth, x, y) > before + 0.2 && p.vents.len() == n);
    }

    #[test]
    fn vents_wander_but_never_run_out() {
        let mut p = Place::new(4);
        for _ in 0..40 {
            p.tick += 1000;
            for _ in 0..50 {
                p.stir();
            }
            assert_eq!(p.vents.iter().filter(|v| !v.followed).count(), VENTS);
            assert!(p.vents.iter().all(|v| v.heat <= 1.0 && v.x < W as f64 && v.y < H as f64));
        }
    }

    #[test]
    fn noon_goes_round_the_world() {
        let mut p = Place::new(7);
        p.tick = 0;
        assert!(p.daylight(0.0) < 0.01 && p.daylight(W as f64 / 2.0) > 0.99);
        p.tick = DAY as u64 / 2;
        assert!(p.daylight(0.0) > 0.99);
    }
}
