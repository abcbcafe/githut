//! Headless experiments. `cargo run --release --bin lab -- <experiment> [ticks] [directory]`
//! Each one runs its seeds or conditions on separate threads and prints a table.
//!
//! - `ecology`: how the ordinary world is doing, over time (`ecology 4000 2`: with only the third
//!   kind of founder)
//! - `evolve`: a long run that saves its genomes to the directory, next to a neutral shadow.
//!   `evolve 50000 out 4 peaceful` starts with world 4 and without the founding hunter, and
//!   `evolve 30000 out 0 incurious` has nobody find anything out for its own sake
//! - `drift <directory>`: the comparison with that shadow, from the last checkpoint
//! - `garden`: those genomes (or the ark's) against the founders, in worlds new to both
//! - `ark <directory>...`: pack a cross-section of those genomes into `assets/ark.bin`
//! - `growth`, `ceiling`: how large a mind gets, in a world and in a bare stream of causes
//! - `controls`, `rivals`, `compass`, `corridor`: what each part of the theory is worth
//!   (`controls 3000 evolved` and `rivals 1500 evolved` ask it of the ark's genomes)
//! - `duel`: the same for any two kinds (`duel 1500 ark nothing curiosity 96`: whole minds against
//!   incurious ones in 96 worlds)
//! - `tastes`: how much curiosity is best. `worth`: what there is to gain from knowing more
//! - `meet <ticks> <files> <files>`: two lines of descent that evolved apart, in one world.
//!   `incurious` after that: the second keeps to the rule it evolved under
//! - `bodies`: the same creatures with different shapes
//! - `balance`: whether several ways of life last (`balance 12000 first`, or files of genomes)
//! - `motion`: how they get about, and how many go in circles (`motion 3000 evolved`, or `first`)
//! - `shapes <file.svg>`: what the founders, the ark and random mutants grow into

use primus_motor::genome::*;
use primus_motor::math::Rng;
use primus_motor::mind::*;
use primus_motor::place::{ring, H, W};
use primus_motor::trials::corridor;
use primus_motor::web::unpack;
use primus_motor::world::*;
use std::collections::BTreeMap;
use std::time::Instant;

