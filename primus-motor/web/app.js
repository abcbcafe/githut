{
'use strict';
/* The page. Data flows one way:
   wasm step -> pm_snapshot -> flat f32 buffers -> instances -> pixels, and
   pm_inspect -> the panel and the drawing inside one body.
   The strides are the contract with src/web.rs. */
const W = 192, H = 120, DAY = 900, AGENT = 24, CELL = 10, FIELD = 20;
const TICKS_PER_SECOND = 8, INSIDE = 45, NEAREST = 190;
const ACTIONS = ['Rest', 'Forward', 'Left', 'Right', 'Feed', 'Dash'];
const A = {id: 0, x: 1, y: 2, h: 3, px: 4, py: 5, ph: 6, r: 7, hue: 8, energy: 9, size: 10, depth: 11, F: 12,
  action: 13, from: 14, count: 15, flags: 16, gen: 17, line: 18, age: 19, now: 20, parent: 21, states: 22};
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
  view.food = buffer(6);
  view.n = view.agents.length / AGENT;
  view.at = new Map();
  for (let i = 0; i < view.n; i++) view.at.set(view.agents[i * AGENT], i * AGENT);
}
const tick = () => view.stats[0];
const lit = () => view.stats[1];

/* ---------- names ---------- */
const dice = n => { let s = (n + 1) * 2654435761 >>> 0; return k => { s ^= s << 13; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s % k; }; };
const pick = (r, list) => list[r(list.length)];
const HEAD = 'Vor Lim Pal Nem Cor Tel Mir Osc Ryn Hal Sel Dor Fus Ael Pher Gly Tham Ver Bal Cym'.split(' ');
const MID = 'i o a u e ar in ol ur'.split(' '), TAIL = 'na ra la mia sta tis dra nella phora cula'.split(' ');
const KIND = 'lutea vagans minor pigra errans curva tenax dulcis obscura lenta velox parva mira sapiens cauta serena avida patula'.split(' ');
function nameOf(line, id, rolls) {
  const g = dice(line * 7 + 3), s = dice(id * 13 + 5);
  return (rolls ? 'Alea' : pick(g, HEAD) + pick(g, MID) + pick(g, TAIL)) + ' ' + pick(s, KIND);
}

/* ---------- colour ---------- */
const probe = document.createElement('i');
probe.hidden = true;
document.body.append(probe);
let tone = {}, dark = false;
function readTheme() {
  const get = v => { probe.style.color = v; return getComputedStyle(probe).color.match(/[\d.]+/g).slice(0, 3).map(Number); };
  for (const k of ['slide', 'sheet', 'ink', 'soft', 'line', 'stain', 'violet', 'alga']) tone[k] = get(`var(--${k})`);
  dark = tone.slide[0] < 128;
  tone.lit = dark ? [255, 224, 138] : [200, 0, 62];
}
const css = (c, a = 1) => `rgb(${c[0]} ${c[1]} ${c[2]} / ${a})`;

/* ---------- drawing the world ---------- */
const stage = $('stage'), glc = $('gl'), ink = $('ink'), pen = ink.getContext('2d');
const gl = glc.getContext('webgl2', {antialias: false, alpha: false});
let field, bodies, dpr = 1, vw = 1, vh = 1;
const cam = {x: W / 2, y: H / 2, s: 9, tx: W / 2, ty: H / 2, ts: 9, follow: true};

