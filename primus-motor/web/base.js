/* The page. Data flows one way:
   wasm step -> pm_snapshot -> flat f32 buffers -> puppets that move (life.js) -> light on water (paint.js), and
   pm_inspect -> the panel and the drawing inside one body (app.js).
   The strides are the contract with src/web.rs. build.sh puts the parts together in one block. */
const W = 288, H = 192, DAY = 900, AGENT = 51, LIMB = 6, CELL = 10, KIN = 20, EXTRA = 7;
const TICKS_PER_SECOND = 8, INSIDE = 45, NEAREST = 190;
const A = {id: 0, x: 1, y: 2, h: 3, px: 4, py: 5, ph: 6, r: 7, hue: 8, energy: 9, size: 10, depth: 11, F: 12,
  action: 13, from: 14, count: 15, flags: 16, gen: 17, kind: 18, age: 19, now: 20, parent: 21, states: 22,
  leaf: 23, shell: 24, spine: 25, bite: 26, mouth: 27, go: 28, organ: 29, organs: 30, young: 31,
  reach: 32, width: 33, root: 34, loose: 35, bands: 36, dye: 37, tie: 38, slot: 39, arms: 40, limb: 41, limbs: 42,
  feeding: 43, biting: 44, meals: 45, whim: 50};
/* Senses by number, as in src/genome.rs. */
const TASTE = 0, SCENT = 1, WHIFF = 2, BODY = 3, BULK = 4, LIGHT = 5, GUT = 6, WARM = 7, FLOW = 8, WALL = 9, PAIN = 10, CLOCK = 11, COAT = 12;
/* Kinds of ground, and where among the world statistics the grips that open their food begin. */
const COATS = 6, LOCKS = 14, CURIOUS = 20, KIND_OF_GROUND = 'ABCDEF';
/* Single-number genes: name, size of ten mutations, and how they vary (1 by a factor, 0 by an amount). */
const TRAITS = [['colour', .15, 0], ['leaf', .4, 0], ['shell', .4, 0], ['spines', .4, 0], ['jaw', .4, 0], ['preferred warmth', .3, 0], ['hardiness', .8, 1],
  ['cells before breeding', .8, 1], ['young at a time', 1, 1], ['energy per child', .6, 1], ['beliefs passed on', 1, 1], ['ticks between broods', 1, 1],
  ['gene mixing', .5, 0], ['mutation rate', 1, 1], ['openness to new sequels', 1, 1], ['readiness to grow', 1.5, 1], ['expected energy', .2, 1],
  ['tolerance of hunger', .6, 1], ['impatience', .8, 1], ['decisiveness', .8, 1],
  ['hold on the ground', .4, 0], ['how far young are thrown', 1, 1], ['young that stay attached', .4, 0], ['space between cells', .25, 1], ['stripes', 2, 0], ['stripe colour', .3, 0],
  ['ticks until it doubts what it knows', 1.2, 1], ['wonder about places', .4, 0], ['curiosity', 1.2, 1]];
const FOOD = [['algae', .36], ['detritus', .17], ['mats', .57]], MEALS = ['algae', 'detritus', 'mats', 'flesh', 'light'];
const $ = id => document.getElementById(id);
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const mod = (v, m) => ((v % m) + m) % m;
const near = (d, m) => d - m * Math.round(d / m);
const mix = (a, b, t) => a + (b - a) * t;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

/* ---------- the simulator ---------- */
let sim, view = {bites: []}, seed = 7;
const bytes = Uint8Array.from(atob(WASM_BASE64), c => c.charCodeAt(0));
const buffer = k => new Float32Array(sim.memory.buffer, sim.pm_ptr(k), sim.pm_len(k));
function snapshot() {
  sim.pm_snapshot();
  view.agents = buffer(0).slice();
  view.cells = buffer(1).slice();
  view.stats = buffer(2).slice();
  view.organs = buffer(8).slice();
  view.limbs = buffer(9).slice();
  view.species = buffer(6).slice();
  /* Kept until they have been shown: there can be two pictures between two frames. */
  view.bites.push(...buffer(13));
  view.ground = new Uint8Array(sim.memory.buffer, sim.pm_ground(), W * H * 4).slice();
  view.water = new Uint8Array(sim.memory.buffer, sim.pm_water(), W * H * 4).slice();
  view.coat = new Uint8Array(sim.memory.buffer, sim.pm_coat(), W * H).slice();
  view.n = view.agents.length / AGENT;
  view.at = new Map();
  for (let i = 0; i < view.n; i++) view.at.set(view.agents[i * AGENT], i * AGENT);
}
const tick = () => view.stats[0];

/* ---------- names ---------- */
const dice = n => { let s = (n + 1) * 2654435761 >>> 0; return k => { s ^= s << 13; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s % k; }; };
const pick = (r, list) => list[r(list.length)];
const HEAD = 'Vor Lim Pal Nem Cor Tel Mir Osc Ryn Hal Sel Dor Fus Ael Pher Gly Tham Ver Bal Cym'.split(' ');
const MID = 'i o a u e ar in ol ur'.split(' '), TAIL = 'na ra la mia sta tis dra nella phora cula'.split(' ');
const KIND = 'lutea vagans minor pigra errans curva tenax dulcis obscura lenta velox parva mira cauta serena avida patula fusca gracilis robusta profunda litoralis nocturna spinosa rapax sessilis palustris hirsuta nitida ferox'.split(' ');
/* Every species keeps the genus of the one it came from; the first of a line founds the genus. */
const kin = new Map();
function nameOf(id) {
  let root = id;
  for (let i = 0; i < 99 && kin.get(root)?.parent; i++) root = kin.get(root).parent;
  const g = dice(root * 7 + seed), k = dice(id * 13 + seed + 5);
  return pick(g, HEAD) + pick(g, MID) + pick(g, TAIL) + ' ' + pick(k, KIND);
}

/* ---------- colour ---------- */
const probe = document.createElement('i');
probe.hidden = true;
document.body.append(probe);
let tone = {}, dark = false;
function readTheme() {
  const get = v => { probe.style.color = v; return getComputedStyle(probe).color.match(/[\d.]+/g).slice(0, 3).map(Number); };
  for (const k of ['slide', 'sheet', 'ink', 'soft', 'line', 'stain', 'violet', 'alga', 'rot', 'mat', 'rock', 'deep', 'warm']) tone[k] = get(`var(--${k})`);
  dark = tone.slide[0] < 128;
  tone.lit = dark ? [255, 224, 138] : [200, 0, 62];
}
const css = (c, a = 1) => `rgb(${c[0]} ${c[1]} ${c[2]} / ${a})`;
/* The chemistry wheel is the colour wheel. */
const wheel = (at, a = 1) => `oklch(${dark ? .76 : .55} .13 ${25 + 360 * at} / ${a})`;