/// Worlds that were never looked at while the parameters were being chosen. Those were 0 to 999 and,
/// while curiosity was being worked out, 10,000 to 10,999.
const FRESH: u64 = 20_000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let what = args.get(1).map_or("ecology", |s| s.as_str());
    let ticks = |default: u64| args.get(2).map_or(default, |s| s.parse().expect("ticks"));
    let worlds = |i: usize| args.get(i).map_or(32, |s| s.parse().expect("number of worlds"));
    match what {
        "ecology" => ecology(ticks(4000), args.get(3).map(|s| s.parse().expect("which founder"))),
        "evolve" => {
            let first = args.get(4).map_or(0, |s| s.parse().expect("number of the first world"));
            evolve(ticks(100_000), args.get(3).map_or("target/evolved", |s| s.as_str()), first, args.get(5).map_or("", |s| s.as_str()));
        }
        "drift" => drift(args.get(2).map_or("target/evolved", |s| s.as_str())),
        "growth" => growth(ticks(60_000)),
        "garden" => garden(ticks(3000), args.get(3).map(|s| s.as_str())),
        "ark" => ark(if args.len() > 2 { args[2..].to_vec() } else { vec!["target/evolved".into()] }),
        "controls" => controls(ticks(3000), args.get(3).is_some_and(|s| s == "evolved")),
        "rivals" => rivals(ticks(1500), args.get(3).map_or("first", |s| s.as_str())),
        "duel" => duel(ticks(1500), args.get(3).map_or("ark", |s| s.as_str()), args.get(4).map_or("nothing", |s| s.as_str()), args.get(5).map_or("curiosity", |s| s.as_str()), worlds(6)),
        "meet" => meet(ticks(1500), args.get(3).expect("files of genomes"), args.get(4).expect("files of genomes"), args.get(5).is_some_and(|s| s == "incurious"), worlds(6)),
        "tastes" => tastes(ticks(1500), args.get(3).map_or("ark", |s| s.as_str()), worlds(4)),
        "worth" => worth(ticks(800), args.get(3).map_or("ark", |s| s.as_str())),
        "compass" => compass(ticks(1500)),
        "corridor" => corridors(),
        "ceiling" => ceiling(),
        "bodies" => bodies(ticks(1500)),
        "balance" => balance(ticks(12_000), std::env::args().nth(3).as_deref().unwrap_or("")),
        "motion" => motion(ticks(3000), std::env::args().nth(3).as_deref().unwrap_or("shapes")),
        "shapes" => shapes(args.get(2).map_or("target/shapes.svg", |s| s.as_str())),
        _ => eprintln!("unknown experiment {what:?}: use ecology, evolve, drift, garden, ark, growth, ceiling, controls, rivals, duel, meet, tastes, worth, compass, corridor, bodies, motion, balance or shapes"),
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
fn ecology(ticks: u64, only: Option<usize>) {
    parallel((0..4u64).collect(), |seed| {
        let mut rules = Rules::default();
        if let Some(k) = only {
            rules.founders = vec![rules.founders.swap_remove(k)];
        }
        let kinds = rules.founders.len();
        let mut w = World::new(seed, 40, rules);
        // Which kind of founder a body descends from. Spores that drift in later count as none.
        w.agents.iter_mut().enumerate().for_each(|(i, a)| a.mark = 1 + (i % kinds) as u32);
        let t0 = Instant::now();
        for t in 1..=ticks {
            w.step();
            if t % (ticks / 6).max(1) == 0 {
                let lines: Vec<_> = (1..=kinds as u32).map(|k| w.agents.iter().filter(|a| a.mark == k).count()).collect();
                println!("{} | of each founder {lines:?}", report(seed, &w, t as f64 / t0.elapsed().as_secs_f64()));
            }
        }
    });
}

fn report(seed: u64, w: &World, speed: f64) -> String {
    let n = w.agents.len().max(1);
    let mut sizes: Vec<_> = w.agents.iter().map(|a| a.size()).collect();
    sizes.sort();
    let meals: Vec<f64> = (0..5).map(|k| w.agents.iter().map(|a| a.meals[k]).sum()).collect();
    let all = meals.iter().sum::<f64>().max(1e-9);
    let stock = |k: usize| w.place.food[k].iter().map(|&f| f as f64).sum::<f64>();
    format!(
        "seed {seed} tick {:6} pop {:3} species {:2} cells {:3}/{:3} gen {:3} births {:5} starved {:5} eaten {:4} | senses {:4.1} acts {:3.1} gut {:3.1} | meals % algae {:2.0} detritus {:2.0} mats {:2.0} flesh {:2.0} light {:2.0} | stock {:5.0} {:5.0} {:5.0} | hunters {} | {:.0}/s",
        w.tick(),
        w.agents.len(),
        w.species.iter().filter(|s| s.count > 3).count(),
        sizes.get(n / 2).unwrap_or(&0),
        sizes.last().unwrap_or(&0),
        w.agents.iter().map(|a| a.generation).max().unwrap_or(0),
        w.tally.births,
        w.tally.starved,
        w.tally.eaten,
        mean(w.agents.iter().map(|a| a.mind.genome.senses.len() as f64)),
        mean(w.agents.iter().map(|a| a.mind.genome.acts.len() as f64)),
        mean(w.agents.iter().map(|a| a.mind.genome.enzymes.len() as f64)),
        100.0 * meals[0] / all,
        100.0 * meals[1] / all,
        100.0 * meals[2] / all,
        100.0 * meals[3] / all,
        100.0 * meals[4] / all,
        stock(0),
        stock(1),
        stock(2),
        w.agents.iter().filter(|a| a.hunts()).count(),
        speed
    )
}

/// Let four worlds run for a long time next to their neutral shadows: populations with the same
/// births and deaths on the same ticks, but falling on anybody. What the living have and the
/// shadows lack is adaptation; what both have is drift. The living genomes are kept in `out`.
///
/// `how`: `peaceful` starts without hunters, `incurious` has nobody find anything out for its own sake.
fn evolve(ticks: u64, out: &str, first: u64, how: &str) {
    std::fs::create_dir_all(out).expect("output directory");
    let mut founders = Genome::founders();
    if how == "peaceful" {
        founders.retain(|g| g.acts.iter().all(|a| a.bite == 0.0));
    }
    parallel((0..4).collect(), |k| {
        let seed = first + k;
        let curiosity = if how == "incurious" { 0.0 } else { 1.0 };
        let mut w = World::new(seed, 40, Rules { founders: founders.clone(), curiosity, ..Rules::default() });
        let mut rng = Rng::new(seed ^ 0xD1CE);
        // The shadow has a birth, a death and a hatching whenever the world does, but which genome
        // it happens to is a throw of the dice.
        let mut shadow: Vec<Genome> = w.agents.iter().map(|a| a.mind.genome.clone()).collect();
        let mut bank: Vec<Genome> = w.bank.clone();
        let t0 = Instant::now();
        let mut log = String::new();
        for t in 1..=ticks {
            let (before, count) = (w.tally, w.agents.len());
            w.step();
            let births = w.tally.births - before.births;
            let deaths = w.tally.starved + w.tally.eaten - before.starved - before.eaten;
            let hatched = w.agents.len() + deaths as usize - count - births as usize;
            for _ in 0..births {
                let g = shadow[rng.below(shadow.len())].bud(None, 1.0, &mut rng).genome;
                bury(&mut bank, &g, &mut rng);
                shadow.push(g);
            }
            for _ in 0..hatched {
                let from = if bank.is_empty() { &w.rules.founders } else { &bank };
                let g = from[rng.below(from.len())].clone();
                shadow.push(g);
            }
            for _ in 0..deaths {
                shadow.swap_remove(rng.below(shadow.len()));
            }
            assert_eq!(shadow.len(), w.agents.len(), "the shadow must keep step with the world");
            if t % (ticks / 20).max(1) == 0 {
                log += &report(seed, &w, t as f64 / t0.elapsed().as_secs_f64());
                log += "\n";
                let mut living: Vec<_> = w.species.iter().filter(|s| s.count > 3).collect();
                living.sort_by_key(|s| std::cmp::Reverse(s.count));
                for s in living.iter().take(6) {
                    log += &format!("    {}\n", portrait(s, &w));
                }
                std::fs::write(format!("{out}/log-{k}.txt"), &log).expect("log");
                let bytes = |g: &mut dyn Iterator<Item = &Genome>| g.flat_map(|g| g.encode()).flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
                std::fs::write(format!("{out}/genomes-{k}.bin"), bytes(&mut w.agents.iter().map(|a| &a.mind.genome))).expect("genomes");
                std::fs::write(format!("{out}/shadow-{k}.bin"), bytes(&mut shadow.iter())).expect("shadow");
            }
        }
    });
    drift(out);
}

/// What selection did: traits of the living next to those of the shadow, which had the same births
/// and deaths but no reason for any of them. Reads the last checkpoint `evolve` saved.
fn drift(from: &str) {
    let read = |what: &str, k: usize| unpack(&std::fs::read(format!("{from}/{what}-{k}.bin")).expect("run `lab evolve` first"));
    let measure = |g: Vec<Genome>| -> Vec<Vec<f64>> { g.iter().map(|g| self::features(g).iter().map(|f| f.1).collect()).collect() };
    let ends = parallel((0..4).collect(), |k| (measure(read("genomes", k)), measure(read("shadow", k))));
    let features = features(&Genome::founder());
    println!("{:16} {:>8}   {:>24}   {:>24}", "", "founder", "living, per world", "neutral shadow");
    for (k, (name, founder)) in features.iter().enumerate() {
        let column = |f: fn(&(Vec<Vec<f64>>, Vec<Vec<f64>>)) -> &Vec<Vec<f64>>| -> String {
            ends.iter().map(|e| format!("{:6.2}", mean(f(e).iter().map(|g| g[k])))).collect()
        };
        println!("{name:16} {founder:8.2}   {:>24}   {:>24}", column(|e| &e.0), column(|e| &e.1));
    }
}

/// Did evolution make them better, or only different? Newly hatched spores of evolved and of
/// founding genomes, equally ignorant, share worlds that none of their ancestors ever saw. They
/// breed true, so that only the genomes they came with are compared.
fn garden(ticks: u64, from: Option<&str>) {
    let kinds: Vec<(String, Vec<Genome>)> = match from {
        Some(dir) => (0..4).map(|k| (format!("from world {k}"), unpack(&std::fs::read(format!("{dir}/genomes-{k}.bin")).expect("genomes")))).collect(),
        None => vec![("the ark".into(), unpack(include_bytes!("../../assets/ark.bin")))],
    };
    let worlds = 16 / kinds.len() as u64;
    let jobs: Vec<_> = (0..kinds.len()).flat_map(|k| (0..worlds).map(move |s| (k, s))).collect();
    let runs = parallel(jobs, |(k, s)| {
        // Ten founders of either kind.
        let mut w = World::new(FRESH + s, 20, Rules { mutation: 0.0, floor: 0, ..Rules::default() });
        for _ in 0..20 {
            let i = w.rng.below(kinds[k].1.len());
            let g = kinds[k].1[i].clone();
            w.spore(g).mark = 1;
        }
        let mut out = Vec::new();
        for t in 0..=ticks {
            if t % (ticks / 4) == 0 {
                let new = w.agents.iter().filter(|a| a.mark == 1).count();
                out.push((new as f64, (w.agents.len() - new) as f64));
            }
            w.step();
        }
        (k, out)
    });
    println!("evolved against founding genomes in one world, breeding true; mean of {worlds} fresh worlds each");
    for (k, (name, genomes)) in kinds.iter().enumerate() {
        let of: Vec<_> = runs.iter().filter(|r| r.0 == k).collect();
        let line: String = (0..5)
            .map(|c| format!("  {:5.1} : {:4.1}", mean(of.iter().map(|r| r.1[c].0)), mean(of.iter().map(|r| r.1[c].1))))
            .collect();
        println!("{name:14} ({:3} genomes)  evolved : founding at 0, 1/4 .. 4/4 {line}", genomes.len());
    }
}

/// Pack a cross-section of what `evolve` left behind into the file the page starts from: twelve
/// genomes from each world, chosen to be as different from each other as possible.
fn ark(from: Vec<String>) {
    let mut bytes = Vec::new();
    for (from, seed) in from.iter().flat_map(|f| (0..4).map(move |seed| (f, seed))) {
        let all = unpack(&std::fs::read(format!("{from}/genomes-{seed}.bin")).expect("run `lab evolve` first"));
        let mut kept = vec![all[0].clone()];
        while kept.len() < 12.min(all.len()) {
            let lonely = |g: &Genome| kept.iter().map(|k| k.distance(g)).fold(f64::INFINITY, f64::min);
            kept.push(all.iter().max_by(|a, b| lonely(a).total_cmp(&lonely(b))).unwrap().clone());
        }
        println!("{from}, world {seed}: {} of {} genomes, least distance {:.2}", kept.len(), all.len(), kept.last().map_or(0.0, |l| kept[..kept.len() - 1].iter().map(|k| k.distance(l)).fold(f64::INFINITY, f64::min)));
        bytes.extend(kept.iter().flat_map(|g| g.encode()).flat_map(|x| x.to_le_bytes()));
    }
    std::fs::write("assets/ark.bin", &bytes).expect("assets/ark.bin");
    println!("assets/ark.bin: {} bytes", bytes.len());
}

/// Mean and its standard error.
fn spread(x: &[f64]) -> (f64, f64) {
    let m = mean(x.iter().copied());
    (m, (mean(x.iter().map(|x| (x - m).powi(2))) / (x.len() as f64 - 1.0)).sqrt())
}

/// Is shape more than looks? The same grazers and the same vent-dwellers, alike in every gene but
/// those for shape, live their lives in the same worlds.
fn bodies(ticks: u64) {
    let shoot = |fold, girth, curl| Shoot { id: 1, fold, from: 0.5, angle: 0.0, length: 1.0, girth, curl };
    let plans = [
        ("drop", vec![shoot(1.0, 0.9, 0.0)]),
        ("worm", vec![shoot(1.0, 0.1, 0.0)]),
        ("ring", vec![shoot(1.0, 0.1, 6.0)]),
        ("spiral", vec![shoot(1.0, 0.06, 11.0)]),
        ("pinwheel", vec![shoot(3.0, 0.12, 2.2)]),
        ("bell", vec![shoot(2.0, 0.2, 1.9)]),
        ("star", vec![shoot(5.0, 0.16, 0.0)]),
        ("feathered star", vec![shoot(5.0, 0.1, 0.0), Shoot { from: 0.3, angle: 0.9, length: 0.4, ..shoot(2.0, 0.15, 0.0) }]),
    ];
    let homes = [("grazers", Genome::founder()), ("vent-dwellers", Genome::vent_founder())];
    let seeds = 32u64;
    let jobs: Vec<_> = (0..homes.len()).flat_map(|h| (0..plans.len()).flat_map(move |p| (0..seeds).map(move |s| (h, p, s)))).collect();
    let results = parallel(jobs, |(h, p, s)| {
        let g = Genome { shoots: plans[p].1.clone(), ..homes[h].1.clone() };
        let mut w = World::new(FRESH + s, 16, Rules { breeding: false, floor: 0, founders: vec![g], ..Rules::default() });
        let mut lived = 0.0;
        for _ in 0..ticks {
            w.step();
            lived += w.agents.len() as f64 / 16.0;
        }
        (h, p, lived)
    });
    println!("16 spores without breeding, {seeds} worlds, {ticks} ticks: mean lifetime, and the difference to a drop in the same world");
    for (h, (home, _)) in homes.iter().enumerate() {
        for (p, (plan, _)) in plans.iter().enumerate() {
            let of = |p: usize| results.iter().filter(move |r| r.0 == h && r.1 == p).map(|r| r.2);
            let (m, se) = spread(&of(p).collect::<Vec<_>>());
            let (d, sd) = spread(&of(p).zip(of(0)).map(|(a, b)| a - b).collect::<Vec<_>>());
            println!("{home:14} {plan:15} {m:5.0} ± {se:3.0}   {d:+5.0} ± {sd:3.0}");
        }
    }
}

/// How do they get about? Every body is followed for windows of 60 ticks. It circles if it made at
/// least one full turn and ended up within twice its own reach of where it began.
fn motion(ticks: u64, from: &str) {
    const WINDOW: u64 = 60;
    let ark = unpack(include_bytes!("../../assets/ark.bin"));
    let runs = parallel((0..4u64).collect(), |seed| {
        let first = from == "first";
        let mut w = World::new(FRESH + seed, if first { 44 } else { 0 }, Rules { ceiling: 100, ..Rules::default() });
        for _ in 0..if first { 0 } else { 44 } {
            let mut g = ark[w.rng.below(ark.len())].clone();
            if from == "shapes" {
                g = g.reshaped(&mut w.rng);
            }
            w.spore(g);
        }
        w.stock(&w.agents.iter().map(|a| a.mind.genome.clone()).collect::<Vec<_>>());
        // Windows, circling ones, other ones that got nowhere, acts that turn, distance, how many
        // of the windows are of rooted bodies, and how many of those circle.
        let mut sums = [[0.0f64; 7]; 2];
        let mut kinds: BTreeMap<u32, [f64; 2]> = BTreeMap::new();
        let mut tracks: BTreeMap<u32, [f64; 5]> = BTreeMap::new();
        for t in 0..ticks {
            w.step();
            let late = (2 * t / ticks) as usize;
            for a in &w.agents {
                let turns = a.act().turn.abs() > 0.3;
                let e = tracks.entry(a.id).or_insert([0.0; 5]);
                let step = [ring(a.x - a.px, W), ring(a.y - a.py, H), wrap_angle(a.heading - a.ph), turns as u8 as f64, 1.0];
                e.iter_mut().zip(step).for_each(|(e, s)| *e += s);
            }
            if (t + 1) % WINDOW == 0 {
                for a in &w.agents {
                    let e = tracks[&a.id];
                    if e[4] < WINDOW as f64 {
                        continue;
                    }
                    let far = e[0].hypot(e[1]) / a.mind.form.reach;
                    let circles = far < 2.0 && e[2].abs() > std::f64::consts::TAU;
                    let rooted = a.mind.genome.t[ROOT] > 0.4;
                    let row = [1.0, circles as u8 as f64, (far < 1.0 && !circles) as u8 as f64, e[3] / e[4], far, rooted as u8 as f64, (rooted && circles) as u8 as f64];
                    sums[late].iter_mut().zip(row).for_each(|(s, x)| *s += x);
                    if late == 1 {
                        let k = kinds.entry(a.species).or_default();
                        k[0] += 1.0;
                        k[1] += circles as u8 as f64;
                    }
                }
                tracks.clear();
            }
        }
        (sums, kinds)
    });
    println!("from {from}, {ticks} ticks, 4 worlds, in windows of {WINDOW} ticks");
    for (q, half) in ["first half", "second half"].iter().enumerate() {
        let s: Vec<f64> = (0..7).map(|k| runs.iter().map(|r| r.0[q][k]).sum()).collect();
        let n = s[0].max(1.0);
        println!(
            "{half:12} {n:6.0} windows: circling {:4.1}%, otherwise in place {:4.1}%, acts that turn {:4.1}%, mean distance {:4.1} reaches | rooted {:4.1}%, of which circling {:4.1}%",
            100.0 * s[1] / n, 100.0 * s[2] / n, 100.0 * s[3] / n, s[4] / n, 100.0 * s[5] / n, 100.0 * s[6] / s[5].max(1.0)
        );
    }
    let common: Vec<f64> = runs.iter().flat_map(|r| r.1.values()).filter(|k| k[0] >= 20.0).map(|k| k[1] / k[0]).collect();
    println!("species seen in 20 windows or more, second half: {}, circling a third of the time or more: {}", common.len(), common.iter().filter(|&&x| x > 0.33).count());
}

/// Do several ways of life last? Eight worlds start with everything evolution has come up with so
/// far, so that slow takeovers show early. A way of life is present if at least four bodies got more
/// than 40% of their energy from one source. The first third is not counted. The rules were tuned on
/// worlds 500 to 507 of the fresh ones, so this looks at others.
fn balance(ticks: u64, from: &str) {
    const SOURCES: [&str; 5] = ["algae", "detritus", "mats", "flesh", "light"];
    let pool = genomes(from);
    let looks = 24;
    let runs = parallel((0..8u64).collect(), |seed| {
        let mut w = World::new(FRESH + 600 + seed, 0, Rules { ceiling: 120, ..Rules::default() });
        for i in 0..60 {
            let g = pool[if from == "first" { i % pool.len() } else { w.rng.below(pool.len()) }].clone();
            w.spore(g);
        }
        w.stock(&w.agents.iter().map(|a| a.mind.genome.clone()).collect::<Vec<_>>());
        let mut rows = Vec::new();
        for t in 1..=ticks {
            w.step();
            if t % (ticks / looks) == 0 {
                let whole = |a: &Agent| a.meals.iter().sum::<f64>().max(1e-9);
                let all: f64 = w.agents.iter().map(whole).sum();
                let share: [f64; 5] = std::array::from_fn(|k| w.agents.iter().map(|a| a.meals[k]).sum::<f64>() / all.max(1e-9));
                let live: [f64; 5] = std::array::from_fn(|k| (w.agents.iter().filter(|a| a.meals[k] > 0.4 * whole(a)).count() >= 4) as u8 as f64);
                rows.push((share, live, w.agents.len() as f64, w.species.iter().filter(|s| s.count > 3).count() as f64));
            }
        }
        rows
    });
    println!("{} genomes, 8 worlds, {ticks} ticks, ceiling 120", pool.len());
    for (k, name) in SOURCES.iter().enumerate() {
        let late = |f: &dyn Fn(&([f64; 5], [f64; 5], f64, f64)) -> f64| mean(runs.iter().flat_map(|r| r[looks as usize / 3..].iter().map(f)));
        let line: String = runs.iter().map(|r| format!("{:4.0}", 100.0 * r[r.len() - 1].0[k])).collect();
        println!("{name:9} {:4.1}% of the diet, a way of life {:4.1}% of the time | % of the diet at the end, by world {line}", 100.0 * late(&|r| r.0[k]), 100.0 * late(&|r| r.1[k]));
    }
    let late = |f: &dyn Fn(&([f64; 5], [f64; 5], f64, f64)) -> f64| mean(runs.iter().flat_map(|r| r[looks as usize / 3..].iter().map(f)));
    println!("ways of life at a time {:.2}, bodies {:.0}, species {:.1}", late(&|r| r.1.iter().sum()), late(&|r| r.2), late(&|r| r.3));
}

/// Everything about a genome that can be averaged over a population.
fn features(g: &Genome) -> Vec<(&'static str, f64)> {
    let mut f: Vec<_> = TRAITS.iter().zip(g.t).skip(1).map(|(t, x)| (t.name, x)).collect();
    f.extend([
        ("senses", g.senses.len() as f64),
        ("acts", g.acts.len() as f64),
        ("enzymes", g.enzymes.len() as f64),
        ("digests algae", g.digests(ALGAE)),
        ("digests detritus", g.digests(DETRITUS)),
        ("digests mats", g.digests(MAT)),
        ("digests flesh", g.digests(MEAT)),
        ("fastest act", g.speed()),
        ("hardest bite", g.acts.iter().map(|a| a.bite).fold(0.0, f64::max)),
        ("feeds and goes", g.acts.iter().map(|a| a.feed * a.go.abs().min(1.5)).fold(0.0, f64::max)),
        ("upkeep x100", 100.0 * g.upkeep()),
        ("shoots", g.shoots.len() as f64),
        ("arms", g.shoots[0].fold.round()),
    ]);
    // Grown to sixty cells, how far it reaches and how wide it is.
    let form = Mind::cast(g.clone(), 60).form;
    f.extend([("reach", form.reach), ("width", form.slip)]);
    f
}

fn portrait(s: &Species, w: &World) -> String {
    let of: Vec<_> = w.agents.iter().filter(|a| a.species == s.id).collect();
    let meals: Vec<f64> = (0..5).map(|k| of.iter().map(|a| a.meals[k]).sum()).collect();
    let all = meals.iter().sum::<f64>().max(1e-9);
    let g = &of[of.len() / 2].mind.genome;
    let mut t = String::new();
    for (d, x) in TRAITS.iter().zip(g.t) {
        t += &format!("{} {x:.2} ", d.name);
    }
    format!(
        "species {} from {} n {} meals {} | {}| senses {} acts {} | digests {} | shape {}",
        s.id,
        s.parent,
        s.count,
        meals.iter().map(|m| format!("{:.0}", 100.0 * m / all)).collect::<Vec<_>>().join("/"),
        t,
        g.senses.iter().map(|s| format!("{:?}", s.kind)).collect::<Vec<_>>().join(","),
        g.acts.iter().map(|a| format!("({:.1} {:.1} {:.1} {:.1})", a.go, a.turn, a.feed, a.bite)).collect::<Vec<_>>().join(""),
        [ALGAE, DETRITUS, MAT, g.t[FLESH]].map(|c| format!("{:.2}", g.digests(c))).join("/"),
        g.shoots.iter().map(|s| format!("({:.0}x at {:.1} angle {:.1} long {:.2} thick {:.2} curl {:.1})", s.fold, s.from, s.angle, s.length, s.girth, s.curl)).collect::<Vec<_>>().join("")
    )
}

/// Is there a ceiling? Four agents that cannot die share a plate; follow the first one.
/// Prints as it goes, because the interesting part is far out.
fn growth(ticks: u64) {
    parallel((0..4u64).collect(), |seed| {
        let rules = Rules { immortal: true, breeding: false, floor: 0, founders: vec![Genome::founder()], ..Rules::default() };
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
                    mean(m.prior.width.iter().map(|w| w.sqrt()))
                );
                (f, n) = (0.0, 0.0);
                next *= 2;
            }
        }
    });
}

