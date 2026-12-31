{
'use strict';
/* The page. Data flows one way:
   wasm step -> pm_snapshot -> flat f32 buffers -> instances -> pixels, and
   pm_inspect -> the panel and the drawing inside one body.
   The strides are the contract with src/web.rs. */
const W = 288, H = 192, DAY = 900, AGENT = 43, LIMB = 6, CELL = 10, KIN = 20, EXTRA = 7;
const TICKS_PER_SECOND = 8, INSIDE = 45, NEAREST = 190;
const A = {id: 0, x: 1, y: 2, h: 3, px: 4, py: 5, ph: 6, r: 7, hue: 8, energy: 9, size: 10, depth: 11, F: 12,
  action: 13, from: 14, count: 15, flags: 16, gen: 17, kind: 18, age: 19, now: 20, parent: 21, states: 22,
  leaf: 23, shell: 24, spine: 25, bite: 26, mouth: 27, go: 28, organ: 29, organs: 30, young: 31,
  reach: 32, width: 33, root: 34, loose: 35, bands: 36, dye: 37, tie: 38, slot: 39, arms: 40, limb: 41, limbs: 42};
/* Senses by number, as in src/genome.rs. */
const TASTE = 0, SCENT = 1, WHIFF = 2, BODY = 3, BULK = 4, LIGHT = 5, GUT = 6, WARM = 7, FLOW = 8, WALL = 9, PAIN = 10, CLOCK = 11, COAT = 12;
/* Kinds of ground, and where among the world statistics the grips that open their food begin. */
const COATS = 6, LOCKS = 14, KIND_OF_GROUND = 'ABCDEF';
/* Single-number genes: name, size of ten mutations, and how they vary (1 by a factor, 0 by an amount). */
const TRAITS = [['colour', .15, 0], ['leaf', .4, 0], ['shell', .4, 0], ['spines', .4, 0], ['jaw', .4, 0], ['preferred warmth', .3, 0], ['hardiness', .8, 1],
  ['cells before breeding', .8, 1], ['young at a time', 1, 1], ['energy per child', .6, 1], ['beliefs passed on', 1, 1], ['ticks between broods', 1, 1],
  ['gene mixing', .5, 0], ['mutation rate', 1, 1], ['openness to new sequels', 1, 1], ['readiness to grow', 1.5, 1], ['expected energy', .2, 1],
  ['tolerance of hunger', .6, 1], ['impatience', .8, 1], ['decisiveness', .8, 1],
  ['hold on the ground', .4, 0], ['how far young are thrown', 1, 1], ['young that stay attached', .4, 0], ['space between cells', .25, 1], ['stripes', 2, 0], ['stripe colour', .3, 0],
  ['ticks until it doubts what it knows', 1.2, 1], ['wonder about places', .4, 0]];
const FOOD = [['algae', .36], ['detritus', .17], ['mats', .57]], MEALS = ['algae', 'detritus', 'mats', 'flesh', 'light'];
const $ = id => document.getElementById(id);
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const mod = (v, m) => ((v % m) + m) % m;
const near = (d, m) => d - m * Math.round(d / m);
const mix = (a, b, t) => a + (b - a) * t;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));

/* ---------- the simulator ---------- */
let sim, view = {}, seed = 7;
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

/* ---------- drawing the world ---------- */
const stage = $('stage'), glc = $('gl'), ink = $('ink'), pen = ink.getContext('2d');
const gl = glc.getContext('webgl2', {antialias: false, alpha: false});
let field, bodies, dpr = 1, vw = 1, vh = 1;
const cam = {x: W / 2, y: H / 2, s: 9, tx: W / 2, ty: H / 2, ts: 9, follow: true};

const SUN = `float sun(float x){ return .5-.5*cos(6.28318*(day+x/${W}.)); }`;
const FIELD_FRAG = `#version 300 es
precision highp float;
uniform vec2 cam, half_; uniform float scale, day, dark;
uniform vec3 slide, alga, rot, mat_, rock, deep, warm; uniform sampler2D ground, water, coat; uniform vec2 grain[6];
out vec4 o;
${SUN}
vec3 hash(vec2 p){ vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973)); q+=dot(q,q.yxz+33.33); return fract((q.xxy+q.yzz)*q.zyx); }
void main(){
  vec2 at=(gl_FragCoord.xy-half_)/scale, w=cam+at;
  const vec2 size=vec2(${W}.,${H}.);
  vec4 n=texture(ground,w/size), q=texture(water,w/size);
  bool night=dark>.5;
  /* Water: deeper is darker, warm water glows. */
  vec3 c=mix(slide,deep,smoothstep(.25,.95,q.r)*.85);
  c=mix(c,warm,smoothstep(.5,.95,q.g)*(night?.55:.5));
  c=mix(c,mix(c,alga,night?.34:.36),smoothstep(0.,.9,n.r));
  c=mix(c,mix(c,mat_,.34),smoothstep(.1,.9,n.b));
  /* Food as grains, one of each kind per half unit. */
  const float g=.5;
  vec2 cell=floor(w/g);
  float a1=0., a2=0., a3=0., core=0.;
  /* Everything that grows on one kind of ground runs along one grain: the grip that opens it. */
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
    vec2 k=cell+vec2(x,y);
    vec3 h=hash(mod(k,size/g));
    vec2 p=(k+.5+(h.xy-.5)*.7)*g;
    vec4 have=texture(ground,p/size);
    vec2 v=grain[int(texture(coat,p/size).r*255.+.5)%6], b=vec2(dot(w-p,v),v.x*(w-p).y-v.y*(w-p).x);
    float r=g*.62*sqrt(max(0.,have.r-.18*h.z))*mix(.55,1.,h.z);
    float d=length(b*vec2(.62,1.5)), a=clamp((r-d)*scale+.5,0.,1.)*step(.02,r);
    a1=max(a1,a*mix(.45,.95,h.z));
    core=max(core,a*smoothstep(.75,.35,d/max(r,.001))*step(6.,r*scale));
    /* Detritus: slivers lying roughly along the grain. */
    vec2 e=b-(h.yz-.5)*.3; float t=(h.x-.5)*.9; e=vec2(e.x*cos(t)+e.y*sin(t),e.y*cos(t)-e.x*sin(t));
    float z=g*.6*sqrt(max(0.,have.g-.05-.25*h.y));
    a2=max(a2,clamp((z-length(e*vec2(.75,2.4)))*scale+.5,0.,1.)*step(.02,z)*.8);
    /* Mats: filaments combed along it. */
    vec2 f=b; float m=sqrt(max(0.,have.b-.1*h.x));
    a3=max(a3,clamp((.085*m-abs(f.y+.12*sin(f.x*3.+h.z*6.)))*scale+.5,0.,1.)*clamp((.75*m*g*1.6-abs(f.x))*scale+.5,0.,1.)*step(.1,m));
  }
  vec3 leaf=night?alga*.86:alga;
  c=mix(c,leaf,a1*.6);
  c=mix(c,night?leaf*1.15:leaf*.72,core*.5);
  c=mix(c,mat_,a3*.8);
  c=mix(c,rot,a2*.85);
  /* Rock, with a lit rim. */
  float edge=(n.a-.5)*10., inside=clamp((.45-edge)*scale+.5,0.,1.);
  vec3 h=hash(mod(floor(w*2.2),size*2.2));
  vec3 stone=rock*mix(.92,1.06,step(.5,h.x))*mix(1.,night?.72:.82,smoothstep(.2,-.45,edge));
  c=mix(c,c*(night?.7:.86),clamp(1.4-edge,0.,1.)*(1.-inside));
  c=mix(c,mix(rock*(night?1.35:.72),stone,clamp((.3-edge)*scale*.7,0.,1.)),inside);
  /* Daylight goes round. */
  float light=sun(w.x);
  c*=mix(night?vec3(.60,.60,.80):vec3(.76,.72,.90),vec3(1),light);
  c*=1.-(night?.16:.06)*smoothstep(.55,1.15,length((gl_FragCoord.xy-half_)/half_)*.8);
  o=vec4(c,1);
}`;
const BODY_VERT = `#version 300 es
precision highp float;
in vec2 corner; in vec4 place, look;
uniform vec2 cam, half_; uniform float scale, day;
out vec2 uv; out float rpx; flat out vec4 v; flat out float kind, light;
${SUN}
void main(){
  light=sun(place.x);
  kind=place.w; v=look; rpx=place.z*scale; uv=corner*(1.+1.5/max(rpx,.5));
  gl_Position=vec4((place.xy-cam+uv*place.z)*scale/half_,0,1);
}`;
const BODY_FRAG = `#version 300 es
precision highp float;
in vec2 uv; in float rpx; flat in vec4 v; flat in float kind, light;
uniform float dark; uniform vec3 lit;
out vec4 o;
vec3 lch(float L,float C,float turn){
  float h=turn*6.28318, a=C*cos(h), b=C*sin(h);
  vec3 m=vec3(L+.3963377774*a+.2158037573*b,L-.1055613458*a-.0638541728*b,L-.0894841775*a-1.2914855480*b); m=m*m*m;
  vec3 r=mat3(4.0767416621,-1.2684380046,-.0041960863,-3.3077115913,2.6097574011,-.7034186147,.2309699292,-.3413193965,1.7076147010)*m;
  r=clamp(r,0.,1.); return mix(12.92*r,1.055*pow(r,vec3(1./2.4))-.055,step(.0031308,r));
}
void main(){
  /* v: place on the wheel, belief or alarm, value or armour or leaf, plainness (dice rollers are unstained) */
  float d=length(uv), a=clamp((1.-d)*rpx+.5,0.,1.);
  float turn=(25.+360.*v.x)/360., C=1.-.85*v.w;
  bool night=dark>.5;
  vec3 rim=night?lch(.80,.11*C,turn):lch(.43,.13*C,turn);
  vec3 plasm=night?lch(.36,.08*C,turn):lch(.86,.07*C,turn);
  vec3 c;
  if(kind<.5) c=mix(rim*(night?1.-.35*v.z:1.-.55*v.z),vec3(.86,.05,.10),v.y);
  else if(kind<1.5){ c=mix(plasm,night?lch(.45,.10,.43):lch(.80,.13,.40),v.z*.75*(1.-.6*v.y)); c=mix(c,night?lch(.52,.12*C,turn):lch(.72,.13*C,turn),v.y*.8); }
  else if(kind<2.5){
    float good=v.z*.5+.5;
    vec3 body=night?lch(mix(.27,.80,good),.10*C,turn):lch(mix(.58,.985,good),mix(.12,.018,good)*C,turn);
    vec3 wall=night?lch(mix(.44,.92,good),.09*C,turn):lch(mix(.42,.66,good),.13*C,turn);
    float edge=clamp((d-1.)*rpx+max(1.,rpx*.07)+.5,0.,1.);
    c=mix(body,wall,edge*smoothstep(1.5,4.,rpx)*.85);
    float nr=mix(.30,.50,v.y), n=clamp((nr-d)*rpx+.5,0.,1.);
    c=mix(c,mix(wall,lit,smoothstep(.02,.35,v.y)),n*smoothstep(1.5,5.,rpx)*mix(.75,1.,v.y));
    c=mix(c,lit,v.y*(1.-smoothstep(3.,9.,rpx)));
  }
  else if(kind<3.5){
    /* A context in force is a ring around its cells; the others are granules in the plasm. */
    float on=smoothstep(.05,.3,v.y), ring=clamp((d-1.)*rpx+max(1.4,rpx*.045)+.5,0.,1.);
    c=mix(night?lch(.72,.10*C,turn):lch(.50,.13*C,turn),lit,on);
    a*=mix(.8,mix(.10,.95,ring),on)*smoothstep(1.,2.5,rpx);
  }
  else if(kind<4.5){ a=pow(max(0.,1.-d),1.6)*v.y*.8; c=lit; }
  else if(kind<5.5) c=night?lch(.74,.14*C,turn):lch(.52,.14*C,turn);
  else { c=night?vec3(.95,.85,1.):vec3(.30,.14,.38); a*=v.y; }
  c*=mix(night?.74:.84,1.,light);
  o=vec4(c*a,a);
}`;
function program(vert, frag) {
  const p = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
    gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
  const u = {}, count = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
  for (let i = 0; i < count; i++) { const {name} = gl.getActiveUniform(p, i); u[name] = gl.getUniformLocation(p, name); }
  return {p, u};
}
function setupGL() {
  field = program(`#version 300 es
in vec2 corner; void main(){ gl_Position=vec4(corner,0,1); }`, FIELD_FRAG);
  bodies = program(BODY_VERT, BODY_FRAG);
  const quad = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, quad);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  for (const g of [field, bodies]) {
    g.vao = gl.createVertexArray();
    gl.bindVertexArray(g.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, quad);
    const c = gl.getAttribLocation(g.p, 'corner');
    gl.enableVertexAttribArray(c); gl.vertexAttribPointer(c, 2, gl.FLOAT, false, 0, 0);
  }
  bodies.buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, bodies.buf);
  ['place', 'look'].forEach((n, i) => {
    const l = gl.getAttribLocation(bodies.p, n);
    gl.enableVertexAttribArray(l); gl.vertexAttribPointer(l, 4, gl.FLOAT, false, 32, 16 * i); gl.vertexAttribDivisor(l, 1);
  });
  for (const unit of [1, 0]) {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.REPEAT], [gl.TEXTURE_WRAP_T, gl.REPEAT], [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
  }
  gl.activeTexture(gl.TEXTURE2);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.REPEAT], [gl.TEXTURE_WRAP_T, gl.REPEAT], [gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  painted = -1; laid = -1;
}
let painted = -1, laid = -1, worlds = 0, grain = [];
let inst = new Float32Array(8 * 4096), count = 0;
function put(x, y, r, kind, hue, p, v, plain) {
  if ((count + 1) * 8 > inst.length) { const b = new Float32Array(inst.length * 2); b.set(inst); inst = b; }
  const i = 8 * count++;
  inst[i] = x; inst[i + 1] = y; inst[i + 2] = r; inst[i + 3] = kind; inst[i + 4] = hue; inst[i + 5] = p; inst[i + 6] = v; inst[i + 7] = plain;
}
/* Where an agent is at this moment, between two ticks, in the copy of the torus nearest the camera. */
function pose(o, t) {
  const a = view.agents;
  const x = a[o + A.px] + near(a[o + A.x] - a[o + A.px], W) * t, y = a[o + A.py] + near(a[o + A.y] - a[o + A.py], H) * t;
  return {x: cam.x + near(x - cam.x, W), y: cam.y + near(y - cam.y, H), h: a[o + A.ph] + near(a[o + A.h] - a[o + A.ph], 2 * Math.PI) * t};
}
/* Contexts are tissue too: a body that carries them is swollen, with a little more room between its cells. */
const swell = o => Math.min(1.15, Math.sqrt(view.agents[o + A.count] / Math.max(1, view.agents[o + A.states])));
const HAIRS = [SCENT, WARM, FLOW, WALL], EYES = [BODY, BULK, LIGHT];
/* Bodies bend as they move: slim ones swim in waves, wide ones beat like a bell. For the eye only; the
   world knows them as stiff. Seen from inside they hold nearly still. */
