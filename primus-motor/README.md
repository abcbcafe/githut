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
cargo test --release                         # 35 tests, about 15 seconds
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
anything can evolve to smell or eat anything, including its neighbours. Skins differ in colour and
smell, but what bodies store has the same place on the wheel in all of them, close to detritus. On
screen it is the colour wheel.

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
| grazers (drop: 993) | -17 ± 30 | -1 ± 29 | -8 ± 23 | -22 ± 28 | -66 ± 24 | -61 ± 34 | -48 ± 27 |
| vent-dwellers (drop: 672) | +8 ± 28 | +29 ± 32 | -12 ± 23 | +21 ± 27 | -17 ± 27 | -14 ± 33 | -15 ± 30 |

Not much, then. Bells may do a little worse as grazers; the other differences are within two standard
errors. What a wide body gains in ground it loses in speed. That is why so many shapes can live side by
side, and it also means that most of the variety you see is not adaptation.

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
algae, and a finned dart with jaws that lives on other bodies. They know equally little. In earlier
versions life started only in the shallows, and no species came to live mainly on mats in runs of up to
60,000 ticks. Vents also used to open anywhere. Then the first closures killed off the vent-dwellers in
most worlds, because nobody could cross the empty deep to the next one.

One newborn in ten stays behind as a dormant spore, in a store with room for 96, and one spore hatches
every 150 ticks. A new spore takes the place of the one most like it.

## Does evolution do any work?

Four worlds ran for 50,000 ticks (56 of their days) from the five kinds of founder
(`lab evolve 50000`). They held 1 to 16 species of more than three members at a time, usually about 6.
The starting organisms of the page come from these runs.

- **Better, not just different.** 20 evolved and 20 founding spores, equally ignorant, were put into
  each of 16 worlds that none of their ancestors had seen, breeding true (`lab garden 3000`). After
  750 ticks there were 22 against 16, after 3,000 ticks 139 against 7.
- **Selection or drift?** Each world had a shadow population with the same births and deaths, dealt
  out at random. In all four worlds the living had a higher energy level they expect to have and were
  stricter about it, made new cells less readily, preferred warmer water, and had fewer enzymes, fewer
  spines and slimmer bodies than their shadow. That is 7 of 40 traits, where luck alone would give
  about 5. So most of this could be luck.

## How hunters came to evolve

Until this version no lineage lived by hunting, although one founder had jaws. Flesh was never more
than 4% of a world's diet. There were five obstacles:

1. **Hunters could not digest their prey.** The inside of a body was as varied as its skin. A scripted
   hunter landed 15 bites in 100 ticks, took 30 units of energy and could keep 0.4 of them. Now all
   bodies store the same thing.
