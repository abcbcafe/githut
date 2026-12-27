//! Headless experiments. `cargo run --release --bin lab -- <ecology|growth|controls|rivals|compass|corridor|ceiling> [ticks]`
//! Each one runs its seeds or conditions on separate threads and prints a table.

use primus_motor::math::Rng;
use primus_motor::mind::*;
use primus_motor::trials::corridor;
use primus_motor::world::*;
use std::time::Instant;

/// Worlds that were never looked at while the parameters were being chosen (those were 0 to 999).
const FRESH: u64 = 10_000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let what = args.get(1).map_or("ecology", |s| s.as_str());
    let ticks = |default: u64| args.get(2).map_or(default, |s| s.parse().expect("ticks"));
    match what {
        "ecology" => ecology(ticks(4000)),
        "growth" => growth(ticks(60_000)),
        "controls" => controls(ticks(2500)),
        "rivals" => rivals(ticks(3000)),
        "compass" => compass(ticks(1500)),
        "corridor" => corridors(),
        "ceiling" => ceiling(),
        _ => eprintln!("unknown experiment {what:?}: use ecology, growth, controls, rivals, compass, corridor or ceiling"),
    }
}

/// Run jobs on up to four threads and return their results in order.
fn parallel<T: Send, R: Send>(jobs: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let queue = std::sync::Mutex::new(jobs.into_iter().enumerate().collect::<Vec<_>>());
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some((i, job)) = queue.lock().unwrap().pop() else { break };
                let r = f(job);
                done.lock().unwrap().push((i, r));
            });
        }
    });
    let mut out = done.into_inner().unwrap();
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

fn mean(x: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for v in x {
        s += v;
        n += 1.0;
    }
    s / f64::max(n, 1.0)
}

/// The whole world: does it sustain itself, and what do lineages turn into?
fn ecology(ticks: u64) {
    for report in parallel((0..4u64).collect(), |seed| {
        let mut w = World::new(seed, 24, Rules::default());
        let t0 = Instant::now();
        let mut out = String::new();
        for t in 1..=ticks {
            w.step();
            if t % (ticks / 5).max(1) == 0 {
                let n = w.agents.len();
                let mut sizes: Vec<_> = w.agents.iter().map(|a| a.size()).collect();
                sizes.sort();
                out += &format!(
                    "seed {seed} tick {t:6}  pop {n:3}  cells {:3} median {:4} max  depth {}  energy {:.2}  F {:.1}  generation {:3}  births {:4}  starved {:4}  eaten {:4}  {:.0} ticks/s\n",
                    sizes[n / 2],
                    sizes[n - 1],
                    w.agents.iter().map(|a| a.mind.depth()).max().unwrap(),
                    mean(w.agents.iter().map(|a| a.fraction())),
                    mean(w.agents.iter().map(|a| a.surprise)),
                    w.agents.iter().map(|a| a.generation).max().unwrap(),
                    w.tally.births,
                    w.tally.starved,
                    w.tally.eaten,
                    t as f64 / t0.elapsed().as_secs_f64()
                );
            }
        }
        out
    }) {
        print!("{report}");
    }
}

/// Is there a ceiling? Four agents that cannot die share a plate; follow the first one.
/// Prints as it goes, because the interesting part is far out.
fn growth(ticks: u64) {
    parallel((0..4u64).collect(), |seed| {
        let rules = Rules { immortal: true, breeding: false, floor: 4, ..Rules::default() };
        let mut w = World::new(100 + seed, 4, rules);
        let (mut next, mut f, mut n) = (250u64, 0.0, 0.0);
        for t in 1..=ticks {
            w.step();
            f += w.agents[0].percept.free_energy;
            n += 1.0;
            if t == next || t == ticks {
                let m = &w.agents[0].mind;
                let levels: Vec<_> = m.levels.iter().map(|l| format!("{}{}", l.cells.len(), if l.live { "" } else { "?" })).collect();
                println!(
                    "seed {seed} tick {t:7}  cells {:5}  depth {}  levels {:5} | {}  free energy {:5.1} nats/tick  mean field width {:.3}",
                    m.size(),
                    m.depth(),
                    m.cells.len(),
                    levels.join(" | "),
                    f / n,
                    mean((0..D).map(|d| m.prior.width[d].sqrt()))
                );
                (f, n) = (0.0, 0.0);
                next *= 2;
            }
        }
    });
}