function limber(o, clock) {
  const a = view.agents, k = swell(o), L = a[o + A.reach], wide = a[o + A.width], root = a[o + A.root];
  const wag = calm.matches ? 0 : clamp(.25 + .5 * a[o + A.go], 0, 2) * (1 - .75 * root) * (cam.s > INSIDE ? .3 : 1), phase = clock * (3 + 4 * wag) + a[o];
  const wave = .2 * clamp(1.15 - wide, 0, .6) * Math.min(L, 9) * wag, beat = .09 * clamp(wide - 1.05, 0, 1) * wag, q = Math.sin(phase);
  const bend = (x, y) => { x *= k; y *= k; const u = (L - x) / (2 * L); return [x * (1 - .5 * beat * q), y * (1 + beat * q * u * 2) + wave * u * Math.sin(phase - u * 6)]; };
  return {bend, wag, phase, k};
}
/* The part of a body that sticks out most in a direction. */
function perch(o, w) {
  const a = view.agents, c = view.cells, u = Math.cos(w), v = Math.sin(w), from = a[o + A.from];
  let best = -1e9, at = [0, 0];
  for (let i = 0; i < a[o + A.states]; i++) { const x = c[(from + i) * CELL], y = c[(from + i) * CELL + 1], m = x * u + y * v - .6 * Math.abs(y * u - x * v); if (m > best) { best = m; at = [x, y]; } }
  for (let i = 0, k = a[o + A.limb] * LIMB, l = view.limbs; i < a[o + A.limbs]; i++, k += LIMB) { const x = l[k] + l[k + 2], y = l[k + 1] + l[k + 3], m = x * u + y * v - .6 * Math.abs(y * u - x * v) - .2; if (m > best) { best = m; at = [x, y]; } }
  return at;
}
/* Which cells are at the surface and which way is out, found once per tick for the bodies in view. */
const hides = new Map(); let hided = -1;
function hide(o) {
  const a = view.agents, c = view.cells, id = a[o], from = a[o + A.from], n = a[o + A.states], R = (.62 * a[o + A.loose] * 1.55) ** 2;
  if (hided !== tick()) { hides.clear(); hided = tick(); }
  let out = hides.get(id);
  if (out) return out;
  hides.set(id, out = []);
  for (let i = 0; i < n; i++) {
    const x = c[(from + i) * CELL], y = c[(from + i) * CELL + 1]; let u = 0, v = 0;
    for (let j = 0; j < n; j++) { const dx = x - c[(from + j) * CELL], dy = y - c[(from + j) * CELL + 1], d = dx * dx + dy * dy; if (d < R && j !== i) { const q = Math.sqrt(d) + .01; u += dx / q; v += dy / q; } }
    const m = Math.hypot(u, v);
    if (m > 1.1) out.push(i, u / m, v / m); else if (n < 3) out.push(i, Math.cos(i * 3.1 + 1), Math.sin(i * 3.1 + 1));
  }
  return out;
}
function drawAgent(o, x, y, h, t, clock) {
  const a = view.agents, c = view.cells, hue = a[o + A.hue], flags = a[o + A.flags], plain = flags & 16 ? 1 : 0, bitten = flags & 4 ? .9 : 0;
  const ch = Math.cos(h), sh = Math.sin(h), from = a[o + A.from], n = a[o + A.count], R = a[o + A.r], reach = a[o + A.reach];
  const leaf = a[o + A.leaf], shell = a[o + A.shell], spine = a[o + A.spine], bite = a[o + A.bite], root = a[o + A.root], loose = a[o + A.loose], close = cam.s > 13 || R * cam.s > 26;
  const {bend, wag, phase, k: k_} = limber(o, clock);
  const states = a[o + A.states], at = (bx, by, r, kind, u, p, v) => put(x + bx * ch - by * sh, y + bx * sh + by * ch, r, kind, u, p, v, plain);
  const tight = Math.max(1.4 / cam.s, .07) + .13 * shell;
  if (!states) { at(0, 0, .5 + tight, 0, hue, 0, shell); at(0, 0, .5, 1, hue, 0, leaf); return; } /* a spore before its first sensation */
  const body = [];
  for (let i = 0; i < n; i++) { const k = (from + i) * CELL; body.push(...bend(mix(c[k + 2], c[k], t), mix(c[k + 3], c[k + 1], t))); }
  /* Limbs go on where there are no cells. Each is a string of overlapping discs that thins towards the tip. */
  const limbs = [];
  for (let i = 0, k = a[o + A.limb] * LIMB, l = view.limbs; i < a[o + A.limbs]; i++, k += LIMB) {
    const m = Math.max(1, Math.ceil(Math.hypot(l[k + 2], l[k + 3]) / Math.max(.05 + .25 * Math.min(.9, l[k + 5]), 2.6 / cam.s)));
    for (let e = 0; e <= m; e++) { const x = l[k] + l[k + 2] * e / m, y = l[k + 1] + l[k + 3] * e / m; limbs.push(...bend(x, y), .1 + .5 * Math.min(.9, mix(l[k + 4], l[k + 5], e / m)), x, y); }
  }
  /* The mouth is as far forward as the body goes near its middle line. */
  let nose = 0, noseY = 0, rump = 0, rumpY = 0;
  for (let i = 0; i < states; i++) { const k = (from + i) * CELL, u = body[2 * i], v = body[2 * i + 1]; if (Math.abs(c[k + 1]) < .7) { if (u > nose) { nose = u; noseY = v; } if (u < rump) { rump = u; rumpY = v; } } }
  for (let i = 0; i < limbs.length; i += 5) if (Math.abs(limbs[i + 4]) < .4) { if (limbs[i] + limbs[i + 2] - .42 > nose) { nose = limbs[i] + limbs[i + 2] - .42; noseY = limbs[i + 1]; } if (limbs[i] + .2 < rump) { rump = limbs[i] + .2; rumpY = limbs[i + 1]; } }
  /* A cord to the mother, for young that stay attached. */
  const mother = a[o + A.tie] && view.at.get(a[o + A.tie]);
  if (mother) {
    const p = pose(mother, t), [mx, my] = bendOf(mother, clock)(...perch(mother, a[o + A.slot])), X = p.x + mx * Math.cos(p.h) - my * Math.sin(p.h), Y = p.y + mx * Math.sin(p.h) + my * Math.cos(p.h);
    const dx = near(X - x, W), dy = near(Y - y, H), m = Math.ceil(Math.hypot(dx, dy) * 4);
    for (const [r, kind] of [[.2 + tight, 0], [.2, 1]]) for (let i = 0; i <= m; i++) put(x + dx * i / m, y + dy * i / m, r, kind, hue, 0, 0, plain);
  }
  /* What moves it: a tail behind slim bodies, a fringe of cilia around wide ones. Rooted ones have feet. */
  if (root < .5 && a[o + A.width] < 1.25) {
    const beads = Math.round(clamp(R * cam.s * .5 + cam.s * .4, 8, 90)), len = (.9 + R * .9) * (1 - root);
    for (let i = beads; i > 0; i--) { const u = i / beads; at(rump - .2 - len * u, rumpY + Math.sin(phase - 3.5 - u * 7) * u * (.16 + .13 * R) * (.4 + wag * .6), .05 + (.07 + .015 * R) * (1 - u), 0, hue, bitten, shell); }
  }
  if (close) {
    const edge = hide(o), cover = .3 + .2 * k_ + .3 * (loose - 1);
    const lash = (i, u, v, L, thick, sway) => { const m = Math.max(3, Math.min(Math.ceil(L / thick * 1.6), Math.round(L * cam.s / 3))); for (let e = 0; e <= m; e++) { const f = e / m, q = cover - .05 + L * f, w = sway * f * f; at(body[2 * i] + u * q - v * w, body[2 * i + 1] + v * q + u * w, thick * (1 - .7 * f), 0, hue, bitten, shell); } };
    for (let e = 0; e < edge.length; e += 3) {
      const [i, u, v] = [edge[e], edge[e + 1], edge[e + 2]], id = c[(from + i) * CELL + 8];
      if (spine > .06) lash(i, u, v, .15 + .8 * spine, .1, 0);
      if (root > .15) lash(i, u, v, .7 * root, .06, .5 * Math.sin(id * 2.4));
      else if (a[o + A.width] >= 1.25) lash(i, u, v, .5, .045, .22 * Math.sin(phase * 2 - Math.atan2(v, u) * 3));
    }
    /* Sense organs sit on whatever sticks out furthest their way. */
    const organ = w => { const [p, q] = bend(...perch(o, w)); return [p, q, Math.cos(w), Math.sin(w)]; };
    const hair = (w, L, tip, tune) => { const [p, q, u, v] = organ(w), m = Math.max(3, Math.min(Math.ceil(L * 30), Math.round(L * cam.s / 3))), sway = .06 * Math.sin(phase * .5 + w); for (let i = 0; i <= m; i++) { const e = i / m, l = cover + L * e; at(p + u * l - v * sway * e * L * 4, q + v * l + u * sway * e * L * 4, .05 * (1 - .65 * e), 0, hue, bitten, shell); } if (tip) { const l = cover + L; at(p + u * l - v * sway * L * 4, q + v * l + u * sway * L * 4, .095, 5, tune, 0, 0); } };
    for (let i = 0; i < a[o + A.organs]; i++) {
      const g = (a[o + A.organ] + i) * 4, [kind, angle, tune, far] = view.organs.subarray(g, g + 4), side = Math.abs(near(angle, 2 * Math.PI)), w = clamp(side, .3, Math.PI - .25);
      if (HAIRS.includes(kind)) for (const m of [-w, w]) hair(m, .25 + .05 * Math.min(far, 12), kind === SCENT, tune);
      if (EYES.includes(kind)) for (const m of [-w, w]) { const [p, q, e, f] = organ(m), l = cover - .08, z = kind === LIGHT ? .13 : .17; at(p + e * l, q + f * l, z + .05, 0, hue, 0, 1); at(p + e * l, q + f * l, z, 1, kind === LIGHT ? .22 : hue, 0, 0); at(p + e * (l + .05), q + f * (l + .05), z * .5, 0, hue, 0, 1); }
    }
  }
  const born = i => Math.min(1, .35 + (c[(from + i) * CELL + 9] + t) / 12), flesh = i => .3 * born(i) + .2 * k_ + .3 * (loose - 1);
  for (let i = 0; i < limbs.length; i += 5) at(limbs[i], limbs[i + 1], limbs[i + 2] + tight, 0, hue, bitten, shell);
  for (let i = 0; i < states; i++) at(body[2 * i], body[2 * i + 1], flesh(i) + tight, 0, hue, bitten, shell);
  /* The mouth has the colour of what it is best at digesting; jaws stand out beside it. */
  if (bite > .08) for (const m of [-1, 1]) for (let i = 0; i < 7; i++) { const e = i / 6; at(nose + .3 + (.35 + .5 * bite) * e, noseY + m * (.34 + .22 * bite) * Math.cos(e * 1.45), (.13 + .06 * bite) * (1 - .7 * e), 0, hue, bitten, 1); }
  at(nose + .44, noseY, .15 + .025 * R + tight * .4, 0, hue, bitten, shell);
  /* Stripes: across a long body, in rings around a wide one. */
  const bands = Math.round(a[o + A.bands]), across = a[o + A.arms] < 3, dyed = mod(hue + a[o + A.dye], 1);
  const striped = (p, q) => { if (!bands) return false; const u = across ? (p + reach) / (2 * reach) : Math.hypot(p, q) / reach; return Math.floor(u * bands * 2) % 2 === 1; };
  for (const pass of bands ? [false, true] : [false]) {
    for (let i = 0; i < limbs.length; i += 5) if (striped(limbs[i + 3], limbs[i + 4]) === pass) at(limbs[i], limbs[i + 1], limbs[i + 2], 1, pass ? dyed : hue, pass ? 1 : 0, leaf);
    for (let i = 0; i < states; i++) if (striped(c[(from + i) * CELL], c[(from + i) * CELL + 1]) === pass) at(body[2 * i], body[2 * i + 1], flesh(i) - (pass ? .06 : 0), 1, pass ? dyed : hue, pass ? 1 : 0, leaf);
  }
  at(nose + .46, noseY, .11 + .02 * R, 5, a[o + A.mouth], 0, 0);
  for (let i = 0; i < states; i++) { const k = (from + i) * CELL; at(body[2 * i], body[2 * i + 1], c[k + 4] * born(i), 2, hue, c[k + 5], c[k + 6]); }
  if (leaf > .04 && close) for (let i = 0; i < states; i++) for (let j = 0; j < 1 + 3 * leaf; j++) { const w = c[(from + i) * CELL + 8] * 1.7 + j * 2.1; at(body[2 * i] + .4 * Math.cos(w), body[2 * i + 1] + .4 * Math.sin(w), .06 + .06 * leaf, 5, .33, 0, 0); }
  for (let i = states; i < n; i++) {
    const k = (from + i) * CELL, on = clamp((c[k + 5] - .05) / .25, 0, 1), w = c[k + 8] * 2.4;
    /* Many contexts share a centre, so granules are scattered around it. */
    at(body[2 * i] + (1 - on) * .42 * Math.cos(w), body[2 * i + 1] + (1 - on) * .42 * Math.sin(w), mix(.075, c[k + 4] * 1.5, on), 3, hue, c[k + 5], 0);
  }
  for (let i = 0; i < states; i++) { const p = c[(from + i) * CELL + 5]; if (p > .08) at(body[2 * i], body[2 * i + 1], Math.max(.75, 7 / cam.s), 4, hue, p, 0); }
}
const bendOf = (o, clock) => limber(o, clock).bend;
/* Specks that show where the water goes. They are not part of the simulation. */
const motes = Array.from({length: 520}, () => ({x: Math.random() * W, y: Math.random() * H, age: Math.random()}));
function drift(ticks, hw, hh) {
  for (const m of motes) {
    const k = 4 * (Math.floor(m.y) * W + Math.floor(m.x)), u = (view.water[k + 2] / 255 - .5) / .7, v = (view.water[k + 3] / 255 - .5) / .7;
    m.x = mod(m.x + u * ticks, W); m.y = mod(m.y + v * ticks, H); m.age += ticks / 260;
    if (m.age > 1 || view.ground[4 * (Math.floor(m.y) % H * W + Math.floor(m.x) % W) + 3] < 135) { m.x = Math.random() * W * .9999; m.y = Math.random() * H * .9999; m.age = 0; }
    const x = cam.x + near(m.x - cam.x, W), y = cam.y + near(m.y - cam.y, H);
    if (Math.abs(x - cam.x) > hw || Math.abs(y - cam.y) > hh) continue;
    const strong = Math.min(1, 3 * Math.hypot(u, v)) * Math.sin(Math.PI * Math.min(1, m.age));
    for (let i = 0; i < 6; i++) put(x - u * i * 1.7, y - v * i * 1.7, Math.max(.09, .75 / cam.s), 6, 0, (dark ? .5 : .42) * strong * (1 - i / 6), 0, 0);
  }
}
function draw(t, clock, ticks) {
  const g = p => { gl.useProgram(p.p); gl.bindVertexArray(p.vao); gl.uniform2f(p.u.cam, cam.x, cam.y); gl.uniform2f(p.u.half_, glc.width / 2, glc.height / 2); gl.uniform1f(p.u.scale, cam.s * dpr); gl.uniform1f(p.u.day, (tick() + t) / DAY % 1); gl.uniform1f(p.u.dark, dark ? 1 : 0); };
  gl.viewport(0, 0, glc.width, glc.height);
  if (painted !== tick()) {
    painted = tick();
    for (const [unit, data] of [[1, view.water], [0, view.ground]]) { gl.activeTexture(gl.TEXTURE0 + unit); gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, data); }
    /* Another world, or a lost context: the kinds of ground have to be laid out again. */
    if (laid !== worlds) { laid = worlds; gl.activeTexture(gl.TEXTURE2); gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, W, H, 0, gl.RED, gl.UNSIGNED_BYTE, view.coat); }
  }
  /* The grain turns the short way when a lock changes. Half a turn is no turn. */
  for (let k = 0; k < COATS; k++) { const to = view.stats[LOCKS + k]; grain[k] = calm.matches || grain[k] === undefined ? to : grain[k] + near(to - grain[k], 1) * .06; }
  gl.disable(gl.BLEND);
  g(field);
  gl.uniform1i(field.u.ground, 0); gl.uniform1i(field.u.water, 1); gl.uniform1i(field.u.coat, 2);
  gl.uniform2fv(field.u['grain[0]'], grain.flatMap(v => [Math.cos(Math.PI * v), Math.sin(Math.PI * v)]));
  for (const [u, k] of [['slide', 'slide'], ['alga', 'alga'], ['rot', 'rot'], ['mat_', 'mat'], ['rock', 'rock'], ['deep', 'deep'], ['warm', 'warm']]) gl.uniform3fv(field.u[u], tone[k].map(v => v / 255));
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  count = 0;
  const hw = vw / 2 / cam.s, hh = vh / 2 / cam.s;
  drift(calm.matches ? 0 : Math.min(ticks, 8), hw, hh);
  for (let i = 0; i < view.n; i++) {
    const o = i * AGENT, p = pose(o, t), m = view.agents[o + A.reach] * 1.3 + 3 + view.agents[o + A.r];
    for (const dx of [-W, 0, W]) for (const dy of [-H, 0, H])
      if (Math.abs(p.x + dx - cam.x) < hw + m && Math.abs(p.y + dy - cam.y) < hh + m) drawAgent(o, p.x + dx, p.y + dy, p.h, t, clock);
  }
  gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  g(bodies);
  gl.uniform3fv(bodies.u.lit, tone.lit.map(v => v / 255));
  gl.bindBuffer(gl.ARRAY_BUFFER, bodies.buf);
  gl.bufferData(gl.ARRAY_BUFFER, inst.subarray(0, count * 8), gl.DYNAMIC_DRAW);
  gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
}