/// What drives survival? Spores that cannot breed, one term of the theory removed at a time. They
/// are founders, or a throw of the dice from the ark that is the same for every condition.
fn controls(ticks: u64, evolved: bool) {
    let ark = unpack(include_bytes!("../../assets/ark.bin"));
    let base = Rules { breeding: false, floor: 0, founders: vec![Genome::founder()], ..Rules::default() };
    let conditions = [
        ("active inference", Lack::Nothing),
        ("no curiosity", Lack::Curiosity),
        ("no growth", Lack::Growth),
        ("cells as one", Lack::Cells),
        ("random actions", Lack::Choice),
    ];
    let seeds = 48u64;
    let jobs: Vec<_> = (0..conditions.len()).flat_map(|c| (0..seeds).map(move |s| (c, s))).collect();
    let results = parallel(jobs, |(c, s)| {
        let mut rules = base.clone();
        if evolved {
            let mut rng = Rng::new(s);
            rules.founders = (0..16).map(|_| ark[rng.below(ark.len())].clone()).collect();
        }
        let mut w = World::new(FRESH + s, 16, rules);
        w.agents.iter_mut().for_each(|a| a.lack = conditions[c].1);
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
    println!("16 {} without breeding, {seeds} worlds, {ticks} ticks", if evolved { "evolved spores" } else { "founders" });
    for (c, (name, ..)) in conditions.iter().enumerate() {
        let of = |c: usize| results.iter().filter(move |r| r.0 == c);
        let r: Vec<_> = of(c).collect();
        let (m, se) = spread(&r.iter().map(|r| r.1).collect::<Vec<_>>());
        // World by world, because some worlds are kinder than others to everybody.
        let (lost, sl) = spread(&of(0).zip(of(c)).map(|(a, b)| a.1 - b.1).collect::<Vec<_>>());
        println!(
            "{name:18}  mean lifetime {m:5.0} ± {se:3.0} ticks, shorter by {lost:4.0} ± {sl:3.0} ({:3.0} %)   per world: {:4.1} alive at the end, {:4.1} starved, {:4.1} eaten",
            100.0 * lost / (m + lost),
            mean(r.iter().map(|r| r.2 as f64)),
            mean(r.iter().map(|r| r.3 as f64)),
            mean(r.iter().map(|r| r.4 as f64))
        );
    }
}

/// Fitness, measured the only way that counts: both kinds in one world, breeding, competing for the
/// same food. They are alike in every gene and breed true, but one of them lacks a part of the theory
/// and so do all its young. Growth is not among them: a body of one cell never gets to breed, so that
/// contest would be decided before it starts. A mind that takes its cells for one is the fair question.
fn rivals(ticks: u64, from: &str) {
    for lacking in ["curiosity", "cells", "both", "choice"] {
        duel(ticks, from, "nothing", lacking, 32);
    }
}

/// The same between any two kinds, each called by what it lacks.
fn duel(ticks: u64, from: &str, one: &str, other: &str, worlds: u64) {
    let lack = |name: &str| match name {
        "nothing" => Lack::Nothing,
        "curiosity" => Lack::Curiosity,
        "cells" => Lack::Cells,
        "both" => Lack::CuriosityAndCells,
        "choice" => Lack::Choice,
        _ => panic!("a mind can lack nothing, curiosity, cells, both or choice, not {name:?}"),
    };
    let (pool, lacks) = (genomes(from), [lack(one), lack(other)]);
    let runs = parallel((0..worlds).collect(), |s| contest(&[&pool, &pool], lacks, ticks, s));
    println!("24 that lack {one} and 24 that lack {other} in one world, from {from}, {worlds} worlds, {ticks} ticks, breeding true\n{}", outcome(&runs.iter().collect::<Vec<_>>()));
}

/// How often a contest is looked at.
const LOOKS: u64 = 3;
/// How many of both kinds there were at the start and at every look, and the births and deaths of each
/// per thousand ticks of a body's life.
type Contest = (Vec<[f64; 2]>, [[f64; 2]; 2]);

/// Twenty-four bodies of each of two kinds in one world that is new to both. They breed true. If both
/// draw from the same genomes, every genome comes once in each kind.
fn contest(pools: &[&[Genome]; 2], lacks: [Lack; 2], ticks: u64, seed: u64) -> Contest {
    let mut w = World::new(FRESH + seed, 0, Rules { floor: 0, mutation: 0.0, ceiling: 160, ..Rules::default() });
    for _ in 0..24 {
        let u = w.rng.f();
        for k in 0..2 {
            let a = w.spore(pools[k][(u * pools[k].len() as f64) as usize].clone());
            (a.lack, a.mark) = (lacks[k], k as u32);
        }
    }
    let count = |w: &World| {
        let second = w.agents.iter().filter(|a| a.mark == 1).count();
        [(w.agents.len() - second) as f64, second as f64]
    };
    let (mut out, mut lived, mut born) = (vec![count(&w)], [0.0; 2], [0.0; 2]);
    let mut newest = w.agents.iter().map(|a| a.id).max();
    for t in 1..=ticks {
        w.step();
        let n = count(&w);
        lived = [lived[0] + n[0], lived[1] + n[1]];
        w.agents.iter().filter(|a| Some(a.id) > newest).for_each(|a| born[a.mark as usize] += 1.0);
        newest = newest.max(w.agents.iter().map(|a| a.id).max());
        if t % (ticks / LOOKS) == 0 {
            out.push(n);
        }
    }
    let last = out[out.len() - 1];
    let rates = |k: usize| [born[k], out[0][k] + born[k] - last[k]].map(|x| 1000.0 * x / lived[k].max(1.0));
    let rates = [rates(0), rates(1)];
    (out, rates)
}

fn outcome(of: &[&Contest]) -> String {
    let at = |k: usize, kind: usize| mean(of.iter().map(|r| r.0[k][kind]));
    let counts: Vec<String> = (1..=LOOKS as usize).map(|k| format!("{:5.1} : {:5.1}", at(k, 0), at(k, 1))).collect();
    let shares: Vec<f64> = of.iter().map(|r| r.0[LOOKS as usize]).filter(|l| l[0] + l[1] > 0.0).map(|l| 100.0 * l[1] / (l[0] + l[1])).collect();
    let more = |f: fn(&[f64; 2]) -> f64| {
        let (m, se) = spread(&of.iter().map(|r| f(&r.1[0]) - f(&r.1[1])).collect::<Vec<_>>());
        format!("{m:+.2} ± {se:.2}")
    };
    let (m, se) = spread(&shares);
    format!(
        "{}   the second kind ends with {m:3.0} ± {se:2.0} % of a world\n  per 1000 ticks of life the first has {} births and {} deaths more: it grows faster by {}",
        counts.join("   "), more(|r| r[0]), more(|r| r[1]), more(|r| r[0] - r[1])
    )
}

/// Two lines of descent that evolved apart, in one world. `incurious`: the second line keeps to the
/// rule it evolved under, where nobody finds anything out for its own sake.
fn meet(ticks: u64, one: &str, other: &str, incurious: bool, worlds: u64) {
    let (one, other) = (genomes(one), genomes(other));
    let lacks = [Lack::Nothing, if incurious { Lack::Curiosity } else { Lack::Nothing }];
    let runs = parallel((0..worlds).collect(), |s| contest(&[&one, &other], lacks, ticks, s));
    println!("24 of each line in one world, {worlds} worlds, {ticks} ticks, breeding true\n{}", outcome(&runs.iter().collect::<Vec<_>>()));
}

/// How much curiosity is best? Strains that are alike but for that gene share a world.
fn tastes(ticks: u64, from: &str, worlds: u64) {
    const STRAINS: [f64; 6] = [0.01, 0.3, 1.0, 3.0, 10.0, 30.0];
    let pool = genomes(from);
    let runs = parallel((0..worlds).collect(), |s| {
        let mut w = World::new(FRESH + 500 + s, 0, Rules { floor: 0, mutation: 0.0, ceiling: 160, ..Rules::default() });
        for _ in 0..8 {
            let g = pool[w.rng.below(pool.len())].clone();
            for (k, x) in STRAINS.iter().enumerate() {
                let mut g = g.clone();
                // Nobody mates, so that a strain stays what it is.
                (g.t[CURIOSITY], g.t[MIXING]) = (*x, 0.0);
                w.spore(g).mark = k as u32;
            }
        }
        let mut lived = [0.0; 6];
        for _ in 0..ticks {
            w.step();
            w.agents.iter().for_each(|a| lived[a.mark as usize] += 1.0);
        }
        let n: [f64; 6] = std::array::from_fn(|k| w.agents.iter().filter(|a| a.mark as usize == k).count() as f64);
        let all = n.iter().sum::<f64>().max(1.0);
        std::array::from_fn::<_, 6, _>(|k| (100.0 * n[k] / all, 1000.0 * (n[k] - 8.0) / f64::max(lived[k], 1.0)))
    });
    println!("six strains, 8 of each in one world, from {from}, {worlds} worlds, {ticks} ticks, breeding true\ncuriosity   % of the living   births less deaths per 1000 ticks of life");
    for (k, x) in STRAINS.iter().enumerate() {
        let of = |f: fn(&(f64, f64)) -> f64| spread(&runs.iter().map(|r| f(&r[k])).collect::<Vec<_>>());
        let ((m, se), (g, sg)) = (of(|r| r.0), of(|r| r.1));
        println!("{x:9}   {m:6.1} ± {se:.1}      {g:+.2} ± {sg:.2}");
    }
}

/// The first cells, the evolved ones the page starts from, or some files of genomes, two dozen from
/// each so that a crowded world does not count for more.
fn genomes(from: &str) -> Vec<Genome> {
    match from {
        "first" => Genome::founders(),
        "ark" | "evolved" | "" => unpack(include_bytes!("../../assets/ark.bin")),
        files => files
            .split(',')
            .map(|f| unpack(&std::fs::read(f).expect("a file of genomes")))
            .flat_map(|all| (0..24).map(move |i| all[i * all.len() / 24].clone()))
            .collect(),
    }
}

/// What is there to gain from knowing more, and how much of it does curiosity get? The same forty
/// genomes three times in one world: curious, incurious, and told which of their grips is best. Nobody
/// breeds, and whoever dies is replaced by one of the same genome and kind, so chance has no say in
/// which genomes are compared. Who lives on light has nothing to open and is left in all the same.
fn worth(ticks: u64, from: &str) {
    const KINDS: [(&str, Lack); 3] = [("curious", Lack::Nothing), ("incurious", Lack::Curiosity), ("told the best grip", Lack::Told)];
    let pool = genomes(from);
    let worlds = 32u64;
    // For each kind: body-ticks, income, effort, energy, deaths, and for meals: how many, how far open,
    // how far open at best, and acts that owe more than half to curiosity.
    let runs = parallel((0..worlds).collect(), |s| {
        let mut w = World::new(FRESH + 800 + s, 0, Rules { floor: 0, breeding: false, mutation: 0.0, ceiling: 400, ..Rules::default() });
        let genes: Vec<Genome> = (0..40).map(|_| pool[w.rng.below(pool.len())].clone()).collect();
        let settle = |w: &mut World, mark: u32| {
            let a = w.spore(genes[mark as usize / 3].clone());
            (a.lack, a.mark) = (KINDS[mark as usize % 3].1, mark);
        };
        (0..120).for_each(|mark| settle(&mut w, mark));
        let mut sums = [[0.0f64; 9]; 3];
        for t in 0..ticks {
            // Births of the first spores do not count, and neither do they know anything yet.
            let counts = t >= ticks / 5;
            let before: BTreeMap<u32, (u32, f64, f64)> = w.agents.iter().map(|a| (a.id, (a.mark, food_under(&w, a), w.place.locks[w.place.coat(a.x, a.y)]))).collect();
            w.step();
            let mut gone = before.clone();
            for a in &w.agents {
                gone.remove(&a.id);
                let (act, sum, (_, food, lock)) = (a.act(), &mut sums[a.mark as usize % 3], before[&a.id]);
                if !counts {
                    continue;
                }
                for (k, x) in [1.0, 1e3 * a.fed / a.capacity(), act.effort(), a.fraction()].into_iter().enumerate() {
                    sum[k] += x;
                }
                sum[8] += (a.mind.whim > 0.5) as u8 as f64;
                if act.feed > 0.3 && act.go < 0.5 && food > 0.05 {
                    let feeds = || a.mind.genome.acts.iter().filter(|a| a.go < 0.5);
                    let most = feeds().map(|a| a.feed).fold(0.0, f64::max);
                    sum[5] += 1.0;
                    sum[6] += act.feed / most * if a.lack == Lack::Told { a.mind.genome.acts.iter().filter(|a| a.feed > 0.3).map(|a| opens(a.grip, lock)).fold(0.0, f64::max) } else { opens(act.grip, lock) };
                    sum[7] += feeds().map(|a| a.feed / most * opens(a.grip, lock)).fold(0.0, f64::max);
                }
            }
            for (_, (mark, ..)) in gone {
                sums[mark as usize % 3][4] += counts as u8 as f64;
                settle(&mut w, mark);
            }
        }
        sums
    });
    println!("40 genomes from {from}, three of each, {worlds} worlds, {ticks} ticks; against the incurious of the same world");
    for (k, (name, _)) in KINDS.iter().enumerate() {
        let total = |i: usize| runs.iter().map(|r| r[k][i]).sum::<f64>();
        let ahead = |i: usize, by: f64| {
            let (m, se) = spread(&runs.iter().map(|r| by * (r[k][i] / r[k][0] - r[1][i] / r[1][0])).collect::<Vec<_>>());
            format!("{:6.2} ({m:+5.2} ± {se:4.2})", by * total(i) / total(0))
        };
        println!(
            "{name:18}  energy {} %   income {} per 1000 ticks   effort {}   deaths {} per 1000 ticks   opened {:.3} of {:.3}   out of curiosity {:4.1} % of acts",
            ahead(3, 100.0), ahead(1, 1.0), ahead(2, 1.0), ahead(4, 1000.0), total(6) / total(5), total(7) / total(5), 100.0 * total(8) / total(0)
        );
    }
}

/// Food this gut can use, per patch of the ground a body lies on.
fn food_under(w: &World, a: &Agent) -> f64 {
    let of = |k: u32| (0..3).map(|f| a.organs.diet[f] * w.place.food[f][k as usize] as f64).sum::<f64>();
    a.ground.iter().map(|&k| of(k)).sum::<f64>() / a.ground.len().max(1) as f64
}

/// Do they learn to steer? The compass is the mean cosine between where a hungry agent on bare
/// ground moves and where the smell of food comes from: 0 is chance, 1 is straight at it.
fn compass(ticks: u64) {
    let conditions = ["active inference", "no curiosity", "random actions", "scripted forager"];
    let jobs: Vec<_> = (0..conditions.len()).flat_map(|c| (0..16u64).map(move |s| (c, s))).collect();
    let runs = parallel(jobs, |(c, s)| {
        let curiosity = if c == 1 { 0.0 } else { 1.0 };
        let mut w = World::new(FRESH + s, 12, Rules { breeding: false, floor: 0, curiosity, founders: vec![Genome::founder()], ..Rules::default() });
        for a in w.agents.iter_mut() {
            a.lack = if c == 2 { Lack::Choice } else { Lack::Nothing };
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
                let act = a.act();
                if act.go <= 0.0 {
                    continue;
                }
                let way = act.turn;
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
        let at: Vec<Obs> = (0..causes).map(|_| (0..11).map(|_| rng.f() * 2.0 - 1.0).collect()).collect();
        let mut m = Mind::new(Genome::founder());
        let t0 = Instant::now();
        for t in 0..20 * causes {
            let mut o = at[rng.below(causes)].clone();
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

/// Draw resting bodies: the founders at four sizes, then the ark's genomes, then founders after
/// two hundred generations of mutation without selection.
fn shapes(file: &str) {
    const SIDE: f64 = 26.0;
    let mut rng = Rng::new(1);
    let mut all: Vec<(Genome, usize)> = Genome::founders().into_iter().flat_map(|g| [6, 20, 60, 160].map(|n| (g.clone(), n))).collect();
    all.extend(unpack(include_bytes!("../../assets/ark.bin")).into_iter().step_by(3).map(|g| (g, 25)));
    all.extend((0..48).map(|i| {
        let from = Genome::founders()[i % 5].clone();
        ((0..200).fold(from, |g, _| g.bud(None, 1.0, &mut rng).genome), [15, 25, 40, 80][i % 4])
    }));
    let bodies = parallel(all, |(g, n)| Mind::cast(g, n));
    let across = 10;
    let mut svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='1500' viewBox='0 0 {} {}'><rect width='100%' height='100%' fill='#fff'/>", SIDE * across as f64, SIDE * bodies.len().div_ceil(across) as f64);
    for (i, m) in bodies.iter().enumerate() {
        let (cx, cy) = (SIDE * ((i % across) as f64 + 0.5), SIDE * ((i / across) as f64 + 0.5));
        let hue = 360.0 * m.genome.t[FLESH];
        for (l, w) in m.skeleton.lines.iter().zip(&m.skeleton.thick) {
            svg += &format!("<path d='M{:.2} {:.2}l{:.2} {:.2}' stroke='hsl({hue:.0} 50% 80%)' stroke-linecap='round' stroke-width='{:.2}'/>", cx + l[0] * m.genome.t[LOOSE], cy - l[1] * m.genome.t[LOOSE], l[2] * m.genome.t[LOOSE], -l[3] * m.genome.t[LOOSE], w[0].min(0.9) + 0.2);
        }
        for c in &m.cells {
            svg += &format!("<circle cx='{:.2}' cy='{:.2}' r='.3' fill='hsl({hue:.0} 60% 55%)'/>", cx + c.x, cy - c.y);
        }
        svg += &format!("<circle cx='{:.2}' cy='{cy:.2}' r='.3'/><text x='{:.1}' y='{:.1}' font-size='1.6'>{:.1} {:.2}</text>", cx + m.form.nose, cx - 12.0, cy + 12.0, m.form.reach, m.form.slip);
    }
    std::fs::write(file, svg + "</svg>").expect(file);
    println!("{} bodies in {file}", bodies.len());
}
