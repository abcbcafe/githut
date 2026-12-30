# Primus motor

An artificial life simulator in which the only thing that moves anything is free energy. Organisms
perceive, learn, grow, act, breed and die among algae, reefs, currents and warm vents. None of them
has a reward, a fitness score or a behaviour script. Each one carries a generative model of its
sensations and keeps the free energy of that model low. Its one innate preference is to find itself
well fed.

**The body is the mind.** Every cell you see is one hidden state of the organism's model, a situation
it has learned to tell apart. Zoom into a body and you are looking at the model itself: what each
cell expects to sense, which one it believes in now, and what it expects next.

**The shape is the genome.** Genes decide how the body is laid out, which senses and actions there
are, what the gut digests and what the body is made of. They never say what to do. Everything drawn
on the outside of a body (limbs, stripes, stalks, eyespots, jaws, spines, armour, feet, green
granules, the colour of the mouth) is a gene, except the tail and the cilia: slim bodies are drawn
with a tail, wide ones with cilia.

## Run it

`dist/index.html` is the built page. It is one file and works offline (only the font is fetched).

To build it yourself on Arch:

```sh
sudo pacman -S --needed rustup && rustup default stable
./build.sh                                   # writes dist/index.html
cargo test --release                         # 32 tests, about 15 seconds
cargo run --release --bin lab -- controls 1500
```

The Rust crate has no dependencies. `lab` runs every experiment quoted below: `ecology`, `evolve`,
`drift`, `garden`, `bodies`, `growth`, `controls`, `rivals`, `compass`, `corridor`, `ceiling`,
`motion` and `balance`. The table on spinning is the exception: it comes from a one-off program.
`lab shapes target/shapes.svg` draws what the founders and random mutants grow into. `lab ark` packs
what `lab evolve` left behind into `assets/ark.bin`.

The page can start in three ways: from those evolved genomes with body plans drawn at random (the
default, for the widest range of shapes), from the evolved genomes as they are, or from the first
cells.

## Data flow, from the screen backwards

| What is needed | Comes from | File |
|---|---|---|
| Pixels | instanced discs for bodies, one shader for the terrain | `web/app.js` |
| Buffers | positions, beliefs, genes, species and terrain, copied out once per frame | `src/web.rs` |
| Positions in the body | a skeleton grown from the genes, and cells that settle along it | `src/body.rs` |
| Beliefs | the posterior over hidden states, given sensation and last action | `src/mind.rs` |
| Hidden states | grown, divided and fused by comparing model evidence | `src/mind.rs` |
| Slower contexts | the same kind of model again, reading states instead of sensations | `src/context.rs` |
| Actions | drawn from a softmax over negative expected free energy | `src/plan.rs` |
| Which sensations and actions there are | a genome: four lists of genes and twenty-six numbers | `src/genome.rs` |
| Sensations and energy | bodies, metabolism, heredity and species; nothing about minds | `src/world.rs` |
| What there is to sense and eat | light, currents, rock, vents, scents and three foods | `src/place.rs` |

One tick, forwards: `world` senses → `perceive` (infer, maybe grow, learn) → `divide` → `reduce` →
`act` → `world` moves, feeds, burns energy.

## The model

It is an infinite hidden Markov model with actions. The first cells have nine continuous sensors and
six actions; their descendants have whatever their genes say.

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

**Heredity.** A well-fed body buds off children, each with a small, softened copy of its
best-supported beliefs and a mutated genome. When a child has a sense or an action its mother lacked,
the inherited beliefs are carried across: known channels keep what was learned, new ones start blank.

## The space evolution searches

A genome has no fixed length. It holds four lists whose genes can be copied, lost, invented, and
exchanged between related bodies that are close together:

- **Senses.** Twelve kinds (taste, slope and strength of a scent, nearest body, its size, light,
  warmth, current, rock, pain, gut, an inner clock), each with its own tuning, angle, reach and
  acuity. Every sense costs energy.
- **Actions.** Any mixture of moving, turning, feeding and biting. What an action is good for is not
  written anywhere; each mind has to find out. One gene for a turn gives a turn to either side.
- **Enzymes.** Each digests what lies near it on a chemistry wheel. Narrow ones do it better, and all
  share one gut.

- **Shoots.** Each is one order of branching in the body plan: how many arms, how long, how thick, at
  what angle, how curled. The first grows from the middle. One arm makes a drop, a rod, a worm, a
  crescent, a ring or a spiral, depending on thickness and curl. Two are mirror images and make a
  boomerang or a bell. More make a star or a pinwheel. The next shoot grows in pairs on every copy of
  the one before, so copying one gene turns a star into a feathered star.