/* ---------- drawing the inside of one mind ---------- */
const toScreen = (x, y) => [vw / 2 + (x - cam.x) * cam.s, vh / 2 - (y - cam.y) * cam.s];
let chosen = null, mind = null, hoverCell = -1, pointer = null, lastSpots = [];
function drawInk(t, clock) {
  pen.setTransform(dpr, 0, 0, dpr, 0, 0);
  pen.clearRect(0, 0, vw, vh);
  lastSpots = [];
  const o = chosen && view.at.get(chosen.id);
  if (o === undefined || o === null) return;
  const a = view.agents, p = pose(o, t), [sx, sy] = toScreen(p.x, p.y), R = a[o + A.reach], bend = bendOf(o, clock);
  /* Its species, marked wherever it is. */
  if (cam.s < INSIDE) for (let i = 0; i < view.n; i++) {
    const b = i * AGENT;
    if (b === o || a[b + A.kind] !== a[o + A.kind]) continue;
    const q = pose(b, t), [x, y] = toScreen(q.x, q.y);
    pen.strokeStyle = css(tone.ink, .55); pen.lineWidth = 1.25; pen.beginPath(); pen.arc(x, y, (a[b + A.reach] + .8) * cam.s, 0, 7); pen.stroke();
  }
  const inside = clamp((cam.s - INSIDE) / 25, 0, 1);
  if (inside < 1) {
    pen.strokeStyle = css(tone.ink, .85 * (1 - inside)); pen.lineWidth = 2.5;
    pen.beginPath(); pen.arc(sx, sy, (R + 1.2) * cam.s, 0, 7); pen.stroke();
  }
  if (!inside || !mind) return;
  const F = mind.stride, S = F - EXTRA;
  const c = view.cells, f = mind.fields, from = a[o + A.from], n = Math.min(a[o + A.states], f.length / F);
  const ch = Math.cos(p.h), sh = Math.sin(p.h), s = cam.s, spots = lastSpots;
  for (let i = 0; i < n; i++) {
    const k = (from + i) * CELL, [bx, by] = bend(mix(c[k + 2], c[k], t), mix(c[k + 3], c[k + 1], t));
    spots.push(toScreen(p.x + bx * ch - by * sh, p.y + bx * sh + by * ch));
  }
  /* Threads to what it expects next. The lit cell's threads are the live prediction. */
  pen.lineCap = 'round';
  for (let i = 0; i < n; i++) {
    const q = c[(from + i) * CELL + 5];
    for (let j = 0; j < 3; j++) {
      const to = f[i * F + S + 2 * j], w = f[i * F + S + 1 + 2 * j];
      if (to < 0 || to === i || to >= n || w < .12) continue;
      const [x1, y1] = spots[i], [x2, y2] = spots[to], mx = (x1 + x2) / 2 + (y2 - y1) * .14, my = (y1 + y2) / 2 - (x2 - x1) * .14;
      const hot = q > .15 || hoverCell === i;
      pen.strokeStyle = css(hot ? tone.lit : tone.ink, inside * (hot ? .45 + .5 * w : .1 + .2 * w));
      pen.lineWidth = hot ? 1.5 + 3 * w : 1 + w;
      pen.beginPath(); pen.moveTo(x1, y1); pen.quadraticCurveTo(mx, my, x2, y2); pen.stroke();
    }
  }
  const r = .3 * s;
  for (let i = 0; i < n; i++) {
    const [x, y] = spots[i];
    if (x < -r || y < -r || x > vw + r || y > vh + r) continue;
    const good = c[(from + i) * CELL + 6] * .5 + .5;
    cellGlyph(pen, x, y, r, reading(f.subarray(i * F, i * F + S)), p.h, inside, dark ? good > .55 : good < .3);
    if (hoverCell === i) { pen.strokeStyle = css(tone.ink); pen.lineWidth = 2; pen.beginPath(); pen.arc(x, y, r * 1.08, 0, 7); pen.stroke(); }
  }
}
/* Which senses there are differs between organisms. Gather what a cell expects of them by meaning. */
function reading(f) {
  const out = {taste: [], smell: [], other: null, light: null, gut: null, warm: null, wall: null, pain: 0, size: 0};
  const heading = list => {
    let x = 0, y = 0, cx = 0, cy = 0;
    for (const [v, w] of list) { x += v * Math.cos(w); y += v * Math.sin(w); cx += Math.cos(w) ** 2; cy += Math.sin(w) ** 2; }
    return [x / Math.max(1, cx), y / Math.max(1, cy)];
  };
  const bodies_ = [], coats = [];
  mind.genes.senses.forEach((g, d) => {
    const v = f[d], w = g.angle;
    if (g.kind === TASTE) out.taste.push([clamp(v, 0, 1), g.tune]);
    else if (g.kind === SCENT) { const same = out.smell.find(s => Math.abs(near(s.tune - g.tune, 1)) < .08); if (same) same.list.push([v, w]); else out.smell.push({tune: g.tune, list: [[v, w]]}); }
    else if (g.kind === BODY) bodies_.push([v, w]);
    else if (g.kind === BULK) out.size = v;
    else if (g.kind === LIGHT) out.light ??= v;
    else if (g.kind === GUT) out.gut ??= v;
    else if (g.kind === WARM) out.warm ??= v;
    else if (g.kind === WALL) out.wall = Math.max(out.wall ?? 0, v);
    else if (g.kind === PAIN) out.pain = Math.max(out.pain, v);
    else if (g.kind === COAT) coats.push([v, g.tune]);
  });
  if (coats.length > 1) {
    const off = [...KIND_OF_GROUND].map((_, k) => coats.reduce((sum, [v, tune]) => sum + (v - Math.cos(2 * Math.PI * (k / COATS - tune))) ** 2, 0) / coats.length), k = off.indexOf(Math.min(...off));
    if (off[k] < .08) out.ground = KIND_OF_GROUND[k];
  }
  for (const s of out.smell) [s.x, s.y] = heading(s.list);
  if (bodies_.length) out.other = heading(bodies_);
  return out;
}
const substance = at => { const [name, x] = [...FOOD, ['flesh', .12]].reduce((b, c) => Math.abs(near(c[1] - at, 1)) < Math.abs(near(b[1] - at, 1)) ? c : b); return Math.abs(near(x - at, 1)) < .11 ? name : 'something unknown'; };
/* What one cell expects to sense, drawn in the body's own frame. */
function cellGlyph(g, x, y, r, e, heading, alpha, flip) {
  const mark = flip ? tone.sheet : tone.ink;
  e.taste.slice(0, 3).forEach(([v, at], k) => {
    if (v < .04) return;
    g.strokeStyle = wheel(at, alpha); g.lineWidth = Math.max(2, r * .11); g.lineCap = 'butt';
    g.beginPath(); g.arc(x, y, r * (.84 - .14 * k), -Math.PI / 2, -Math.PI / 2 + v * 2 * Math.PI); g.stroke();
  });
  g.lineCap = g.lineJoin = 'round';
  e.smell.slice(0, 3).forEach((s, i) => {
    const strength = Math.hypot(s.x, s.y);
    if (strength < .12) return;
    const b = heading + Math.atan2(s.y, s.x), L = r * .62 * Math.min(1, .35 + strength), cx = Math.cos(b), cy = -Math.sin(b);
    const x1 = x + cx * L, y1 = y + cy * L, k = r * .22;
    g.strokeStyle = i || e.smell.length > 1 ? wheel(s.tune, alpha) : css(mark, alpha * .9); g.lineWidth = Math.max(1.2, r * .055);
    g.beginPath(); g.moveTo(x - cx * L * .5, y - cy * L * .5); g.lineTo(x1, y1);
    g.moveTo(x1 - k * (cx + cy * .7), y1 - k * (cy - cx * .7)); g.lineTo(x1, y1); g.lineTo(x1 - k * (cx - cy * .7), y1 - k * (cy + cx * .7)); g.stroke();
  });
  const other = e.other ? Math.hypot(...e.other) : 0;
  if (other > .15) {
    const b = heading + Math.atan2(e.other[1], e.other[0]);
    g.fillStyle = css(tone.violet, alpha); g.beginPath(); g.arc(x + Math.cos(b) * r * .82, y - Math.sin(b) * r * .82, r * (.08 + .14 * Math.min(1, other)), 0, 7); g.fill();
  }
}
function describe(i) {
  const F = mind.stride, f = mind.fields.subarray(i * F, (i + 1) * F), e = reading(f), o = view.at.get(chosen.id), k = (view.agents[o + A.from] + i) * CELL;
  const some = [];
  for (const [v, at] of e.taste) if (v > .15) some.push(`${v > .5 ? 'plenty of' : 'a little'} ${substance(at)} underfoot`);
  if (e.taste.length && !some.length) some.push('bare ground');
  for (const s of e.smell) if (Math.hypot(s.x, s.y) > .25) some.push(`the smell of ${substance(s.tune)} ${bearing(s.x, s.y)}`);
  if (e.other && Math.hypot(...e.other) > .2) some.push(`a ${e.size > .05 ? 'bigger' : e.size < -.05 ? 'smaller' : 'similar'} body ${bearing(...e.other)}`);
  if (e.wall > .3) some.push('rock close by');
  if (e.ground) some.push(`ground ${e.ground}`);
  if (e.light !== null) some.push(e.light > .5 ? 'bright light' : e.light < .12 ? 'darkness' : 'dim light');
  if (e.warm > .6) some.push('hot water');
  if (e.pain > .3) some.push('being bitten');
  if (e.gut > .3) some.push('energy rising'); else if (e.gut < -.3) some.push('energy falling fast');
  return `Expects ${[...new Set(some)].join(', ')}. Belief ${Math.round(view.cells[k + 5] * 100)}%, ${Math.round(f[F - 1])} visits.`;
}
const bearing = (ahead, left) => Math.abs(ahead) > Math.abs(left) ? (ahead > 0 ? 'ahead' : 'behind') : left > 0 ? 'to the left' : 'to the right';

