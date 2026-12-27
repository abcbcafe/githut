# Primus motor

An artificial life simulator in which the only thing that moves anything is free energy. Organisms
perceive, learn, grow, act and die on a plate of algae. None of them has a reward, a fitness score
or a behaviour script. Each one carries a generative model of its sensations and keeps the free
energy of that model low. Its one innate preference is to find itself well fed.

**The body is the mind.** Every cell you see is one hidden state of the organism's model, a situation
it has learned to tell apart. Zoom into a body and you are looking at the model itself: what each
cell expects to sense, which one it believes in now, and what it expects next.

## Run it

`dist/index.html` is the built page. It is one file and works offline (only the font is fetched).

To build it yourself on Arch:

```sh
sudo pacman -S --needed rustup && rustup default stable
./build.sh                                   # writes dist/index.html
cargo test --release                         # 12 tests, a few seconds
cargo run --release --bin lab -- controls 1500
```

The Rust crate has no dependencies. `lab` also runs `ecology`, `growth`, `rivals`, `compass`,
`corridor` and `ceiling`.

## Data flow, from the screen backwards

| What is needed | Comes from | File |
|---|---|---|
| Pixels | instanced discs and an algae shader, from flat `f32` buffers | `web/app.js` |
| Buffers | positions, beliefs, values and expectations, copied out once per frame | `src/web.rs` |
| Positions in the body | a soft-body layout: cells sit near the states they expect to follow them | `src/body.rs` |
| Beliefs | the posterior over hidden states, given sensation and last action | `src/mind.rs` |
| Hidden states | grown, divided and fused by comparing model evidence | `src/mind.rs` |
| Slower contexts | the same kind of model again, reading states instead of sensations | `src/context.rs` |
| Actions | drawn from a softmax over negative expected free energy | `src/plan.rs` |
| Sensations and energy | a world that knows physics and nothing about minds | `src/world.rs` |

One tick, forwards: `world` senses → `perceive` (infer, maybe grow, learn) → `divide` → `reduce` →
`act` → `world` moves, feeds, burns energy.

## The model

It is an infinite hidden Markov model with actions. There are nine continuous sensors (food
underfoot, smell of food in three channels, nearest body in three, light, change in own energy) and
six actions (rest, forward, left, right, feed, dash).

**Perception.** `F = complexity - accuracy`. At the optimum this equals `-ln p(o)`, which is what the
panel plots.

**Growth.** Four moves, each accepted only if it lowers free energy:

- *Budding.* "A state I do not have yet" always competes with the known ones. When it is the best
  explanation of a sensation, it becomes a cell.
- *Division.* Each cell keeps two provisional halves. When two causes explain its history better
  than one, it divides.
- *Fusion.* When one cause explains two cells, they merge.
- *Depth.* Above the top level a candidate level always listens. It joins the body when it has
  earned 6 nats of evidence and is dropped when it loses its keep. Then the next candidate starts.

**Action.** `G = risk - salience - novelty + G of the future`: stay near the preferred energy, look
where a look would settle where you are, try what would teach you something. All in nats, with no
weights between the terms.

**Heredity.** A well-fed body buds off a child with a small, softened copy of its best-supported
beliefs and slightly mutated priors. Selection does the rest.

## Is growth really unlimited?

There is no maximum number of cells or levels in the code. What that means in practice:

*The mind has no ceiling I could find.* Fed a stream with a known number of causes, it finds
about as many cells as there are causes (`lab ceiling`):

| distinct causes | 10 | 30 | 100 | 300 | 1000 | 3000 |
|---|---|---|---|---|---|---|
| cells | 10 | 30 | 100 | 303 | 1030 | 3009 |

*In the simulated world growth slows but does not stop.* Four agents that cannot starve went from
about 10 cells at tick 250 to 254–325 at tick 32,000, still rising (`lab growth 32000`). Their free
energy fell from about 24 to 21 nats per tick in the first 4,000 ticks and then stayed flat, so later
growth bought little. All four settled at two levels, with a third appearing only briefly. This world
does not contain much that deserves more depth.

*Mortal bodies are limited by food.* In the ordinary ecology the largest reach about 140 cells.
Beyond that, the limits are your computer's memory and time: a tick costs time in proportion to the
number of cells.