Twenty-six single numbers cover the rest: flesh, leaves, armour, spines, jaws, a hold on the ground,
the space between cells, preferred warmth, when and how to breed, how far to throw the young or
whether to keep them attached, how much of the mind to pass on, how much to mix and mutate, the
priors of the mind (how readily it grows, how hungry it expects to be, how decisive it is), and two
for stripes, which nothing in the world responds to.

The wheel ties it together. Foods, flesh, scents, receptors and enzymes all have a place on it, so
anything can evolve to smell or eat anything, including its neighbours. On screen it is the colour
wheel.

## What a shape does

The skeleton is scaled until there is room for just the cells the mind has, so the same plan holds
from ten cells to a thousand; finer branches appear once there are cells enough. Limbs may be thinner
than a cell and reach further than the cells do. The cells spread along them, and neighbours in the
mind tend to become neighbours in the flesh.

The world knows nothing of plans, only of the body that results:

- It eats from, shades and smells of the ground it actually covers. Spread bodies cover more.
- Width across the direction of travel slows it down and slows its turning. Slim bodies bend.
- The mouth is at the front. A bite can land on any part of a body, so spread ones are easier prey.
- Bodies push each other where they really touch, so a small one can sit inside a ring. A worm of 40
  cells gets through a gap three wide that stops a star of 40.
- A body that holds on to the ground is neither carried off nor pushed around, but hardly travels or turns.
- Young that stay attached share energy with their mother, in both directions.

How much is it worth? The same creatures, alike in every gene but those for shape, in the same 32
worlds, without breeding (`lab bodies 1500`). Lifetimes in ticks, compared with a drop:

| | worm | ring | spiral | pinwheel | bell | star | feathered star |
|---|---|---|---|---|---|---|---|
| grazers (drop: 788) | -8 ± 31 | +20 ± 30 | +6 ± 31 | +36 ± 37 | -50 ± 32 | -13 ± 31 | +29 ± 28 |
| vent-dwellers (drop: 450) | +25 ± 23 | +46 ± 21 | +32 ± 23 | -8 ± 22 | -7 ± 19 | +34 ± 16 | +31 ± 18 |

Not much, then. The two largest differences are about two standard errors, and among fourteen
comparisons one of that size is to be expected by luck. What a wide body gains in ground it loses in
speed. That is why so many shapes can live side by side, and it also means that most of the variety
you see is not adaptation.

Two earlier versions were less even. Drag had an upper limit, and evolution grew bodies wide enough
to be past it, where more width was free. And long bodies turned like rigid rods, which made the worm
the worst shape everywhere.

## The world it searches in

A torus of 288 by 192. Algae grow from algae, in shallow water, by daylight that sweeps around once a
day and favours north and south in turn. Mats grow around vents in the dark deep, in water too warm
for most. A vent fades after 12 to 30 days, while its successor opens beside it. Detritus is what the
dead and the wasteful leave behind; a quarter of what a gut cannot use is lost on the way. The current
carries it and it settles where the water is slow.
Leaves live on light but need detritus as fertiliser, and shade each other. Reefs stop bodies, scent
and current, and small bodies fit through gaps that large ones do not.

Life starts five times: a drop that grazes in the shallows, a worm that lives on mats at the vents, a
star that holds on to the ground and lives on light and algae, a loose bell that eats detritus and
algae, and a finned dart with jaws, whose gut takes algae and the green flesh of the stars. They know
equally little. In earlier versions life started only in the shallows, and no species came to live mainly on
mats in runs of up to 60,000 ticks. Vents also used to open anywhere. Then the first closures killed
off the vent-dwellers in most worlds, because nobody could cross the empty deep to the next one.

One newborn in ten stays behind as a dormant spore, in a store with room for 96, and one spore hatches
every 150 ticks. A new spore takes the place of the one most like it.

## Does evolution do any work?

Four worlds ran for 50,000 ticks (56 of their days) from the five kinds of founder
(`lab evolve 50000`). They mostly held 3 to 6 species of more than three members at a time, at most 9.
The starting organisms of the page come from these runs.

- **Different ways of life.** At the end two worlds had vent-dwellers that got 96% or more of their
  energy from mats, beside grazers; one of them also had scavengers. The third belonged to one lineage
  that ate detritus and algae. In the fourth, small groups of light-eaters and of scavengers had just
  come through a crash from 205 organisms to 21.
- **Better, not just different.** 20 evolved and 20 founding spores, equally ignorant, were put into
  each of 16 worlds that none of their ancestors had seen, breeding true (`lab garden 3000`). After
  750 ticks there were 56 against 14, after 3,000 ticks 89 against 5.