/* ---------- genes in words ---------- */
function readGenome(v) {
  const [ns, na, ne, nb] = v, T = TRAITS.length, id = new Uint32Array(v.buffer, v.byteOffset, v.length), g = {traits: [...v.subarray(4, 4 + T)], senses: [], acts: [], enzymes: [], shoots: []};
  let i = 4 + T;
  for (let k = 0; k < ns; k++, i += 7) g.senses.push({id: id[i], kind: v[i + 1], tune: v[i + 2], focus: v[i + 3], angle: v[i + 4], reach: v[i + 5], acuity: v[i + 6]});
  for (let k = 0; k < na; k++, i += 6) g.acts.push({id: id[i], go: v[i + 1], turn: v[i + 2], feed: v[i + 3], bite: v[i + 4], grip: v[i + 5]});
  for (let k = 0; k < ne; k++, i += 4) g.enzymes.push({id: id[i], at: v[i + 1], breadth: v[i + 2], share: v[i + 3]});
  for (let k = 0; k < nb; k++, i += 7) g.shoots.push({id: id[i], fold: Math.round(v[i + 1]), from: v[i + 2], angle: v[i + 3], length: v[i + 4], girth: v[i + 5], curl: v[i + 6]});
  const [a, b] = g.shoots;
  g.plan = plan(a.fold, a.girth, a.curl, nb, b?.fold ?? 0, g.traits[20]);
  /* Copied genes can still do much the same thing. */
  const same = {}; g.names = g.acts.map(a => { const n = actName(a); same[n] = (same[n] || 0) + 1; return same[n] > 1 ? `${n} ${same[n]}` : n; });
  g.meals = [...v.subarray(i, i + 5)]; g.digests = [...v.subarray(i + 5, i + 9)];
  return g;
}
/* A body plan in words, from its first two shoots. */
function plan(fold, girth, curl, orders, second, root) {
  const bend = Math.abs(curl), n = ['', '', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine'][fold];
  const word = fold === 1 ? (bend > 8 ? 'spiral' : bend > 4.4 ? 'ring' : bend > 1.8 ? 'crescent' : girth > .6 ? 'drop' : girth > .25 ? 'rod' : 'worm')
    : fold === 2 ? (bend > 1.2 ? 'bell' : 'boomerang') : (bend > 1 ? `${n}-armed pinwheel` : `${n}-armed star`);
  const more = orders < 2 ? '' : second > 2 ? 'feathered ' : orders > 2 ? 'branching ' : 'forked ';
  return (root > .5 ? 'rooted ' : '') + more + word;
}
const whither = w => { const d = Math.abs(near(w, 2 * Math.PI)); return d < .6 ? 'ahead' : d > 2.5 ? 'behind' : near(w, 2 * Math.PI) > 0 ? 'left' : 'right'; };
function senseName(g) {
  const of = g.focus > .4 ? 'any food' : substance(g.tune), any = g.focus > .4 ? 'bodies' : `${substance(g.tune)}-coloured bodies`, w = whither(g.angle);
  return [`taste of ${of}`, `smell of ${of} ${w}`, `strength of ${of} smell`, `${any} ${w}`, `size of ${any}`, g.reach > .5 ? `light ${w}` : 'light', 'gut', g.reach > .5 ? `warmth ${w}` : 'warmth', `current ${w}`, `rock ${w}`, 'pain', 'clock', 'kind of ground'][g.kind];
}
/* A grip or a grain, drawn as the direction it runs in. */
const hold = v => ` <svg class="hold" viewBox="0 0 16 16" role="img" aria-label="${Math.round(180 * v) % 180} degrees"><path d="M2 8h12" transform="rotate(${-180 * v} 8 8)"/></svg>`;
function actName(g) {
  const move = Math.abs(g.turn) > .28 ? (g.turn > 0 ? 'left' : 'right') : g.go > 2.3 ? 'dash' : g.go > .35 ? 'forward' : g.go < -.35 ? 'back' : '';
  const words = [move, g.feed > .3 && 'feed', g.bite > .3 && 'bite'].filter(Boolean);
  const slight = Math.abs(g.turn) > .05 && Math.abs(g.turn) <= .28 ? `, slightly ${g.turn > 0 ? 'left' : 'right'}` : '';
  const text = (words.length ? words.join(' + ') : 'rest') + slight;
  return text[0].toUpperCase() + text.slice(1);
}

/* ---------- histories and charts ---------- */
const lives = new Map();
const world = {t: [], pop: [], census: []};
function thin(h) { if (h.t.length > 480) for (const k in h) if (Array.isArray(h[k])) h[k] = h[k].filter((_, i) => i % 2 === 0 || i === h[k].length - 1); }
function record() {
  const t = tick(), a = view.agents;
  const now = new Map(), k = view.species;
  for (let i = 0; i < k.length; i += KIN) {
    const id = k[i]; now.set(id, k[i + 4]);
    if (!kin.has(id)) kin.set(id, {id, parent: k[i + 1], born: k[i + 2], hue: k[i + 6], total: 0});
    Object.assign(kin.get(id), {seen: k[i + 3], count: k[i + 4], peak: k[i + 5], largest: k[i + 7], meals: [...k.subarray(i + 8, i + 13)], plan: plan(k[i + 13], k[i + 14], k[i + 15], k[i + 16], k[i + 17], k[i + 18])});
  }
  for (const v of kin.values()) { if (!now.has(v.id)) v.count = 0; v.total += v.count; }
  world.t.push(t); world.pop.push(view.stats[2]); world.census.push(now); thin(world);
  for (let i = 0; i < view.n; i++) {
    const o = i * AGENT; let h = lives.get(a[o]);
    if (!a[o + A.now]) continue; /* not born into sensation yet */
    if (!h) lives.set(a[o], h = {t: [], F: [], n: []});
    h.t.push(t); h.F.push(a[o + A.F]); h.n.push(a[o + A.size]); thin(h);
  }
  for (const id of lives.keys()) if (!view.at.has(id) && id !== chosen?.id) lives.delete(id);
}
const hoverAt = {};
function chart(id, h, key, out, say, cut) {
  const c = $(id), w = c.clientWidth, hgt = c.clientHeight, ys = h[key], n = ys.length;
  if (!w) return;
  if (c.width !== Math.round(w * dpr) || c.height !== Math.round(hgt * dpr)) { c.width = Math.round(w * dpr); c.height = Math.round(hgt * dpr); }
  const g = c.getContext('2d');
  g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, w, hgt);
  if (!n) { $(out).textContent = ''; return; }
  /* Free energy never comes near zero, so its chart is cut to its range and labelled as such. */
  let hi = Math.max(...ys), lo = Math.min(...ys);
  if (cut) { const m = Math.max(1, (hi - lo) * .15); hi += m; lo -= m; } else { hi = Math.max(hi, 1); lo = Math.min(lo, 0); }
  const t0 = h.t[0], t1 = Math.max(h.t[n - 1], t0 + 1), X = t => 5 + (t - t0) / (t1 - t0) * (w - 10), Y = v => 5 + (hi - v) / (hi - lo) * (hgt - 10), foot = Math.round(cut ? hgt - 5 : Y(0)) + .5;
  g.strokeStyle = css(tone.line); g.lineWidth = 1;
  g.beginPath(); g.moveTo(0, foot); g.lineTo(w, foot); g.stroke();
  g.strokeStyle = css(tone.violet); g.lineWidth = 2; g.lineJoin = 'round';
  g.beginPath(); ys.forEach((y, i) => g[i ? 'lineTo' : 'moveTo'](X(h.t[i]), Y(y))); g.stroke();
  let i = n - 1;
  if (hoverAt[id] !== undefined) {
    const t = t0 + (hoverAt[id] - 5) / (w - 10) * (t1 - t0);
    i = h.t.reduce((b, x, j) => Math.abs(x - t) < Math.abs(h.t[b] - t) ? j : b, 0);
    g.strokeStyle = css(tone.soft); g.lineWidth = 1; g.beginPath(); g.moveTo(X(h.t[i]), 0); g.lineTo(X(h.t[i]), hgt); g.stroke();
  }
  if (cut) {
    g.font = '13px Barlow, system-ui, sans-serif'; g.lineWidth = 4; g.strokeStyle = css(tone.sheet); g.fillStyle = css(tone.soft);
    for (const [v, y, b] of [[hi, 2, 'top'], [lo, hgt - 8, 'bottom']]) { g.textBaseline = b; g.strokeText(v.toFixed(0), 2, y); g.fillText(v.toFixed(0), 2, y); }
  }
  g.fillStyle = css(tone.violet); g.strokeStyle = css(tone.sheet); g.lineWidth = 2;
  g.beginPath(); g.arc(X(h.t[i]), Y(ys[i]), 4.5, 0, 7); g.fill(); g.stroke();
  $(out).textContent = say(ys[i]) + (hoverAt[id] !== undefined ? `, ${when(h.t[i])}` : '');
}
for (const id of ['cF', 'cN', 'cP']) {
  $(id).addEventListener('pointermove', e => { hoverAt[id] = e.offsetX; panel(true); });
  $(id).addEventListener('pointerleave', () => { delete hoverAt[id]; panel(true); });
}
const whole = v => Math.round(v).toLocaleString('en');
const when = t => `day ${(t / DAY).toFixed(1)}`;