/// What drives survival? Founders that cannot breed, one term of the theory removed at a time.
fn controls(ticks: u64) {
    let base = Rules { breeding: false, floor: 0, ..Rules::default() };
    let conditions = [
        ("active inference", base.clone(), false),
        ("no curiosity", Rules { curiosity: 0.0, ..base.clone() }, false),
        ("no growth", Rules { growth: false, ..base.clone() }, false),
        ("random actions", base, true),
    ];
    let seeds = 16u64;
    let jobs: Vec<_> = (0..conditions.len()).flat_map(|c| (0..seeds).map(move |s| (c, s))).collect();
    let results = parallel(jobs, |(c, s)| {
        let mut w = World::new(FRESH + s, 16, conditions[c].1.clone());
        w.agents.iter_mut().for_each(|a| a.dice = conditions[c].2);
        let mut lived = 0.0;
        for _ in 0..ticks {
            w.step();
            lived += w.agents.len() as f64;
            if w.agents.is_empty() {
                break;
            }
        }
        (c, lived / 16.0, w.agents.len(), w.tally.starved, w.tally.eaten)
    });
    println!("16 founders without breeding, {seeds} worlds, {ticks} ticks");
    for (c, (name, ..)) in conditions.iter().enumerate() {
        let r: Vec<_> = results.iter().filter(|r| r.0 == c).collect();
        let m = mean(r.iter().map(|r| r.1));
        let se = (mean(r.iter().map(|r| (r.1 - m).powi(2))) / (r.len() as f64 - 1.0)).sqrt();
        println!(
            "{name:18}  mean lifetime {m:6.0} ± {se:3.0} ticks   per world: {:4.1} alive at the end, {:4.1} starved, {:4.1} eaten",
            mean(r.iter().map(|r| r.2 as f64)),
            mean(r.iter().map(|r| r.3 as f64)),
            mean(r.iter().map(|r| r.4 as f64))
        );
    }
}

/// Fitness, measured the only way that counts: both kinds in one world, breeding, competing for
/// the same food. Half of the founders act by inference and half by dice.
fn rivals(ticks: u64) {
    let checkpoints = 4;
    let runs = parallel((0..16u64).collect(), |s| {
        let mut w = World::new(FRESH + s, 24, Rules { floor: 0, ..Rules::default() });
        w.agents.iter_mut().enumerate().for_each(|(i, a)| a.dice = i % 2 == 0);
        let mut out = Vec::new();
        for t in 0..=ticks {
            if t % (ticks / checkpoints) == 0 {
                let dice = w.agents.iter().filter(|a| a.dice).count();
                out.push((w.agents.len() - dice, dice));
            }
            w.step();
        }
        out
    });
    println!("inference against dice in one world, mean of {} worlds", runs.len());
    for k in 0..=checkpoints as usize {
        println!(
            "tick {:6}   inference {:5.1}   dice {:5.1}",
            k as u64 * ticks / checkpoints,
            mean(runs.iter().map(|r| r[k].0 as f64)),
            mean(runs.iter().map(|r| r[k].1 as f64))
        );
    }
}