- **Selection or drift?** Each world had a shadow population with the same births and deaths, dealt
  out at random. In all four worlds the living had shorter pauses between broods, a lower mutation rate, a
  higher energy level they expect to have, a narrower range of comfortable warmth, fewer enzymes, a
  better gut for algae and a worse one for mats, and slimmer bodies than their shadow. That is 8 of 39
  traits, where luck alone would give about 5.
- **What did not evolve.** Flesh was never more than 4% of a world's diet at any checkpoint, although
  one founder has jaws and a gut for flesh from the start. 10 to 25% of deaths involve a bite, but no
  lineage lives by hunting.

## Keeping several ways of life

Two earlier sets of rules each ended with one food feeding most of the world. The diet over the second
half of 50,000 ticks, mean of four worlds:

| | algae | detritus | mats | light |
|---|---|---|---|---|
| first rules | 31% | 25% | 6% | 37% |
| second rules | 16% | 4% | 67% | 11% |
| present rules | 49% | 19% | 15% | 17% |
| present rules, four other worlds | 48% | 12% | 19% | 21% |

The last row matters most. I chose the present rules by looking at the first 30,000 ticks of the same
four worlds as in the row above it, but not at the other four.

What was wrong:

- **Scraps were worth too much.** What a gut could not use came back as detritus at full value. The
  same meal could be eaten over and over, and a bad gut cost nothing. When evolved kinds from several
  worlds met, detritus made up 65% of all meals. A quarter of the scraps is lost now.
- **Light had almost no limit.** It pays more now but needs more fertiliser, so light-eaters compete
  with each other.