/* ---------- the tree of life ---------- */
const LANE = 34, LANES = 11;
let lanes = [];
/* A species is shown by its largest living member, head to the right, or by the last one there was. */
function portrait(c, s) {
  const o = view.at.get(s.largest), px = Math.round(28 * dpr);
  if (o !== undefined && (!s.cells || tick() - s.drawn > 40)) {
    const a = view.agents, from = a[o + A.from];
    s.cells = Array.from({length: a[o + A.states]}, (_, i) => [view.cells[(from + i) * CELL], view.cells[(from + i) * CELL + 1]]);
    s.limbs = view.limbs.slice(a[o + A.limb] * LIMB, (a[o + A.limb] + a[o + A.limbs]) * LIMB);
    s.reach = a[o + A.reach]; s.loose = a[o + A.loose]; s.drawn = tick();
  }
  const key = `${s.id} ${s.drawn} ${px} ${dark}`;
  if (!s.cells || c.dataset.key === key) return;
  c.dataset.key = key; c.width = c.height = px;
  const g = c.getContext('2d'), k = .47 * px / Math.max(2.4, s.reach + .3);
  g.fillStyle = g.strokeStyle = wheel(s.hue); g.lineCap = 'round';
  for (let i = 0; i < s.limbs.length; i += LIMB) { const [x, y, u, v, w] = s.limbs.subarray(i, i + LIMB); g.lineWidth = Math.max(.2 + Math.min(.9, w), 1.6 / k) * k; g.beginPath(); g.moveTo(px / 2 + x * k, px / 2 - y * k); g.lineTo(px / 2 + (x + u) * k, px / 2 - (y + v) * k); g.stroke(); }
  for (const [x, y] of s.cells) { g.beginPath(); g.arc(px / 2 + x * k, px / 2 - y * k, Math.max(.45 + .3 * (s.loose - 1), .9 / k) * k, 0, 7); g.fill(); }
}
/* The nearest ancestor that has a lane of its own. */
const stem = (s, shown) => { let p = kin.get(s.parent); for (let i = 0; p && i < 99; i++) { if (shown.has(p.id)) return p; p = kin.get(p.parent); } return null; };
const diet = m => { const [v, i] = m.map((v, i) => [v, i]).sort((a, b) => b[0] - a[0])[0], n = MEALS[i]; return v < .1 ? 'nothing yet' : v > .75 ? n : `${n} and ${MEALS[m.map((v, i) => [v, i]).sort((a, b) => b[0] - a[0])[1][1]]}`; };
/* The commonest species that lives mainly on flesh, if any. */
const hunters = () => [...kin.values()].filter(s => s.count && s.meals[3] > .5 && view.at.has(s.largest)).sort((a, b) => b.count - a.count)[0];
function tree() {
  $('hunter').hidden = !hunters();
  const all = [...kin.values()], alive = all.filter(s => s.count).sort((a, b) => b.count - a.count || b.peak - a.peak).slice(0, LANES - 2);
  /* Extinct ones are worth a lane when something living came from them. */
  const old = new Map();
  for (const s of alive) { let p = kin.get(s.parent); for (let i = 0; p && i < 99; i++) { if (!p.count && p.peak > 3) old.set(p.id, p); p = kin.get(p.parent); } }
  const pick_ = [...alive, ...[...old.values()].sort((a, b) => b.total - a.total).slice(0, LANES - alive.length)], shown = new Set(pick_.map(s => s.id));
  lanes = [];
  const walk = p => { for (const s of pick_.filter(s => (stem(s, shown)?.id ?? 0) === p).sort((a, b) => a.born - b.born)) { lanes.push(s); walk(s.id); } };
  walk(0);
  const box = $('names');
  while (box.children.length < lanes.length) box.insertAdjacentHTML('beforeend', '<button><canvas></canvas><b></b><span></span></button>');
  while (box.children.length > lanes.length) box.lastChild.remove();
  lanes.forEach((s, i) => {
    const e = box.children[i], text = nameOf(s.id), sub = s.count ? `${whole(s.count)}, ${diet(s.meals)}` : 'extinct';
    e.value = s.id; e.disabled = !s.count;
    if (e.children[1].textContent !== text) e.children[1].textContent = text;
    if (e.children[2].textContent !== sub) e.children[2].textContent = sub;
    if (e.title !== s.plan) e.title = s.plan;
    portrait(e.children[0], s);
  });
  const c = $('tree'), w = c.clientWidth, h = lanes.length * LANE, n = world.t.length;
  c.style.height = h + 'px';
  if (!w || !n) return;
  if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) { c.width = Math.round(w * dpr); c.height = Math.round(h * dpr); }
  const g = c.getContext('2d'), t0 = world.t[0], t1 = Math.max(world.t[n - 1], t0 + 1), X = t => 2 + Math.max(0, t - t0) / (t1 - t0) * (w - 6), Y = i => (i + .5) * LANE;
  g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, w, h);
  const most = Math.max(12, ...world.census.map(m => Math.max(0, ...m.values())));
  g.strokeStyle = css(tone.soft); g.lineWidth = 1.5;
  lanes.forEach((s, i) => { const p = stem(s, shown), j = p ? lanes.indexOf(p) : -1; if (j >= 0) { const x = X(s.born); g.beginPath(); g.moveTo(x, Y(j)); g.lineTo(x, Y(i)); g.stroke(); } });
  lanes.forEach((s, i) => {
    const up = [], down = [];
    for (let k = 0; k < n; k++) { const v = world.census[k].get(s.id); if (!v) continue; const z = 1 + (LANE * .5 - 3) * Math.sqrt(v / most); up.push([X(world.t[k]), Y(i) - z]); down.push([X(world.t[k]), Y(i) + z]); }
    if (!up.length) return;
    up.unshift([X(s.born), Y(i) - 1]); down.unshift([X(s.born), Y(i) + 1]);
    g.fillStyle = wheel(s.hue, s.count ? 1 : .55); g.strokeStyle = css(tone.ink, .55); g.lineWidth = 1;
    g.beginPath(); [...up, ...down.reverse()].forEach(([x, y], k) => g[k ? 'lineTo' : 'moveTo'](x, y)); g.closePath(); g.fill(); g.stroke();
  });
}
$('names').onclick = e => { const b = e.target.closest('button'), s = b && kin.get(+b.value); if (s?.count) { choose(view.at.has(s.largest) ? s.largest : null); cam.ts = Math.max(cam.ts > INSIDE ? home() : cam.ts, home()); } };