/// Do they learn to steer? The compass is the mean cosine between where a hungry agent on bare
/// ground moves and where the smell of food comes from: 0 is chance, 1 is straight at it.
fn compass(ticks: u64) {
    let conditions = ["active inference", "no curiosity", "random actions", "scripted forager"];
    let jobs: Vec<_> = (0..conditions.len()).flat_map(|c| (0..16u64).map(move |s| (c, s))).collect();
    let runs = parallel(jobs, |(c, s)| {
        let curiosity = if c == 1 { 0.0 } else { 1.0 };
        let mut w = World::new(FRESH + s, 12, Rules { breeding: false, floor: 0, curiosity, ..Rules::default() });
        for a in w.agents.iter_mut() {
            a.dice = c == 2;
            a.oracle = c == 3;
        }
        let mut sums = [[0.0f64; 2]; 2];
        for t in 0..ticks {
            w.step();
            for a in &w.agents {
                let (x, y) = (a.sensed[SMELL_AHEAD], a.sensed[SMELL_SIDE]);
                if a.fraction() > 0.7 || a.sensed[FOOD] > 0.3 || x.hypot(y) < 0.4 {
                    continue;
                }
                let way = match a.action {
                    FORWARD | DASH => 0.0,
                    LEFT => 0.7,
                    RIGHT => -0.7,
                    _ => continue,
                };
                let half = (t >= ticks / 3) as usize;
                sums[half][0] += (y.atan2(x) - way).cos();
                sums[half][1] += 1.0;
            }
        }
        (c, sums, w.agents.len())
    });
    println!("12 founders without breeding, 16 worlds, {ticks} ticks");
    for (c, name) in conditions.iter().enumerate() {
        let sum = |h: usize, k: usize| runs.iter().filter(|r| r.0 == c).map(|r| r.1[h][k]).sum::<f64>();
        let alive: usize = runs.iter().filter(|r| r.0 == c).map(|r| r.2).sum();
        let mean = |h: usize| if sum(h, 1) > 0.0 { format!("{:+.2}", sum(h, 0) / sum(h, 1)) } else { "never hungry".into() };
        println!("{name:18}  compass {} in the first third, {} after   alive at the end {alive:3} of 192", mean(0), mean(1));
    }
}

/// When does curiosity pay? Food is at the end of a corridor and 150 steps of energy are in store.
fn corridors() {
    println!("160 agents each; food at the far end; starvation after 150 steps without a meal");
    let jobs: Vec<_> = [6usize, 9, 12, 16].iter().flat_map(|&n| [1.0, 0.0, f64::NAN].map(|c| (n, c))).collect();
    for line in parallel(jobs, |(n, c)| {
        let r: Vec<_> = (0..160).map(|s| corridor(n, c, s)).collect();
        let mut first: Vec<_> = r.iter().map(|r| r.0).collect();
        first.sort();
        format!(
            "{n:2} places  {:16}  found food {:3}  alive after 1000 steps {:3}  median first meal {}",
            if c.is_nan() { "random actions" } else if c > 0.0 { "active inference" } else { "no curiosity" },
            r.iter().filter(|r| r.0 < 1000).count(),
            r.iter().filter(|r| r.1).count(),
            if first[80] < 1000 { first[80].to_string() } else { "never".into() }
        )
    }) {
        println!("{line}");
    }
}

/// Does the mind itself have a ceiling, apart from what a world offers and what a body can feed?
/// One mind, no body, and a stream of sensations with a known number of distinct causes.
fn ceiling() {
    println!("one mind; every cause is a random point in sensor space, seen about 20 times, noise 0.03");
    for line in parallel(vec![10usize, 30, 100, 300, 1000, 3000], |causes| {
        let mut rng = Rng::new(FRESH + causes as u64);
        let at: Vec<Obs> = (0..causes).map(|_| std::array::from_fn(|_| rng.f() * 2.0 - 1.0)).collect();
        let mut m = Mind::new(Genome::founder(0.0));
        let t0 = Instant::now();
        for t in 0..20 * causes {
            let mut o = at[rng.below(causes)];
            o.iter_mut().for_each(|x| *x += 0.03 * rng.normal());
            m.perceive(&o, REST, 0.0, usize::MAX >> 8, t as u32);
            m.divide(t as u32, &mut rng);
            m.reduce(&mut rng);
        }
        format!("{causes:5} causes   {:5} cells on the first level, depth {}   {:.1} s", m.cells.len(), m.depth(), t0.elapsed().as_secs_f64())
    }) {
        println!("{line}");
    }
}