- **What died out stayed out.** The store of spores was overwritten at random, by whoever was common.
  In one world mats stood uneaten for 22,500 ticks. Now a new spore replaces the one most like it, and
  the store starts with equal numbers of every kind. Ecologists discuss seed banks as one way for species
  to outlast bad times ([phytoplankton](https://arxiv.org/abs/2103.11637)), and evolutionary
  algorithms keep their variety by the same kind of replacement, called crowding
  ([review](https://arxiv.org/abs/1508.05342)).
- **The vents were too rich.** They could yield as much as all the open water. Their yield is halved.

The last two only work together. With the full store alone vent-dwellers still climbed, to 33 to 60%
after 30,000 ticks. With poorer vents alone the vents emptied in all four worlds.

What is still lopsided:

- Algae feed about half of life, and up to 79% at single checkpoints.
- The vents are fragile. Of the eight worlds three had vent specialists at the end. In one the mats
  hardly fed anybody through the whole second half.
- There are fewer organisms: 67 instead of 96 in the short test below, because there is less to eat.
- Populations still boom and crash.

`lab balance` is the short test: evolved kinds from several worlds meet for 8,000 ticks. It is quick,
but it misled me. It rated the second rules best, and in the long run those did worst.

## Why everything used to spin

In an earlier version most species ended up turning in place. A user noticed; none of my measurements
had looked at movement. Below, a body circles if it made a full turn or more within 60 ticks and ended
up less than twice its own reach from where it began. No breeding, 16 worlds each:

| share of time spent circling | before the fix | after it |
|---|---|---|
| founders | 1.8% | 1.0% |
| evolved | 13.2% | 1.2% |
| evolved, random actions | 15.6% | 0.3% |
| neutral shadow of the evolved | 19.6% | 0.3% |
| evolved, with the founders' actions | 1.2% | 0.5% |

So it was neither chosen nor useful. Populations without any selection did it just as much, and minds
had no part in it. Mutation nudged the turn of every action a little, and nothing pushed back. After
many generations feeding and walking had a built-in curve, often with no mirror image to correct it.

Now a gene for a turn is expressed to either side, and an action without a turn stays exactly straight.
Turning has become worth something: without the actions that turn on the spot, evolved bodies live
68 ± 23 ticks less (611 with them), where before the difference was within the noise. Two more changes
came with it. A hold on the ground now works against turning as well as travelling. That cost the
rooted stars their fresh fertiliser, so light is worth more and they breed when smaller.

My first explanation was that long arms worked like windmills, bringing in more ground than travelling
does. Counted over more than about ten ticks they do not, and the change to the physics that followed
from it is gone. `lab motion` keeps an eye on it now: with breeding, over 3,000 ticks, evolved bodies
circle in about 2% of all windows and no common species does so a third of the time.

## Is growth really unlimited?

There is no maximum number of cells, levels or genes in the code. What that means in practice:

*The mind has no ceiling I could find.* Fed a stream with a known number of causes, it finds about as
many cells as there are causes (`lab ceiling`):

| distinct causes | 10 | 30 | 100 | 300 | 1000 | 3000 |
|---|---|---|---|---|---|---|
| cells | 10 | 30 | 100 | 300 | 1024 | 3026 |

*In the simulated world growth slows but does not stop.* Four agents that cannot starve went from 4-15
cells at tick 250 to 181-228 at tick 16,000 and 209-377 at tick 32,000 (`lab growth 32000`). Their
free energy fell from 22-24 nats per tick to 17-18 and stayed there. Two ended with three levels, one
with two and one with a single level.

*Mortal bodies are limited by food.* The largest at any checkpoint of the long runs had 208 cells, and
the median in a world was between 11 and 47. Beyond that, the limits are your computer's memory and time: a tick
costs time in proportion to the number of organisms and, less steeply, of cells.

## Does the theory do any work?

Each row removes one part. 16 spores that cannot breed, 32 worlds, 1,500 ticks. The loss is measured
world by world against the first row (`lab controls 1500`, and `lab controls 1500 evolved`):

| | founders: mean lifetime | loss | evolved: mean lifetime | loss |
|---|---|---|---|---|
| active inference | 788 ± 25 | | 879 ± 27 | |
| no curiosity | 686 ± 28 | 102 ± 30 | 812 ± 26 | 66 ± 23 |
| no growth | 442 ± 16 | 346 ± 29 | 572 ± 25 | 306 ± 24 |
| random actions | 363 ± 19 | 425 ± 24 | 490 ± 22 | 389 ± 25 |

With breeding and competition in one world, 12 against 12, random actors were down to 0.3 per world by
tick 1,250 and gone at tick 2,500, when inferring agents averaged 40 (`lab rivals 2500`).

What to hold against these numbers:

- **Curiosity pays, but not everywhere.** It is worth 102 of 788 ticks to the first cells and 66 of 879
  to evolved spores. Under the previous rules, where scraps were worth more and light was easier to
  live on, evolved spores gained nothing measurable from it. In a bare corridor with 150 steps of energy
  it helps when food is near (158 of 160 survive against 130 without) and hurts when it is far (4
  against 11): it also pays for learning things that do not feed you (`lab corridor`).
- **Evolution replaces a little of the thinking.** Random actions cost evolved spores 44% of their
  lives, and the first cells 54%.
- **Founders are poor navigators.** Hungry and on bare ground, they do not steer towards the smell of
  food better than chance would. A ten-line scripted forager with the same senses survives in 184 of
  192 cases, against 51 (`lab compass 1500`).
- **The world was tuned.** I changed food, vents, costs and the number of niches until thinking paid
  and more than one way of life lasted. Tuning used worlds 0 to 999, the same ones `evolve` starts
  from, and for the balance of foods worlds 10,500 to 10,507. Garden, controls, rivals and compass use
  other worlds from 10,000 up, which were not used for tuning.

## Approximations and choices

- Planning treats future states as known after the first step. It plans over cells and a grid of
  energy levels, plus short "turn, then walk" policies rolled out with a learned linear model.
- Only some cells have their plans refreshed on each tick, so that large minds stay affordable.
- Salience is a lower bound on the mutual information, not the exact value.
- Belief keeps the six most probable states.
- A "species" is a cluster: a genome belongs to the first type specimen within a fixed distance.
  Mixing of genes stops at the same distance.
- Births stop at 240 organisms, and in the page at as many as the machine can carry (80 at least).
  Dormant spores hatch when fewer than 20 are left, and one hatches every 150 ticks in any case.
- Bodies are stiff as far as the world is concerned. The swimming waves and the beating bells are
  only drawn.
- Rock pushes back at the cells, not at bare limbs, and pushes from two sides cancel. So the arms of a
  large star can overlap a thin reef.
- A skeleton stops branching at 240 straight pieces, for the computer's sake.
- Other bodies are sensed as if they were round.
- Evidence for division and fusion treats all possible successors as equally likely beforehand.
- The free-energy principle inspires this design; it does not dictate it. Where expected free energy
  comes from, and which of its formulations is the right one, is still argued about (Millidge et al.
  and Champion et al. below).

## Reading the Rust

If you come from Java or Python, this order works: `math.rs` (plain structs and functions) →
`forward.rs` (one small learner with its test) → `genome.rs` (enums, structs, iterators) →
`body.rs` (geometry, closures) → `world.rs` (`step` and `think` are the main loop) →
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