/* ---------- the panel ---------- */
const facts = (id, rows) => { const d = $(id); while (d.children.length < rows.length) d.append(Object.assign(document.createElement('div'), {innerHTML: '<dt></dt><dd></dd>'})); rows.forEach(([k, v], i) => { const e = d.children[i]; if (e.firstChild.textContent !== k) e.firstChild.textContent = k; if (e.lastChild.textContent !== v) e.lastChild.textContent = v; }); };
$('split').innerHTML = '<i></i><i></i>';
$('meals').innerHTML = '<i></i>'.repeat(5);
MEALS.forEach((m, i) => $('meals').children[i].style.background = ['var(--alga)', 'var(--rot)', 'var(--mat)', 'var(--stain)', 'var(--sun)'][i]);
let founders = [];
/* The first cell that a genome has most in common with. */
const strange = (g, f) => TRAITS.reduce((d, [, size, ratio], i) => d + Math.min(2, (i ? (ratio ? Math.abs(Math.log(g.traits[i] / f.traits[i])) : Math.abs(g.traits[i] - f.traits[i])) : Math.abs(near(g.traits[0] - f.traits[0], 1))) / size), 0) + 2 * f.shoots.filter(x => !g.shoots.some(y => y.id === x.id)).length;
const origin = g => founders.reduce((b, f) => strange(g, f) < strange(g, b) ? f : b);
const figure = v => typeof v === 'string' ? v : v >= 20 ? whole(v) : v >= 1 ? v.toFixed(1) : v.toFixed(2);
function genes() {
  const g = mind.genes, founder = origin(g), own = list => new Set(list.map(x => x.id)), old = own(founder.senses);
  $('acts').innerHTML = g.names.map((n, i) => `<div class="act"><b>${n}${g.acts[i].feed > .3 ? hold(g.acts[i].grip) : ''}</b><u><i></i></u><span></span></div>`).join('');
  const fresh = g.senses.filter(x => !old.has(x.id));
  $('sensed').textContent = `${g.senses.length}${fresh.length ? `, ${fresh.length} new` : ''}`;
  const tally = new Map();
  for (const x of g.senses) { const n = senseName(x), was = tally.get(n) || [0, false]; tally.set(n, [was[0] + 1, was[1] || !old.has(x.id)]); }
  $('senses').innerHTML = [...tally].map(([n, [k, isNew]]) => `<li${isNew ? ' class="new"' : ''}>${n}${k > 1 ? ` ×${k}` : ''}</li>`).join('');
  const moved_ = TRAITS.map(([name, size, ratio], i) => { const [a, b] = [founder.traits[i], g.traits[i]], d = i ? (ratio ? Math.abs(Math.log(b / a)) : Math.abs(b - a)) / size : 0; return [d, name, a, b]; }).filter(x => x[0] > .3).sort((a, b) => b[0] - a[0]).slice(0, 7);
  if (founder.plan !== g.plan) moved_.unshift([9, 'body', founder.plan, g.plan]);
  $('since').textContent = `Changed since the first ${founder.plan}`;
  $('plan').textContent = `Body plan: ${g.plan}${g.shoots.length > 1 ? `, ${g.shoots.length} orders of branching` : ''}`;
  $('changed').innerHTML = moved_.length ? moved_.map(([, name, a, b]) => `<div><dt>${name}</dt><dd>${figure(a)} <span aria-label="to">→</span> ${figure(b)}</dd></div>`).join('') : '<div><dt>Nothing much yet. It is close to the first cell.</dt></div>';
}
let panelAt = 0;
function panel(force) {
  const now = performance.now();
  if (!force && now - panelAt < 120) return;
  panelAt = now;
  const s = view.stats;
  const many = [...kin.values()].filter(v => v.count).length;
  $('census').textContent = growing ? `Day ${Math.floor(s[0] / DAY) + 1}, time-lapse of the first generation` : `Day ${Math.floor(s[0] / DAY) + 1}, ${whole(s[2])} ${s[2] === 1 ? 'organism' : 'organisms'} of ${many} species`;
  $('one').hidden = !chosen; $('all').hidden = !!chosen;
  if (!chosen) {
    facts('facts', [['Generation', whole(s[11])], ['Season', s[1] > .5 ? 'north warm' : s[1] < -.5 ? 'south warm' : 'even'], ['Largest', whole(s[4]) + ' cells'], ['Born', whole(s[7])], ['Starved', whole(s[8])], ['Eaten', whole(s[9])], ...(s[12] ? [['Dice-rollers', whole(s[12])]] : [])]);
    tree();
    chart('cP', world, 'pop', 'popnow', whole);
    return;
  }
  const o = view.at.get(chosen.id), a = view.agents, h = lives.get(chosen.id) || {t: [], F: [], n: []};
  if (o === undefined) {
    const next = relative();
    $('plan').textContent = '';
    $('kin').textContent = `Died on day ${(chosen.seen / DAY + 1).toFixed(0)}, aged ${chosen.age} ticks. ` + (next === null ? 'Its species has ended.' : 'Its species lives on.');
    $('dive').textContent = next === null ? 'Back to world' : 'Follow a relative';
    { chart('cF', h, 'F', 'fnow', v => v.toFixed(1) + ' nats per tick', true); chart('cN', h, 'n', 'nnow', v => whole(v) + ' cells'); }
    return;
  }
  chosen.seen = s[0]; chosen.age = a[o + A.age];
  const d = mind.detail, levels = mind.levels;
  if (chosen.read !== chosen.id) { chosen.read = chosen.id; genes(); }
  const tied = a[o + A.tie] ? '. Still attached to its mother' : '';
  $('kin').textContent = a[o + A.flags] & 16 ? 'Perceives and learns, but acts by dice' : a[o + A.gen] ? `No. ${whole(chosen.id)}, generation ${a[o + A.gen]}, child of no. ${whole(a[o + A.parent])}${tied}` : `No. ${whole(chosen.id)}, settled as a spore that knew nothing`;
  $('dive').textContent = cam.ts > INSIDE ? 'Step back out' : 'Look inside';
  facts('body', [['Cells', whole(a[o + A.size])], ['Levels', String(a[o + A.depth])], ['Energy', Math.round(a[o + A.energy] * 100) + '%'], ['Age in ticks', whole(a[o + A.age])], ['Young', whole(a[o + A.young])], ['Of its kind', whole(kin.get(a[o + A.kind])?.count ?? 1)], ...(mind.genes.acts.some(g => g.feed > .3) && d[10] > 0 ? [['Gets food open', Math.round(d[10] * 100) + '%'], ['Ground', KIND_OF_GROUND[d[11]]]] : [])]);
  $('here').hidden = !mind.genes.acts.some(g => g.feed > .3);
  $('here').innerHTML = `Food here opens along${hold(Math.round(s[LOCKS + d[11]] * 60) / 60)}. It cannot see that, and has to find out by trying.`;
  const eaten = mind.genes.meals, all = eaten.reduce((x, y) => x + y, 0);
  $('meals').hidden = !all;
  eaten.forEach((v, i) => { $('meals').children[i].style.flex = v / (all || 1) + 1e-4; $('meals').children[i].hidden = v < .01 * all; });
  $('lives').textContent = all ? eaten.map((v, i) => [v / all, MEALS[i]]).filter(x => x[0] >= .01).sort((x, y) => y[0] - x[0]).map(([v, n]) => `${n} ${Math.round(100 * v)}%`).join(', ') : 'nothing yet';
  { chart('cF', h, 'F', 'fnow', v => v.toFixed(1) + ' nats per tick', true); chart('cN', h, 'n', 'nnow', v => whole(v) + ' cells'); }
  const cx = Math.max(0, d[1]), un = Math.max(0, d[2]);
  $('split').children[0].style.flex = cx + .001; $('split').children[1].style.flex = un + .001;
  $('split').title = `Complexity ${cx.toFixed(1)}, inaccuracy ${un.toFixed(1)} nats`;
  $('next').textContent = d[8] < 1 ? '' : `A candidate for level ${levels.length + 1} is listening. It joins the body at +6 nats of evidence and has ${d[7] < 0 ? '−' : '+'}${Math.abs(d[7]).toFixed(1)}.`;
  const least = Math.min(...[...$('acts').children].map((_, u) => d[16 + 6 * u]));
  [...$('acts').children].forEach((e, u) => {
    const q = d.subarray(12 + 6 * u, 18 + 6 * u);
    if (q.length < 6) return;
    e.classList.toggle('now', a[o + A.action] === u);
    e.children[1].firstChild.style.width = clamp(q[5] * 100, 0, 100) + '%';
    const more = q[4] - least;
    e.children[2].textContent = more < .05 ? 'least' : '+' + (more < 9.95 ? more.toFixed(1) : whole(more));
  });
}
function relative() {
  let best = null, size = 0; const a = view.agents;
  for (let i = 0; i < view.n; i++) { const o = i * AGENT; if (a[o + A.kind] === chosen.kind && a[o + A.size] > size) { size = a[o + A.size]; best = a[o]; } }
  return best;
}
function inspect() {
  mind = null;
  if (!chosen || !sim.pm_inspect(chosen.id)) return;
  const genes = readGenome(buffer(7).slice());
  mind = {genes, stride: genes.senses.length + EXTRA, detail: buffer(3).slice(), fields: buffer(4).slice(), levels: buffer(5).slice()};
}
function choose(id) {
  /* Its mind may have moved on since the last picture was taken. */
  snapshot();
  const o = view.at.get(id);
  hoverCell = -1; $('tip').hidden = true;
  if (id === null || o === undefined) { chosen = null; mind = null; if (cam.ts > INSIDE) cam.ts = home(); panel(true); return; }
  const a = view.agents;
  chosen = {id, kind: a[o + A.kind], age: a[o + A.age], seen: tick()};
  $('name').textContent = a[o + A.flags] & 16 ? 'Dice-roller' : nameOf(chosen.kind);
  cam.follow = true;
  inspect(); panel(true); $('panel').scrollTop = 0;
}
$('close').onclick = () => choose(null);
$('hunter').onclick = () => { const s = hunters(); if (s) { choose(s.largest); cam.ts = Math.max(cam.ts > INSIDE ? home() : cam.ts, home()); } };
$('big').onclick = () => {
  let best = null, size = 0;
  for (let i = 0; i < view.n; i++) { const o = i * AGENT; if (view.agents[o + A.size] > size) { size = view.agents[o + A.size]; best = view.agents[o]; } }
  if (best !== null) choose(best);
};
$('dive').onclick = () => {
  if (!view.at.has(chosen.id)) return choose(relative());
  if (cam.ts > INSIDE) { cam.ts = home() * 1.6; }
  else {
    const R = view.agents[view.at.get(chosen.id) + A.reach] + .5;
    cam.ts = clamp(Math.min(vw, vh - (vw < 560 ? 130 : 70)) * .47 / R, 62, NEAREST);
    cam.follow = true;
    if (speed > 1) setSpeed(1);
  }
  panel(true);
};