## Does the theory do any work?

Each row removes one part. 16 founders that cannot breed, 16 worlds, 1,500 ticks (`lab controls 1500`):

| | mean lifetime (ticks, ± s.e.) | alive at the end, of 16 |
|---|---|---|
| active inference | 1005 ± 40 | 8.6 |
| no curiosity | 722 ± 33 | 5.1 |
| no growth | 666 ± 36 | 1.5 |
| random actions | 480 ± 26 | 1.1 |

With breeding and competition in one world, 12 against 12, random actors were extinct in all 16
worlds by tick 2,500, and inferring agents averaged 66 (`lab rivals 2500`).

What to hold against these numbers:

- **The world was tuned.** In early versions random actors outlived the inferring ones, because food
  was so plentiful that thinking was not worth its cost. I made the world harsher until acting at
  random stopped being enough, and adjusted the founders' priors. The controls, rivals and compass
  runs use worlds 10,000 and up, which were not used for tuning.
- **They are mediocre foragers.** A ten-line scripted forager with the same senses survives in 192
  of 192 cases, against 102 for active inference (`lab compass 1500`).
- **Curiosity is not always worth it.** With food at the end of a corridor and 150 steps of energy,
  it helps when the corridor is short (158 of 160 survive against 139 without) and makes no clear
  difference at 9 or 12 places. At 16 it hurts (2 against 11): information gain also pays for
  learning things that do not feed you (`lab corridor`).

## Approximations

- Planning treats future states as known after the first step. It plans over cells and a grid of
  energy levels, plus short "turn, then walk" policies rolled out with a learned linear model.
- Only some cells have their plans refreshed on each tick, so that large minds stay affordable.
- Salience is a lower bound on the mutual information, not the exact value.
- Belief keeps the six most probable states.
- Evidence for division and fusion treats all possible successors as equally likely beforehand.
- The free-energy principle inspires this design; it does not dictate it. Where expected free energy
  comes from, and which of its formulations is the right one, is still argued about (Millidge et al.
  and Champion et al. below).

## Reading the Rust

If you come from Java or Python, this order works: `math.rs` (plain structs and functions) →
`forward.rs` (one small learner with its test) → `world.rs` (`step` and `think` are the main loop) →
`mind.rs` (`perceive`, then `divide` and `reduce`) → `plan.rs` → `context.rs`.

Cells refer to each other by index into a `Vec`, not by reference. That is the usual Rust answer to
graphs: the vector owns everything, and there are no lifetimes to argue with. The price is that
indices must be fixed up when a cell is removed, which is what most of `fuse` does.

## Sources

- Friston, Da Costa, Hafner, Hesp, Parr, [Sophisticated Inference](https://arxiv.org/abs/2006.04120) (2021)
- Da Costa et al., [Active inference on discrete state-spaces: a synthesis](https://arxiv.org/pdf/2001.07203)
- Friston et al., [From pixels to planning: scale-free active inference](https://arxiv.org/abs/2407.20292)
- Friston et al., [A variational synthesis of evolutionary and developmental dynamics](https://doi.org/10.3390/e25070964)
- Smith, Schwartenbeck, Parr, Friston, [An active inference approach to modeling structure learning](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC7250191/) (2020). Their models start with a fixed pool of spare states; here there is no pool.
- Beal, Ghahramani, Rasmussen, [The Infinite Hidden Markov Model](https://papers.nips.cc/paper/1956-the-infinite-hidden-markov-model)
- Doshi-Velez, [The Infinite Partially Observable Markov Decision Process](https://papers.nips.cc/paper_files/paper/2009/file/ebd9629fc3ae5e9f6611e2ee05a31cef-Paper.pdf) (2009)
- Kolchinsky, Tracey, [Estimating Mixture Entropy with Pairwise Distances](https://arxiv.org/pdf/1706.02419)
- Millidge, Tschantz, Buckley, [Whence the Expected Free Energy?](https://arxiv.org/abs/2004.08128) (2021)
- Champion, Bowman, Marković, Grześ, [Reframing the Expected Free Energy: Four Formulations and a Unification](https://arxiv.org/abs/2402.14460)