2. **Hunters starved between meals.** Even a scripted hunter could not keep its numbers up. A starving
   body now burns up to half as much as a full one, as fasting
   [spiders](https://agris.fao.org/search/en/records/65df413263b8185d9cabb8c4) and
   [snakes](https://www.nature.com/news/2007/070813/full/news070813-8.html) do, and algae grow 1.5
   times faster. Together that took scripted hunters from 3.7 to 11.6 per world.
3. **They ate their own young, and could not tell what was in front of them.** Teeth now spare close
   relatives, as those of some [predatory nematodes](https://www.mpg.de/13290273/peptide-cannibalism)
   do, and a body at the mouth can be tasted.
4. **There was no way there.** Selection removed every bite: in the neutral shadow 18 to 52% of bodies
   could bite hard, among the living 0 to 8%. A bite is no use without a gut for flesh, and such a gut
   is no use without a bite. Now flesh lies close to detritus on the wheel, so scavengers have half a gut
   for it. Among 16 scavengers with their young, 12.1 ± 1.0 were alive after 1,200 ticks if they bit
   while they fed, against 4.9 ± 0.9 if they did not. With flesh further away it was 6.8 ± 0.7 against
   6.1 ± 0.7. That scavenging came first has also been proposed for real animals
   ([Gehling and Droser](https://astrobiology.nasa.gov/news/ediacaran-scavenging-as-a-prelude-to-predation/)).
5. **Nothing new could be tried.** Senses, enzymes and shoots could be invented, but actions could only
   be copied and lost. Now they can be invented too.

*With a hunter among the founders* they last. Second half of 50,000 ticks, four worlds per row. A hunter
is a body that got more than half of all its energy from flesh:

| | flesh in the diet, mean of the second half | highest at any time | three or more hunters alive |
|---|---|---|---|
| before | 0% | 4% | not counted |
| now | 11% | 41% | at 40% of checkpoints |
| now, four unused worlds | 13% | 28% | at 80% of checkpoints |

In one unused world a family of species lived on 45 to 69% flesh from tick 27,500 to tick 47,500.

*Without a hunter among the founders* (`lab evolve 60000 out 0 peaceful`) biting begins by itself, but
full hunters are rare. In eight worlds, the most that a species of five or more got from flesh was 4, 31,
5, 13, 3, 24, 40 and 13%. With flesh still far from detritus on the wheel it was 1 or 2%
within 30,000 ticks. These are scavengers that bite whoever comes near. Single bodies lived mainly on
flesh, never more than three at a time. One line did go all the way. That was in an earlier run of four
worlds, with slightly poorer light and vents (a gain of 0.076 instead of 0.08, a growth of 0.0035
instead of 0.0044):

| tick | flesh | detritus | algae | light | hardest bite | jaws |
|---|---|---|---|---|---|---|
| 39,000 | 13% | 56% | 14% | 16% | 0.5 | 0.32 |
| 45,000 | 19% | 62% | 8% | 11% | 0.8 | 0.40 |
| 48,000 | 25% | 63% | 4% | 8% | 1.0 | 0.32 |
| 51,000 | 35% | 55% | 0% | 10% | 0.8 | 0.21 |
| 60,000 | 51% | 27% | 1% | 21% | 1.0 | 0.47 |

Each row is a species of 8 to 24 bodies, descended from the row above. The founders bit at 0 and had
jaws of 0.1.

What did not work: stronger bites, eating the whole carcass and a common smell of flesh made little
difference. Making flesh a little digestible for every gut did not make grazers hunt either. With food
under the body, biting cost them more than it brought in (4.7 of 16 left without a bite, 2.6 with one).

What to hold against it:

- Most hunters are not pure. Many lineages settle at 40 to 55% flesh and take the rest as detritus,
  some of it probably what they left of their prey.
- Hunters are few and come and go. A rule of thumb in ecology is that about a tenth of the energy at
  [one level reaches the next](https://education.nationalgeographic.org/resource/energy-flow-and-10-percent-rule/),
  so they could hardly be much more than that.
- They make life more violent. 42 to 64% of deaths in the eight worlds followed a bite, against 10 to 25%
  before.
- One of the four worlds never recovered from a crash. It held 20 to 35 organisms for the last 12,500
  ticks.

## Keeping several ways of life

Two earlier sets of rules each ended with one food feeding most of the world. The diet over the second
half of 50,000 ticks, mean of four worlds:

| | algae | detritus | mats | light | flesh |
|---|---|---|---|---|---|
| first rules | 31% | 25% | 6% | 37% | 1% |
| second rules | 16% | 4% | 67% | 11% | 1% |
| third rules, before hunters | 49% | 19% | 15% | 17% | 0% |
| present rules | 20% | 27% | 27% | 16% | 11% |
| present rules, four other worlds 48% | 21% | 8% | 10% | 13% |

The last row matters most. I chose the present rules by looking at the same four worlds as in the row
above it, but not at the other four. With hunters came faster algae, and at first light and the vents
fell behind (6% and 9%). Mats grow a quarter faster than under the third rules for that reason.

What was wrong:

- **Scraps were worth too much.** What a gut could not use came back as detritus at full value. The
  same meal could be eaten over and over, and a bad gut cost nothing. When evolved kinds from several
  worlds met, detritus made up 65% of all meals. A quarter of the scraps is lost now.
- **Light had almost no limit.** It needs more fertiliser now, so light-eaters compete with each other.
- **What died out stayed out.** The store of spores was overwritten at random, by whoever was common.
  In one world mats stood uneaten for 22,500 ticks. Now a new spore replaces the one most like it, and
  the store starts with equal numbers of every kind. Ecologists discuss seed banks as one way for species
  to outlast bad times ([phytoplankton](https://arxiv.org/abs/2103.11637)), and evolutionary
  algorithms keep their variety by the same kind of replacement, called crowding
  ([review](https://arxiv.org/abs/1508.05342)).
- **The vents were too rich.** They could yield as much as all the open water. Their yield is halved.

The last two only work together. With the full store alone vent-dwellers still climbed, to 33 to 60%
after 30,000 ticks. With poorer vents alone the vents emptied in all four worlds.

What is still lopsided: these are means, and single worlds differ a lot. In the four unused worlds algae fed about half
of life again and the vents only 8%. In one of the tuned worlds mats made up 60% of the diet.
Populations still boom and crash.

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
circle in 3 to 4% of all windows and no common species does so a third of the time.

## Is growth really unlimited?

There is no maximum number of cells, levels or genes in the code. What that means in practice:

*The mind has no ceiling I could find.* Fed a stream with a known number of causes, it finds about as
many cells as there are causes (`lab ceiling`):

| distinct causes | 10 | 30 | 100 | 300 | 1000 | 3000 |
|---|---|---|---|---|---|---|
| cells | 10 | 30 | 100 | 300 | 1024 | 3026 |

*In the simulated world growth slows but does not stop.* Four agents that cannot starve went from 8-18
cells at tick 250 to 120-183 at tick 16,000 and 268-333 at tick 32,000 (`lab growth 32000`). Their
free energy fell from 22-24 nats per tick to 17-20 at tick 8,000 and was 18-19 at the end. Three ended
with two levels and one with three.

*Mortal bodies are limited by food.* The largest at any checkpoint of the long runs had 296 cells, and
the median in a world was between 8 and 46. Beyond that, the limits are your computer's memory and time: a tick
costs time in proportion to the number of organisms and, less steeply, of cells.

## Does the theory do any work?

Each row removes one part. 16 spores that cannot breed, 32 worlds, 1,500 ticks. The loss is measured
world by world against the first row (`lab controls 1500`, and `lab controls 1500 evolved`):

| | founders: mean lifetime | loss | evolved: mean lifetime | loss |
|---|---|---|---|---|
| active inference | 993 ± 23 | | 938 ± 23 | |
| no curiosity | 861 ± 24 | 132 ± 22 | 937 ± 16 | 1 ± 26 |
| no growth | 720 ± 22 | 273 ± 25 | 885 ± 20 | 53 ± 28 |
| random actions | 652 ± 25 | 341 ± 20 | 712 ± 25 | 226 ± 28 |

With breeding and competition in one world, 12 against 12, random actors were down to 1 per world by
tick 2,500, when inferring agents averaged 85 (`lab rivals 2500`).

What to hold against these numbers:

- **Thinking is worth less to evolved kinds than before hunters came.** Choosing actions by inference
  still gives them 226 of 938 ticks. But curiosity now gives them nothing measurable, where it was
  worth 66 ± 23 ticks under the third rules, and growth 53 instead of 306. Food is richer now and
  starving takes longer, so there is less to gain from knowing more. The first cells still profit
  from all three.
- **Curiosity can hurt.** In a bare corridor with 150 steps of energy it helps when food is near (158 of
  160 survive against 130 without) and hurts when it is far (4 against 11): it also pays for learning
  things that do not feed you (`lab corridor`).
- **Founders are poor navigators.** Hungry and on bare ground, they do not steer towards the smell of
  food better than chance would. A ten-line scripted forager with the same senses survives in 188 of
  192 cases, against 74 (`lab compass 1500`).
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
- A mind has no sense that tells kin from prey. It only finds that some bodies do not taste of
  anything and cannot be bitten.
- What a hunter leaves of its prey counts as detritus, also when it eats that itself.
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