/* ---------- controls ---------- */
let playing = true, speed = 1, tool = 'Look';
const setPlay = on => { playing = on; $('play').setAttribute('aria-label', on ? 'Pause' : 'Play'); $('play').innerHTML = on ? '<svg viewBox="0 0 20 20"><path d="M5 3h3.6v14H5zM11.4 3H15v14h-3.6z"/></svg>' : '<svg viewBox="0 0 20 20"><path d="M5 2.6 17 10 5 17.4z"/></svg>'; };
const press = (box, value) => { for (const b of box.children) b.setAttribute('aria-pressed', b.value === String(value)); };
const setSpeed = v => { speed = v; press($('speed'), v); };
const setTool = v => { tool = v; press($('tool'), v); ink.classList.toggle('aim', v !== 'Look'); };
for (const [v, label, long] of [[1, '1×', 'Normal speed'], [3, '3×', 'Three times'], [10, '10×', 'Ten times'], [1e4, 'Max', 'As fast as possible']]) $('speed').insertAdjacentHTML('beforeend', `<button value="${v}" id="speed${v}" aria-label="${long}">${label}</button>`);
for (const [v, long] of [['Look', 'Click to follow an organism'], ['Feed', 'Click to scatter algae'], ['Rock', 'Drag to build a reef, or to clear one away'], ['Vent', 'Click to open a warm vent'], ['Spore', 'Click to settle one of the five first cells'], ['Dice', 'Click to settle one that acts at random']]) $('tool').insertAdjacentHTML('beforeend', `<button value="${v}" id="tool${v}" title="${long}">${v}</button>`);
$('speed').onclick = e => { if (e.target.value) { setSpeed(+e.target.value); setPlay(true); } };
$('tool').onclick = e => { if (e.target.value) setTool(e.target.value); };
$('play').onclick = () => setPlay(!playing);
$('in').onclick = () => zoom(1.6); $('out').onclick = () => zoom(1 / 1.6);
const RULES = [['sun', 0, 'sunv'], ['curious', 1, 'curv'], ['mutate', 4, 'mutv']];
for (const [id, k, out] of RULES) $(id).oninput = () => { sim.pm_rule(k, +$(id).value); $(out).textContent = (+$(id).value).toFixed(1); };
$('grow').onchange = e => sim.pm_rule(2, e.target.checked ? 1 : 0);
$('breed').onchange = e => sim.pm_rule(3, e.target.checked ? 1 : 0);
$('fresh').onsubmit = e => { e.preventDefault(); begin(parseInt($('seed').value, 10) >>> 0); };
$('how').onclick = () => { $('about').showModal(); legend(); };
$('about').onclick = e => { if (e.target === $('about')) $('about').close(); };

const least = () => Math.max(vw / W, vh / H);
const home = () => Math.max(least(), 8);
function zoom(k, x = vw / 2, y = vh / 2) {
  const s = clamp(cam.ts * k, least(), NEAREST);
  if (!(chosen && cam.follow)) { cam.tx += (x - vw / 2) * (1 / cam.ts - 1 / s); cam.ty -= (y - vh / 2) * (1 / cam.ts - 1 / s); }
  cam.ts = s;
  /* Zooming deep into a body opens it. */
  if (!chosen && s > INSIDE) { const id = under(vw / 2, vh / 2, 6); if (id !== null) choose(id); }
}
function under(x, y, slack = 1.2) {
  const wx = cam.x + (x - vw / 2) / cam.s, wy = cam.y - (y - vh / 2) / cam.s, a = view.agents;
  let best = null, least_ = 1e9;
  for (let i = 0; i < view.n; i++) {
    const o = i * AGENT, dx = near(wx - a[o + A.x], W), dy = near(wy - a[o + A.y], H), far = Math.max(slack, 14 / cam.s);
    if (Math.hypot(dx, dy) > a[o + A.reach] + far) continue;
    /* The nearest cell counts, not the middle: there may be nothing at the middle of a ring. */
    const u = Math.cos(a[o + A.h]), v = Math.sin(a[o + A.h]), x_ = dx * u + dy * v, y_ = dy * u - dx * v, c = view.cells, from = a[o + A.from];
    let d = a[o + A.states] ? 1e9 : Math.hypot(dx, dy);
    for (let k = from * CELL; k < (from + a[o + A.states]) * CELL; k += CELL) d = Math.min(d, Math.hypot(c[k] - x_, c[k + 1] - y_) - .5);
    if (d < far && d < least_) { least_ = d; best = a[o]; }
  }
  return best;
}
const point = e => [mod(cam.x + (e.offsetX - vw / 2) / cam.s, W), mod(cam.y - (e.offsetY - vh / 2) / cam.s, H)];
let mason = null;
function lay(e) {
  const [x, y] = point(e);
  if (Math.hypot(near(x - mason.x, W), near(y - mason.y, H)) < 1.5) return;
  mason.x = x; mason.y = y; sim.pm_touch(mason.what, x, y); snapshot(); painted = -1;
}
const fingers = new Map(); let moved = 0, spread = 0;
ink.addEventListener('pointerdown', e => { ink.setPointerCapture(e.pointerId); fingers.set(e.pointerId, [e.offsetX, e.offsetY]); if (fingers.size === 1) moved = 0; spread = 0; if (tool === 'Rock' && !growing) { const [x, y] = point(e); mason = {what: sim.pm_rock(x, y) ? 4 : 3, x: 1e9, y: 0}; lay(e); } });
ink.addEventListener('pointermove', e => {
  pointer = [e.offsetX, e.offsetY];
  const was = fingers.get(e.pointerId);
  if (!was) return hover();
  const dx = e.offsetX - was[0], dy = e.offsetY - was[1];
  fingers.set(e.pointerId, pointer);
  moved += Math.hypot(dx, dy);
  if (fingers.size === 2) {
    const [p, q] = [...fingers.values()], d = Math.hypot(p[0] - q[0], p[1] - q[1]);
    if (spread) zoom(d / spread, (p[0] + q[0]) / 2, (p[1] + q[1]) / 2);
    spread = d; moved = 99;
  } else if (mason) lay(e);
  else if (moved > 6) { cam.follow = false; cam.tx = cam.x -= dx / cam.s; cam.ty = cam.y += dy / cam.s; }
});
const lift = e => {
  const tapped = fingers.delete(e.pointerId) && moved <= 6 && e.type === 'pointerup' && !fingers.size;
  spread = 0;
  if (mason) { mason = null; return; }
  if (!tapped) return;
  if (growing) { growing = 1; return; }
  if (tool === 'Look') { const id = under(e.offsetX, e.offsetY); if (chosen && cam.s > INSIDE && id === chosen.id) { pointer = [e.offsetX, e.offsetY]; hover(); } else if (id !== null || cam.s <= INSIDE) choose(id); }
  else { sim.pm_touch({Feed: 0, Spore: 1, Dice: 2, Vent: 5}[tool], ...point(e)); snapshot(); painted = -1; inspect(); }
};
ink.addEventListener('pointerup', lift); ink.addEventListener('pointercancel', lift);
ink.addEventListener('pointerleave', () => { pointer = null; hoverCell = -1; $('tip').hidden = true; });
ink.addEventListener('wheel', e => { e.preventDefault(); zoom(Math.exp(-e.deltaY * (e.deltaMode ? .05 : .0016)), e.offsetX, e.offsetY); }, {passive: false});
function hover() {
  hoverCell = -1;
  if (pointer && mind && lastSpots.length) { const r = .31 * cam.s; hoverCell = lastSpots.findIndex(([x, y]) => Math.hypot(x - pointer[0], y - pointer[1]) < r); }
  const tip = $('tip');
  tip.hidden = hoverCell < 0;
  if (hoverCell < 0) { ink.style.cursor = tool === 'Look' && pointer && under(...pointer) !== null ? 'pointer' : ''; return; }
  tip.textContent = describe(hoverCell);
  tip.style.left = clamp(pointer[0] + 18, 8, vw - tip.offsetWidth - 8) + 'px';
  tip.style.top = clamp(pointer[1] + 18, 8, vh - tip.offsetHeight - 8) + 'px';
}
addEventListener('keydown', e => {
  if ($('about').open || e.ctrlKey || e.metaKey || e.altKey || /INPUT/.test(e.target.tagName)) return;
  const pan = 60 / cam.s, k = e.key;
  if (k === ' ' && e.target.tagName !== 'BUTTON') setPlay(!playing);
  else if (k === '+' || k === '=') zoom(1.4);
  else if (k === '-') zoom(1 / 1.4);
  else if (k === 'Escape') choose(null);
  else if (k.startsWith('Arrow') && document.activeElement === ink) { cam.follow = false; cam.tx += k === 'ArrowRight' ? pan : k === 'ArrowLeft' ? -pan : 0; cam.ty += k === 'ArrowUp' ? pan : k === 'ArrowDown' ? -pan : 0; }
  else return;
  e.preventDefault();
});