const FIELD_FRAG = `#version 300 es
precision highp float;
uniform vec2 cam, half_; uniform float scale, light, dark;
uniform vec3 slide, alga; uniform sampler2D food;
out vec4 o;
vec3 hash(vec2 p){ vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973)); q+=dot(q,q.yxz+33.33); return fract((q.xxy+q.yzz)*q.zyx); }
void main(){
  vec2 at=(gl_FragCoord.xy-half_)/scale, w=cam+at;
  vec2 size=vec2(${W}.,${H}.);
  float n=texture(food,w/size).r;
  vec3 c=mix(slide,mix(slide,alga,dark>.5?.36:.42),smoothstep(0.,.9,n));
  const float g=.5;
  vec2 cell=floor(w/g);
  float cover=0., deep=0.;
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
    vec2 q=cell+vec2(x,y);
    vec3 h=hash(mod(q,size/g));
    vec2 p=(q+.5+(h.xy-.5)*.7)*g;
    float have=texture(food,p/size).r;
    float r=g*.62*sqrt(max(0.,have-.18*h.z))*mix(.55,1.,h.z);
    float d=length(w-p), a=clamp((r-d)*scale+.5,0.,1.)*step(.02,r);
    cover=max(cover,a*mix(.45,.95,h.z));
    deep=max(deep,a*smoothstep(.75,.35,d/max(r,.001))*step(6.,r*scale));
  }
  vec3 leaf=dark>.5?alga*.86:alga;
  c=mix(c,leaf,cover*(dark>.5?.62:.6));
  c=mix(c,dark>.5?leaf*1.15:leaf*.72,deep*.5);
  c*=mix(dark>.5?vec3(.80,.80,.92):vec3(.90,.87,.965),vec3(1),light);
  c*=1.-(dark>.5?.16:.06)*smoothstep(.55,1.15,length((gl_FragCoord.xy-half_)/half_)*.8);
  o=vec4(c,1);
}`;
const BODY_VERT = `#version 300 es
precision highp float;
in vec2 corner; in vec4 place, look;
uniform vec2 cam, half_; uniform float scale;
out vec2 uv; out float rpx; flat out vec4 v; flat out float kind;
void main(){
  kind=place.w; v=look; rpx=place.z*scale; uv=corner*(1.+1.5/max(rpx,.5));
  gl_Position=vec4((place.xy-cam+uv*place.z)*scale/half_,0,1);
}`;
const BODY_FRAG = `#version 300 es
precision highp float;
in vec2 uv; in float rpx; flat in vec4 v; flat in float kind;
uniform float dark, light; uniform vec3 lit;
out vec4 o;
vec3 lch(float L,float C,float turn){
  float h=turn*6.28318, a=C*cos(h), b=C*sin(h);
  vec3 m=vec3(L+.3963377774*a+.2158037573*b,L-.1055613458*a-.0638541728*b,L-.0894841775*a-1.2914855480*b); m=m*m*m;
  vec3 r=mat3(4.0767416621,-1.2684380046,-.0041960863,-3.3077115913,2.6097574011,-.7034186147,.2309699292,-.3413193965,1.7076147010)*m;
  r=clamp(r,0.,1.); return mix(12.92*r,1.055*pow(r,vec3(1./2.4))-.055,step(.0031308,r));
}
void main(){
  /* v: hue, belief or age, value, plainness (dice rollers are unstained) */
  float d=length(uv), a=clamp((1.-d)*rpx+.5,0.,1.);
  float turn=(248.+142.*v.x)/360., C=1.-.85*v.w;
  bool night=dark>.5;
  vec3 rim=night?lch(.80,.11*C,turn):lch(.43,.15*C,turn);
  vec3 plasm=night?lch(.36,.09*C,turn):lch(.84,.075*C,turn);
  vec3 c; 
  if(kind<.5) c=mix(rim,vec3(.86,.05,.10),v.y);
  else if(kind<1.5) c=plasm;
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
  else { a=pow(max(0.,1.-d),1.6)*v.y*.8; c=lit; }
  c*=mix(night?.80:.90,1.,light);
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
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.REPEAT], [gl.TEXTURE_WRAP_T, gl.REPEAT], [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
}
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
/* Contexts are tissue too: a body that carries them is swollen, with room between its cells. */
const swell = o => Math.min(1.42, Math.sqrt(view.agents[o + A.count] / Math.max(1, view.agents[o + A.states])));
const WAG = [.35, 1, .8, .8, .3, 2];
function drawAgent(o, x, y, h, t, clock) {
  const a = view.agents, c = view.cells, hue = a[o + A.hue], flags = a[o + A.flags], plain = flags & 16 ? 1 : 0, bitten = flags & 4 ? .9 : 0;
  const ch = Math.cos(h), sh = Math.sin(h), from = a[o + A.from], n = a[o + A.count], R = a[o + A.r];
  const k_ = swell(o), wag = calm.matches ? 0 : WAG[a[o + A.action]], phase = clock * (3 + 5 * wag) + a[o];
  /* Flagellum: a travelling wave behind the body. */
  let nose = 0, rump = 0;
  for (let i = 0; i < a[o + A.states]; i++) { const k = (from + i) * CELL; if (Math.abs(c[k + 1]) < .7) { nose = Math.max(nose, c[k] * k_); rump = Math.min(rump, c[k] * k_); } }
  const beads = Math.round(clamp(18 + cam.s * .5, 18, 90)), len = .9 + R * .9;
  for (let i = beads; i > 0; i--) {
    const u = i / beads, bx = rump - .2 - len * u, by = Math.sin(phase - u * 7) * u * (.16 + .13 * R) * (.4 + wag * .6);
    put(x + bx * ch - by * sh, y + bx * sh + by * ch, .05 + (.07 + .015 * R) * (1 - u), 0, hue, bitten, 0, plain);
  }
  const spots = [];
  for (let i = 0; i < n; i++) {
    const k = (from + i) * CELL, bx = k_ * mix(c[k + 2], c[k], t), by = k_ * mix(c[k + 3], c[k + 1], t);
    spots.push(x + bx * ch - by * sh, y + bx * sh + by * ch);
  }
  const states = a[o + A.states], tight = Math.max(1.4 / cam.s, .07);
  const born = i => Math.min(1, .35 + (c[(from + i) * CELL + 9] + t) / 12);
  for (let i = 0; i < states; i++) put(spots[2 * i], spots[2 * i + 1], .3 * born(i) + .2 * k_ + tight, 0, hue, bitten, 0, plain);
  if (!states) { put(x, y, .5 + tight, 0, hue, 0, 0, plain); put(x, y, .5, 1, hue, 0, 0, plain); return; } /* a spore before its first sensation */
  put(x + (nose + .44) * ch, y + (nose + .44) * sh, .15 + .025 * R, 0, hue, bitten, 0, plain);
  for (let i = 0; i < states; i++) put(spots[2 * i], spots[2 * i + 1], .3 * born(i) + .2 * k_, 1, hue, 0, 0, plain);
  for (let i = 0; i < states; i++) { const k = (from + i) * CELL; put(spots[2 * i], spots[2 * i + 1], c[k + 4] * born(i), 2, hue, c[k + 5], c[k + 6], plain); }
  for (let i = states; i < n; i++) {
    const k = (from + i) * CELL, on = clamp((c[k + 5] - .05) / .25, 0, 1), at = c[k + 8] * 2.4;
    /* Many contexts share a centre, so granules are scattered around it. */
    put(spots[2 * i] + (1 - on) * .42 * Math.cos(at), spots[2 * i + 1] + (1 - on) * .42 * Math.sin(at), mix(.075, c[k + 4] * 1.5, on), 3, hue, c[k + 5], 0, plain);
  }
  for (let i = 0; i < states; i++) { const p = c[(from + i) * CELL + 5]; if (p > .08) put(spots[2 * i], spots[2 * i + 1], Math.max(.75, 7 / cam.s), 4, hue, p, 0, plain); }
}
const lawn = new Uint8Array(W * H);
function draw(t, clock) {
  const g = p => { gl.useProgram(p.p); gl.bindVertexArray(p.vao); gl.uniform2f(p.u.cam, cam.x, cam.y); gl.uniform2f(p.u.half_, glc.width / 2, glc.height / 2); gl.uniform1f(p.u.scale, cam.s * dpr); gl.uniform1f(p.u.light, lit()); gl.uniform1f(p.u.dark, dark ? 1 : 0); };
  gl.viewport(0, 0, glc.width, glc.height);
  for (let i = 0; i < lawn.length; i++) lawn[i] = Math.min(255, view.food[i] * 255);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, W, H, 0, gl.RED, gl.UNSIGNED_BYTE, lawn);
  gl.disable(gl.BLEND);
  g(field);
  gl.uniform3fv(field.u.slide, tone.slide.map(v => v / 255)); gl.uniform3fv(field.u.alga, tone.alga.map(v => v / 255));
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  count = 0;
  const hw = vw / 2 / cam.s, hh = vh / 2 / cam.s;
  for (let i = 0; i < view.n; i++) {
    const o = i * AGENT, p = pose(o, t), m = view.agents[o + A.r] * 2.4 + 2;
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
function drawInk(t) {
  pen.setTransform(dpr, 0, 0, dpr, 0, 0);
  pen.clearRect(0, 0, vw, vh);
  lastSpots = [];
  const o = chosen && view.at.get(chosen.id);
  if (o === undefined || o === null) return;
  const a = view.agents, p = pose(o, t), [sx, sy] = toScreen(p.x, p.y), R = a[o + A.r];
  const inside = clamp((cam.s - INSIDE) / 25, 0, 1);
  if (inside < 1) {
    pen.strokeStyle = css(tone.ink, .85 * (1 - inside)); pen.lineWidth = 2;
    pen.beginPath(); pen.arc(sx, sy, (R + .9) * cam.s, 0, 7); pen.stroke();
  }
  if (!inside || !mind) return;
  const c = view.cells, f = mind.fields, from = a[o + A.from], n = Math.min(a[o + A.states], f.length / FIELD);
  const ch = Math.cos(p.h), sh = Math.sin(p.h), s = cam.s, spots = lastSpots, k_ = swell(o);
  for (let i = 0; i < n; i++) {
    const k = (from + i) * CELL, bx = k_ * mix(c[k + 2], c[k], t), by = k_ * mix(c[k + 3], c[k + 1], t);
    spots.push(toScreen(p.x + bx * ch - by * sh, p.y + bx * sh + by * ch));
  }
  /* Threads to what it expects next. The lit cell's threads are the live prediction. */
  pen.lineCap = 'round';
  for (let i = 0; i < n; i++) {
    const q = c[(from + i) * CELL + 5];
    for (let j = 0; j < 3; j++) {
      const to = f[i * FIELD + 9 + 2 * j], w = f[i * FIELD + 10 + 2 * j];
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
    cellGlyph(pen, x, y, r, f.subarray(i * FIELD, i * FIELD + 9), p.h, inside, dark ? good > .55 : good < .3);
    if (hoverCell === i) { pen.strokeStyle = css(tone.ink); pen.lineWidth = 2; pen.beginPath(); pen.arc(x, y, r * 1.08, 0, 7); pen.stroke(); }
  }
}
/* What one cell expects to sense, drawn in the body's own frame. */
function cellGlyph(g, x, y, r, f, heading, alpha, flip) {
  const mark = flip ? tone.sheet : tone.ink;
  const food = clamp(f[0], 0, 1);
  if (food > .04) {
    g.strokeStyle = css(tone.alga, alpha); g.lineWidth = Math.max(2, r * .13); g.lineCap = 'butt';
    g.beginPath(); g.arc(x, y, r * .82, -Math.PI / 2, -Math.PI / 2 + food * 2 * Math.PI); g.stroke();
  }
  g.lineCap = g.lineJoin = 'round';
  const smell = Math.hypot(f[1], f[2]);
  if (smell > .12) {
    const b = heading + Math.atan2(f[2], f[1]), L = r * .62 * Math.min(1, .35 + smell), cx = Math.cos(b), cy = -Math.sin(b);
    const x1 = x + cx * L, y1 = y + cy * L, k = r * .22;
    g.strokeStyle = css(mark, alpha * .9); g.lineWidth = Math.max(1.2, r * .055);
    g.beginPath(); g.moveTo(x - cx * L * .5, y - cy * L * .5); g.lineTo(x1, y1);
    g.moveTo(x1 - k * (cx + cy * .7), y1 - k * (cy - cx * .7)); g.lineTo(x1, y1); g.lineTo(x1 - k * (cx - cy * .7), y1 - k * (cy + cx * .7)); g.stroke();
  }
  const other = Math.hypot(f[3], f[4]);
  if (other > .15) {
    const b = heading + Math.atan2(f[4], f[3]);
    g.fillStyle = css(tone.violet, alpha); g.beginPath(); g.arc(x + Math.cos(b) * r * .82, y - Math.sin(b) * r * .82, r * (.08 + .14 * Math.min(1, other)), 0, 7); g.fill();
  }
}
function describe(i) {
  const f = mind.fields.subarray(i * FIELD, (i + 1) * FIELD), o = view.at.get(chosen.id), k = (view.agents[o + A.from] + i) * CELL;
  const some = [];
  some.push(f[0] > .5 ? 'food underfoot' : f[0] > .15 ? 'thin grazing underfoot' : 'bare ground');
  const s = Math.hypot(f[1], f[2]);
  if (s > .25) some.push('food smells ' + bearing(f[1], f[2]));
  if (Math.hypot(f[3], f[4]) > .2) some.push(`a ${f[5] > .05 ? 'bigger' : f[5] < -.05 ? 'smaller' : 'similar'} body ${bearing(f[3], f[4])}`);
  some.push(f[6] > .6 ? 'daylight' : f[6] < .35 ? 'night' : 'half light');
  if (f[7] > .3) some.push('energy rising'); else if (f[7] < -.3) some.push('energy falling fast');
  return `Expects ${some.join(', ')}. Belief ${Math.round(view.cells[k + 5] * 100)}%, ${Math.round(f[15])} visits.`;
}
const bearing = (ahead, left) => Math.abs(ahead) > Math.abs(left) ? (ahead > 0 ? 'ahead' : 'behind') : left > 0 ? 'to the left' : 'to the right';

/* ---------- histories and charts ---------- */
const lives = new Map();
const world = {t: [], pop: [], big: []};
function thin(h) { if (h.t.length > 480) for (const k in h) if (Array.isArray(h[k])) h[k] = h[k].filter((_, i) => i % 2 === 0 || i === h[k].length - 1); }
function record() {
  const t = tick(), a = view.agents;
  world.t.push(t); world.pop.push(view.stats[2]); world.big.push(view.stats[4]); thin(world);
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
for (const id of ['cF', 'cN', 'cP', 'cB']) {
  $(id).addEventListener('pointermove', e => { hoverAt[id] = e.offsetX; panel(true); });
  $(id).addEventListener('pointerleave', () => { delete hoverAt[id]; panel(true); });
}
const whole = v => Math.round(v).toLocaleString('en');
const when = t => `day ${(t / DAY).toFixed(1)}`;

/* ---------- the panel ---------- */
const facts = (id, rows) => { const d = $(id); while (d.children.length < rows.length) d.append(Object.assign(document.createElement('div'), {innerHTML: '<dt></dt><dd></dd>'})); rows.forEach(([k, v], i) => { const e = d.children[i]; if (e.firstChild.textContent !== k) e.firstChild.textContent = k; if (e.lastChild.textContent !== v) e.lastChild.textContent = v; }); };
for (const name of ACTIONS) $('acts').insertAdjacentHTML('beforeend', `<div class="act"><b>${name}</b><u><i></i></u><span></span></div>`);
$('split').innerHTML = '<i></i><i></i>';
let panelAt = 0;
function panel(force) {
  const now = performance.now();
  if (!force && now - panelAt < 120) return;
  panelAt = now;
  const s = view.stats;
  $('census').textContent = growing ? `Day ${Math.floor(s[0] / DAY) + 1}, time-lapse of the first generations` : `Day ${Math.floor(s[0] / DAY) + 1}, ${whole(s[2])} ${s[2] === 1 ? 'organism' : 'organisms'}, ${whole(s[3])} cells`;
  $('one').hidden = !chosen; $('all').hidden = !!chosen;
  if (!chosen) {
    facts('facts', [['Organisms', whole(s[2])], ['Cells', whole(s[3])], ['Generation', whole(s[12])], ['Born', whole(s[7])], ['Starved', whole(s[8])], ['Eaten', whole(s[9])], ...(s[13] ? [['Dice-rollers', whole(s[13])]] : [])]);
    chart('cP', world, 'pop', 'popnow', whole);
    chart('cB', world, 'big', 'bignow', v => whole(v) + ' cells');
    return;
  }
  const o = view.at.get(chosen.id), a = view.agents, h = lives.get(chosen.id) || {t: [], F: [], n: []};
  if (o === undefined) {
    const kin = relative();
    $('kin').textContent = `Died on day ${(chosen.seen / DAY + 1).toFixed(0)}, aged ${chosen.age} ticks. ` + (kin === null ? 'Its line has ended.' : 'Its line lives on.');
    $('dive').textContent = kin === null ? 'Back to world' : 'Follow a relative';
    { chart('cF', h, 'F', 'fnow', v => v.toFixed(1) + ' nats per tick', true); chart('cN', h, 'n', 'nnow', v => whole(v) + ' cells'); }
    return;
  }
  chosen.seen = s[0]; chosen.age = a[o + A.age];
  const d = mind.detail, levels = mind.levels, parent = a[o + A.parent];
  $('kin').textContent = a[o + A.flags] & 16 ? 'Perceives and learns, but acts by dice' : a[o + A.gen] ? `Generation ${a[o + A.gen]}, child of ${nameOf(a[o + A.line], parent, false)}` : 'Settled as a spore, knowing nothing';
  $('dive').textContent = cam.ts > INSIDE ? 'Step back out' : 'Look inside';
  facts('body', [['Cells', whole(a[o + A.size])], ['Levels', String(a[o + A.depth])], ['Energy', Math.round(a[o + A.energy] * 100) + '%'], ['Age in ticks', whole(a[o + A.age])], ['Doing', ACTIONS[a[o + A.action]]], ['Per level', [...levels].join(' / ')]]);
  { chart('cF', h, 'F', 'fnow', v => v.toFixed(1) + ' nats per tick', true); chart('cN', h, 'n', 'nnow', v => whole(v) + ' cells'); }
  const cx = Math.max(0, d[1]), un = Math.max(0, d[2]);
  $('split').children[0].style.flex = cx + .001; $('split').children[1].style.flex = un + .001;
  $('split').title = `Complexity ${cx.toFixed(1)}, inaccuracy ${un.toFixed(1)} nats`;
  $('next').textContent = d[8] < 1 ? '' : `A candidate for level ${levels.length + 1} is listening. It joins the body at +6 nats of evidence and has ${d[7] < 0 ? '−' : '+'}${Math.abs(d[7]).toFixed(1)}.`;
  [...$('acts').children].forEach((e, u) => {
    const q = d.subarray(10 + 6 * u, 16 + 6 * u);
    e.classList.toggle('now', a[o + A.action] === u);
    e.children[1].firstChild.style.width = clamp(q[5] * 100, 0, 100) + '%';
    e.children[2].textContent = (q[1] + q[2]).toFixed(1);
  });
}
function relative() {
  let best = null, size = 0; const a = view.agents;
  for (let i = 0; i < view.n; i++) { const o = i * AGENT; if (a[o + A.line] === chosen.line && a[o + A.size] > size) { size = a[o + A.size]; best = a[o]; } }
  return best;
}
function inspect() {
  mind = null;
  if (!chosen || !sim.pm_inspect(chosen.id)) return;
  mind = {detail: buffer(3).slice(), fields: buffer(4).slice(), levels: buffer(5).slice()};
}
function choose(id) {
  const o = view.at.get(id);
  hoverCell = -1; $('tip').hidden = true;
  if (id === null || o === undefined) { chosen = null; mind = null; if (cam.ts > INSIDE) cam.ts = home(); panel(true); return; }
  const a = view.agents;
  chosen = {id, line: a[o + A.line], age: a[o + A.age], seen: tick()};
  $('name').textContent = nameOf(chosen.line, id, a[o + A.flags] & 16);
  cam.follow = true;
  inspect(); panel(true); $('panel').scrollTop = 0;
}
$('close').onclick = () => choose(null);
$('big').onclick = () => {
  let best = null, size = 0;
  for (let i = 0; i < view.n; i++) { const o = i * AGENT; if (view.agents[o + A.size] > size) { size = view.agents[o + A.size]; best = view.agents[o]; } }
  if (best !== null) choose(best);
};
$('dive').onclick = () => {
  if (!view.at.has(chosen.id)) return choose(relative());
  if (cam.ts > INSIDE) { cam.ts = home() * 1.6; }
  else {
    const R = view.agents[view.at.get(chosen.id) + A.r];
    cam.ts = clamp(Math.min(vw, vh - (vw < 560 ? 130 : 70)) * .47 / R, 80, NEAREST);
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
for (const [v, long] of [['Look', 'Click to follow an organism'], ['Feed', 'Click to scatter nutrient'], ['Spore', 'Click to settle a naive organism'], ['Dice', 'Click to settle one that acts at random']]) $('tool').insertAdjacentHTML('beforeend', `<button value="${v}" id="tool${v}" title="${long}">${v}</button>`);
$('speed').onclick = e => { if (e.target.value) { setSpeed(+e.target.value); setPlay(true); } };
$('tool').onclick = e => { if (e.target.value) setTool(e.target.value); };
$('play').onclick = () => setPlay(!playing);
$('in').onclick = () => zoom(1.6); $('out').onclick = () => zoom(1 / 1.6);
const RULES = [['sun', 0, 'sunv'], ['curious', 1, 'curv']];
for (const [id, k, out] of RULES) $(id).oninput = () => { sim.pm_rule(k, +$(id).value); $(out).textContent = (+$(id).value).toFixed(1); };
$('grow').onchange = e => sim.pm_rule(2, e.target.checked ? 1 : 0);
$('breed').onchange = e => sim.pm_rule(3, e.target.checked ? 1 : 0);
$('fresh').onsubmit = e => { e.preventDefault(); begin(parseInt($('seed').value, 10) >>> 0); };
$('how').onclick = () => { $('about').showModal(); legend(); };
$('about').onclick = e => { if (e.target === $('about')) $('about').close(); };

const least = () => Math.max(vw / W, vh / H);
const home = () => Math.max(least(), 9);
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
    const o = i * AGENT, d = Math.hypot(near(a[o + A.x] - wx, W), near(a[o + A.y] - wy, H)) - a[o + A.r];
    if (d < Math.max(slack, 14 / cam.s) && d < least_) { least_ = d; best = a[o]; }
  }
  return best;
}
const fingers = new Map(); let moved = 0, spread = 0;
ink.addEventListener('pointerdown', e => { ink.setPointerCapture(e.pointerId); fingers.set(e.pointerId, [e.offsetX, e.offsetY]); if (fingers.size === 1) moved = 0; spread = 0; });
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
  } else if (moved > 6) { cam.follow = false; cam.tx = cam.x -= dx / cam.s; cam.ty = cam.y += dy / cam.s; }
});
const lift = e => {
  const tapped = fingers.delete(e.pointerId) && moved <= 6 && e.type === 'pointerup' && !fingers.size;
  spread = 0;
  if (!tapped) return;
  if (growing) { growing = 1; return; }
  const wx = cam.x + (e.offsetX - vw / 2) / cam.s, wy = cam.y - (e.offsetY - vh / 2) / cam.s;
  if (tool === 'Look') { const id = under(e.offsetX, e.offsetY); if (chosen && cam.s > INSIDE && id === chosen.id) { pointer = [e.offsetX, e.offsetY]; hover(); } else if (id !== null || cam.s <= INSIDE) choose(id); }
  else { sim.pm_touch({Feed: 0, Spore: 1, Dice: 2}[tool], mod(wx, W), mod(wy, H)); snapshot(); inspect(); }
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
  sim.pm_new(seed, 24);
  for (const [id, k] of RULES) sim.pm_rule(k, +$(id).value);
  sim.pm_rule(2, $('grow').checked ? 1 : 0); sim.pm_rule(3, $('breed').checked ? 1 : 0);
  lives.clear(); world.t = []; world.pop = []; world.big = []; recorded = 0;
  chosen = mind = null; owed = 0;
  growing = 1600; rushed = performance.now();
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
function frame(now) {
  const dt = Math.min(.1, (now - last) / 1000 || 0); last = now;
  if (playing) {
    owed = growing ? 1e4 : Math.min(owed + dt * TICKS_PER_SECOND * speed, 1e4);
    let stepped = false; const until = performance.now() + 14;
    while (owed >= 1 && performance.now() < until) {
      sim.pm_step(); owed--; stepped = true;
      if (growing && performance.now() - rushed > 9000) growing = 1;
      if (growing && !--growing) { owed = 0; snapshot(); arrive(); break; }
      if (++recorded % 10 === 0) { snapshot(); record(); }
    }
    /* A slow machine drops time instead of falling ever further behind. */
    if (owed >= 1) owed = Math.min(owed, 1.999) % 1;
    if (stepped) { snapshot(); inspect(); }
  }
  const t = speed > 100 || growing ? 1 : clamp(owed % 1, 0, 1);
  const o = chosen ? view.at.get(chosen.id) : undefined;
  const ease = calm.matches ? 1 : 1 - Math.exp(-dt * 5);
  if (o !== undefined && cam.follow) { const p = pose(o, t); cam.tx = p.x; cam.ty = p.y - (vw < 560 ? 34 : 20) / cam.s; }
  cam.s = Math.exp(mix(Math.log(cam.s), Math.log(cam.ts), ease));
  const pull = o !== undefined && cam.follow && cam.s > INSIDE ? 1 - (1 - ease) ** 3 : ease;
  cam.x += near(cam.tx - cam.x, W) * pull; cam.y += near(cam.ty - cam.y, H) * pull;
  draw(t, now / 1000); drawInk(t); panel();
  if (hoverCell >= 0 && pointer) hover();
  requestAnimationFrame(frame);
}
/* The first generation is grown; settle on its largest member. */
function arrive() {
  $('big').click();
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
  begin(saved?.seed ?? 7);
  requestAnimationFrame(frame);
}
const hot = window.claude?.hot;
hot?.snapshot?.(() => ({seed}));
if (hot?.ready) hot.ready(start); else start();
}