/* ---------- the picture in "How it works" ---------- */
function legend() {
  const c = $('legend'), w = c.clientWidth, h = c.clientHeight, g = c.getContext('2d');
  c.width = w * dpr; c.height = h * dpr; g.setTransform(dpr, 0, 0, dpr, 0, 0);
  const r = Math.min(h / 11.6, w / 17), cx = r * 4.8, cy = h / 2, step = r * 2.06, spots = [];
  for (let q = -2; q <= 2; q++) for (let s = -2; s <= 2; s++) if (Math.abs(q + s) <= 2 && Math.hypot(q + s / 2, s * .87) < 1.8) spots.push([cx + (q + s / 2) * step, cy + s * step * .87]);
  const hue = dark ? ['#5b3f72', '#d9b7ee', '#3a2550'] : ['#e3c4ea', '#7c4a94', '#f0dff4'];
  const ball = (x, y, R, f) => { g.fillStyle = f; g.beginPath(); g.arc(x, y, R, 0, 7); g.fill(); };
  for (const [x, y] of spots) ball(x, y, r * 1.55, hue[1]);
  for (const [x, y] of spots) ball(x, y, r * 1.45, hue[0]);
  const L = [[2, 'lit: where it believes it is'], [5, 'bright: a state it wants to be in'], [9, 'dark: a state it avoids'], [12, 'ring: the slow context it is in']].filter(([i]) => spots[i]);
  spots.forEach(([x, y], i) => {
    const good = i === L[1]?.[0] ? 1 : i === L[2]?.[0] ? 0 : .35 + .3 * ((i * 37 % 10) / 10);
    const v = dark ? 60 + 170 * good : 150 + 100 * good;
    ball(x, y, r, `rgb(${v} ${v * .86} ${v * 1.02})`);
    ball(x, y, r * .3, i === L[0][0] ? css(tone.lit) : css(tone.violet, .7));
    if (i === L[0][0]) { ball(x, y, r * .5, css(tone.lit)); }
  });
  g.strokeStyle = css(tone.ink, .6); g.lineWidth = 1.5; g.beginPath(); const v = [cx + step * .75, cy + step * .43]; g.lineWidth = 2.5; g.strokeStyle = css(tone.lit); g.arc(v[0], v[1], r * 1.75, 0, 7); g.stroke();
  g.font = `500 ${w < 420 ? 14 : 16}px Barlow, system-ui, sans-serif`; g.textBaseline = 'middle';
  const x0 = cx + r * 5.6, order = [L[1], L[2], L[3], L[0]].filter(Boolean);
  order.forEach(([i, text], k) => {
    const y = h * (k + .6) / (order.length + .2), [sx, sy] = i === L[3]?.[0] ? [v[0] + r * 1.75, v[1]] : [spots[i][0], spots[i][1]];
    g.strokeStyle = css(tone.ink); g.lineWidth = 1; g.beginPath(); g.moveTo(sx, sy); g.lineTo(x0 - 6, y); g.stroke();
    g.fillStyle = css(tone.ink);
    if (w >= 420) g.fillText(text, x0, y); else { const [a, b] = text.split(': '); g.fillText(a, x0, y - 8); g.fillStyle = css(tone.soft); g.fillText(b, x0, y + 9); }
  });
}

/* ---------- running ---------- */
let growing = 0, rushed = 0, owed = 0, last = 0, recorded = 0;
function begin(s) {
  seed = s; $('seed').value = s;
  sim.pm_new(seed, 44, ['first', 'evolved', 'shapes'].indexOf($('from').value));
  for (const [id, k] of RULES) sim.pm_rule(k, +$(id).value);
  sim.pm_rule(2, $('grow').checked ? 1 : 0); sim.pm_rule(3, $('breed').checked ? 1 : 0);
  lives.clear(); kin.clear(); world.t = []; world.pop = []; world.census = []; recorded = 0; painted = -1; worlds++; grain = [];
  chosen = mind = null; owed = busy = 0; ready = false;
  growing = 1000; rushed = performance.now();
  snapshot(); record();
  Object.assign(cam, {tx: W / 2, ty: H / 2, x: W / 2, y: H / 2, s: least(), ts: least(), follow: true});
  setPlay(true); setSpeed(1); panel(true);
}
function resize() {
  dpr = Math.min(devicePixelRatio || 1, 2.5);
  vw = stage.clientWidth; vh = stage.clientHeight;
  for (const c of [glc, ink]) { c.width = Math.round(vw * dpr); c.height = Math.round(vh * dpr); }
  cam.ts = clamp(cam.ts, least(), NEAREST); cam.s = clamp(cam.s, least(), NEAREST);
}
/* Births stop at as many organisms as this machine can carry, which is as many as can think within
   30 ms. That is longer than a frame, so they think in slices while their last move is still being shown. */
const MINDS = 6;
let cost = 0, busy = 0, ready = false;
function afford(ms) {
  cost += (ms - cost) * .02;
  const n = buffer(2)[2];
  if (n > 40) sim.pm_rule(5, clamp(Math.round(n * 30 / cost), 80, 240));
}
function frame(now) {
  const dt = Math.min(.1, (now - last) / 1000 || 0); last = now;
  if (playing) {
    owed = growing ? 1e4 : Math.min(owed + dt * TICKS_PER_SECOND * speed, 1e4);
    let stepped = false, steps = 0; const begun = performance.now(), until = begun + (growing ? 45 : speed > 100 ? 28 : owed >= 1 ? 14 : 7);
    while ((owed >= 1 || !ready) && performance.now() < until) {
      if (!ready) { ready = !!sim.pm_think(MINDS); continue; }
      sim.pm_step(); owed--; steps++; stepped = true; ready = false;
      if (growing && performance.now() - rushed > 6000) growing = 1;
      if (growing && !--growing) { owed = 0; snapshot(); arrive(); break; }
      if (++recorded % 10 === 0) { snapshot(); record(); }
    }
    busy += performance.now() - begun;
    if (steps) { afford(busy / steps); busy = 0; }
    /* A slow machine drops time instead of falling ever further behind. */
    owed = Math.min(owed, 1);
    if (stepped) { snapshot(); inspect(); }
  }
  const t = speed > 100 || growing ? 1 : clamp(owed, 0, 1);
  const o = chosen ? view.at.get(chosen.id) : undefined;
  const ease = calm.matches ? 1 : 1 - Math.exp(-dt * 5);
  if (o !== undefined && cam.follow) { const p = pose(o, t); cam.tx = p.x; cam.ty = p.y - (vw < 560 ? 34 : 20) / cam.s; }
  cam.s = Math.exp(mix(Math.log(cam.s), Math.log(cam.ts), ease));
  const pull = o !== undefined && cam.follow && cam.s > INSIDE ? 1 - (1 - ease) ** 3 : ease;
  cam.x += near(cam.tx - cam.x, W) * pull; cam.y += near(cam.ty - cam.y, H) * pull;
  draw(t, now / 1000, playing ? dt * TICKS_PER_SECOND * speed : 0); drawInk(t, now / 1000); panel();
  if (hoverCell >= 0 && pointer) hover();
  requestAnimationFrame(frame);
}
/* The first generation is grown; settle on the member with the most to see: many cells, far apart. */
function arrive() {
  const a = view.agents;
  let best = -1, most = 0;
  for (let o = 0; o < a.length; o += AGENT) { const v = a[o + A.reach] * Math.sqrt(a[o + A.states]); if (v > most) [best, most] = [a[o], v]; }
  if (best >= 0) choose(best); else $('big').click();
  cam.ts = home() * 1.3;
}
async function start(saved) {
  try {
    if (!gl) throw Error('This page needs WebGL 2, which this browser does not offer.');
    sim = (await WebAssembly.instantiate(bytes, {})).instance.exports;
    setupGL();
  } catch (e) { $('fault').hidden = false; $('fault').textContent = 'The simulator could not start. ' + e.message; return; }
  readTheme(); resize();
  new ResizeObserver(resize).observe(stage);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', readTheme);
  new MutationObserver(readTheme).observe(document.documentElement, {attributes: true, attributeFilter: ['data-theme']});
  glc.addEventListener('webglcontextlost', e => e.preventDefault());
  glc.addEventListener('webglcontextrestored', setupGL);
  setTool('Look');
  sim.pm_new(1, 5, 0); sim.pm_step(); sim.pm_snapshot();
  founders = [0, 1, 2, 3, 4].map(i => { sim.pm_inspect(buffer(0)[i * AGENT]); return readGenome(buffer(7).slice()); });
  if (saved?.from) $('from').value = saved.from;
  begin(saved?.seed ?? 7);
  requestAnimationFrame(frame);
}
const hot = window.claude?.hot;
hot?.snapshot?.(() => ({seed, from: $('from').value}));
if (hot?.ready) hot.ready(start); else start();
}
