/* ---------- bringing them to life ---------- */
/* The simulator gives every organism a place, a heading and a choice, eight times a second. A puppet
   turns that into movement: the head leads and the body follows, a stroke quickens with effort, a bite
   makes it flinch, a mouthful travels down inside. Nothing here reaches back into the simulation.

   view (ticks) -> happen() (what is new) -> move() (every frame) -> place() (where a point of the body is) */
const K = 12, puppets = new Map(), specks = [];
let ghosts = [], lived = -1, clock = 0;
const nodes = () => new Float32Array(K + 1);
const rise = (v, to, rate, dt) => v + (to - v) * (1 - Math.exp(-rate * dt));
const ease = (v, a, b) => { const e = clamp((v - a) / (b - a), 0, 1); return e * e * (3 - 2 * e); };
function hatch(o) {
  const a = view.agents, h = a[o + A.h], id = a[o];
  return {id, x: a[o + A.x], y: a[o + A.y], h, vx: 0, vy: 0, vh: 0, X: 0, Y: 0, size: 1, grow: 0, L: 1, k: 1, lag: nodes().fill(h),
    px: nodes(), py: nodes(), pa: nodes(), pw: nodes().fill(1), wavy: true, swirl: 0, flap: 0, beat: 0, long: 1, broad: 1, sx: 0, sy: 0,
    phase: id * 1.7, effort: .3, vigour: 1, plump: 1, gape: 0, wide: 0, snap: 0, lunge: 0, flinch: 0, blink: -1 - id % 5, vac: id * .37 % 1,
    gulps: [], glow: new Float32Array(0), cord: 0, mark: null, tick: -1, tile: -1, skin: null, skinned: -1, dead: 0, drawn: false};
}
/* Something new has happened: eight times a second at normal speed. */
function happen(p, o, quiet) {
  const a = view.agents, was = p.a, w = p.o, now = tick();
  const gain = was ? [0, 1, 2, 3].map(k => a[o + A.meals + k] - was[w + A.meals + k]) : [0, 0, 0, 0];
  p.a = a; p.o = o; p.c = view.cells; p.from = a[o + A.from]; p.states = a[o + A.states]; p.tick = now;
  p.L = Math.max(.6, a[o + A.reach]); p.wavy = a[o + A.arms] < 3;
  if (p.glow.length < p.states) { const g = new Float32Array(p.states + 8); g.set(p.glow); p.glow = g; }
  if (quiet) return;
  if (a[o + A.biting] > .3 && p.snap < .2) p.snap = 1;
  if (a[o + A.flags] & 4) { if (p.flinch < .3 && p.drawn) spill(p, 7); p.flinch = 1; }
  const best = gain.indexOf(Math.max(...gain));
  if (gain[best] > 0 && p.skin) {
    if (best === 3) p.lunge = 1;
    if (p.drawn && cam.s > 6) for (let i = best === 3 ? 4 : 2; i > 0; i--) crumb(p, best);
    const last = p.gulps[p.gulps.length - 1];
    if (p.states > 2 && (!last || last.age > .9) && p.gulps.length < 7) p.gulps.push({x: p.mouth[0], y: p.mouth[1], tx: p.mouth[0], ty: p.mouth[1], e: 1, age: 0, kind: best});
  }
}
/* What is being eaten streams to the mouth; what is torn off or falls apart drifts away with the water. */
function crumb(p, kind) {
  const w = (Math.random() - .5) * 2.6, r = .5 + 1.1 * Math.random();
  specks.push({to: p, w, r, turn: (Math.random() - .5) * 2.4, age: 0, life: .3 + .35 * Math.random(), size: .05 + .06 * Math.random(), kind});
}
function spill(p, n, kind = 3) {
  for (; n > 0 && specks.length < 700; n--) {
    const i = Math.floor(Math.random() * p.states), k = (p.from + i) * CELL;
    p.X = p.x; p.Y = p.y; place(p, p.states ? p.c[k] : 0, p.states ? p.c[k + 1] : 0);
    const w = Math.random() * 6.3, v = (kind === 3 ? 2.2 : .5) * Math.random();
    specks.push({x: X, y: Y, vx: Math.cos(w) * v, vy: Math.sin(w) * v, age: 0, life: (kind === 3 ? 1 : 3) * (.6 + Math.random()), size: (kind === 3 ? .1 : .13) * (.6 + Math.random()), kind, hue: p.a[p.o + A.hue]});
  }
}
/* Prey is torn towards the mouth that took it. */
function tear(p) {
  spill(p, 8);
  const q = p.killer;
  if (q && q.drawn && q.skin) for (let i = Math.min(14, 4 + 2 * p.states); i > 0; i--) {
    const w = Math.random() * 6.3, r = Math.random() * p.L * .7;
    specks.push({to: q, x: p.x + r * Math.cos(w), y: p.y + r * Math.sin(w), age: -.3 * Math.random(), life: .5 + .5 * Math.random(), size: .09 + .09 * Math.random(), kind: 3, hue: p.a[p.o + A.hue]});
  }
}
function current(x, y) {
  const k = 4 * (Math.floor(mod(y, H)) % H * W + Math.floor(mod(x, W)) % W);
  return [(view.water[k + 2] / 255 - .5) / .7, (view.water[k + 3] / 255 - .5) / .7];
}
/* One frame. dt is in seconds of the life on screen: nothing moves while the world is paused. */
function live(t, dt, pace) {
  const a = view.agents, now = tick(), hurry = pace > 10 || !!growing;
  if (!calm.matches) clock += dt * Math.min(pace, 3);
  if (lived !== now) {
    const began = lived < 0 || now < lived;
    if (began) { for (const p of [...puppets.values(), ...ghosts]) release(p); puppets.clear(); ghosts = []; specks.length = 0; }
    const bitten = new Map(); for (let i = 0; i < view.bites.length; i += 2) bitten.set(view.bites[i], view.bites[i + 1]);
    view.bites.length = 0;
    for (const [id, p] of puppets) if (!view.at.has(id)) {
      puppets.delete(id);
      if (!hurry && !calm.matches && p.drawn && ghosts.length < 14) { p.killer = bitten.get(id) ? puppets.get(bitten.get(id)) : undefined; p.killed = bitten.has(id); if (p.killed) tear(p); ghosts.push(p); } else release(p);
    }
    for (let i = 0; i < view.n; i++) {
      const o = i * AGENT, id = a[o];
      let p = puppets.get(id);
      if (!p) {
        puppets.set(id, p = hatch(o));
        const mother = puppets.get(a[o + A.parent]);
        if (!began && !hurry && !calm.matches && a[o + A.age] < 12 && mother) {
          /* It leaves through her side, small, and the last thread between them stretches and snaps. */
          p.size = .2; p.cord = .9; p.mother = mother; mother.flinch = Math.max(mother.flinch, .35);
          p.x = mother.x; p.y = mother.y;
        }
      }
      happen(p, o, hurry || calm.matches);
    }
    lived = now;
  }
  const quick = Math.min(pace, 3);
  for (const p of puppets.values()) move(p, t, dt, quick, pace);
  for (const p of ghosts) {
    p.dead += dt * quick / (p.killed ? 1.1 : 4.5);
    const [u, v] = current(p.x, p.y);
    p.x += u * dt * TICKS_PER_SECOND * .6; p.y += v * dt * TICKS_PER_SECOND * .6;
    if (!p.killed && Math.random() < dt * quick * 9 * (1 - p.dead)) spill(p, 1, 1);
    const q = p.killer;
    if (q && !q.dead && q.skin) { face(q); place(q, q.mouth[0], q.mouth[1]); const pull = 1 - Math.exp(-6 * p.dead * dt * quick); p.x += near(X - p.x, W) * pull; p.y += near(Y - p.y, H) * pull; p.size = Math.max(.2, 1 - .7 * p.dead); }
    bow(p, 0, dt * quick);
  }
  for (const p of ghosts) if (p.dead >= 1) release(p);
  ghosts = ghosts.filter(p => p.dead < 1);
  let n = 0;
  for (const s of specks) {
    s.age += dt * quick / s.life;
    if (s.age >= 1 || (s.to && s.to.dead)) continue;
    if (!s.to) { const [u, v] = current(s.x, s.y), drag = Math.exp(-2.5 * dt * quick); s.vx *= drag; s.vy *= drag; s.x += (s.vx + u * 6) * dt * quick; s.y += (s.vy + v * 6) * dt * quick; }
    specks[n++] = s;
  }
  specks.length = n;
}
function move(p, t, dt, quick, pace) {
  const a = p.a, o = p.o, root = a[o + A.root], d = dt * quick;
  const tx = a[o + A.px] + near(a[o + A.x] - a[o + A.px], W) * t, ty = a[o + A.py] + near(a[o + A.y] - a[o + A.py], H) * t, th = a[o + A.ph] + near(a[o + A.h] - a[o + A.ph], 2 * Math.PI) * t;
  p.k = Math.min(1.15, Math.sqrt(a[o + A.count] / Math.max(1, p.states)));
  if (calm.matches) { p.x = tx; p.y = ty; p.h = th; p.size = 1; for (let i = 0; i <= K; i++) { p.px[i] = p.L * p.k * (1 - 2 * i / K); p.py[i] = p.pa[i] = 0; p.pw[i] = 1; } p.wavy && turned(p); return; }
  /* Eyes settle on whatever is nearest. */
  if (p.drawn && cam.s > 11 && (p.mark === null || p.mark.dead || Math.random() < d * .7)) { let best = (p.L + 9) ** 2; p.mark = null; for (const q of seen) if (q !== p && !q.dead) { const r = near(q.x - p.x, W) ** 2 + near(q.y - p.y, H) ** 2; if (r < best) { best = r; p.mark = q; } } }
  /* It is drawn towards where it is, like a weight on a spring that does not overshoot. */
  const w = 13 * Math.max(1, pace), f = Math.exp(-w * dt);
  const spring = (x, v, to, m) => { const e = m ? near(x - to, m) : x - to, q = (v + w * e) * dt; return [to + (e + q) * f, (v - w * q) * f]; };
  [p.x, p.vx] = spring(p.x, p.vx, tx, W); [p.y, p.vy] = spring(p.y, p.vy, ty, H); [p.h, p.vh] = spring(p.h, p.vh, th, 2 * Math.PI);
  const energy = a[o + A.energy], push = Math.min(1.7, .2 + .55 * a[o + A.go]) * (1 - .8 * root);
  p.vigour = rise(p.vigour, ease(energy, .03, .4), 2, d); p.plump = rise(p.plump, mix(.84, 1.07, Math.min(1, energy * 1.3)), 2, d);
  p.effort = rise(p.effort, push * mix(.6, 1, p.vigour), 5, d);
  p.phase += d * (1.6 + 6.2 * p.effort);
  p.flinch = rise(p.flinch, 0, 4.5, d); p.lunge = rise(p.lunge, 0, 5, d); p.snap = Math.max(0, p.snap - d * 2.6);
  const chew = a[o + A.feeding] > .3 && a[o + A.flags] & 8 ? .4 + .35 * Math.sin(clock * 8 + p.id) : a[o + A.feeding] > .3 ? .3 : .1;
  p.gape = p.snap > 0 ? 1.15 * Math.sin(Math.PI * Math.min(1, (1 - p.snap) * 1.25)) ** 1.5 : rise(p.gape, chew, 14, d);
  if (p.size < 1 || p.grow) { p.grow += ((1 - p.size) * 60 - p.grow * 8) * Math.min(d, .03); p.size += p.grow * Math.min(d, .03); if (Math.abs(1 - p.size) < .005 && Math.abs(p.grow) < .05) { p.size = 1; p.grow = 0; } }
  p.wide = rise(p.wide, a[o + A.whim], a[o + A.whim] > p.wide ? 9 : 3, d);
  p.cord = Math.max(0, p.cord - d);
  p.blink = p.blink > 1 ? -2 - 5 * Math.random() : p.blink + d * (p.blink > 0 ? 7 : 1);
  p.vac = (p.vac + d * (.12 + .05 * p.effort)) % 1;
  for (let i = 0; i < p.states; i++) { const q = p.c[(p.from + i) * CELL + 5]; p.glow[i] = rise(p.glow[i], q, q > p.glow[i] ? 16 : 5, d); }
  for (const g of p.gulps) {
    g.age += d; g.e += d * 2.6;
    if (g.e < 1) continue;
    /* On to a neighbouring cell that lies further from the mouth. */
    g.x = g.tx; g.y = g.ty; g.e = 0;
    const far = Math.hypot(g.x - p.mouth[0], g.y - p.mouth[1]); let best = 1.7;
    for (let i = 0; i < p.states; i++) { const k = (p.from + i) * CELL, x = p.c[k], y = p.c[k + 1], m = Math.hypot(x - g.x, y - g.y) + Math.random() * .6; if (m < best && Math.hypot(x - p.mouth[0], y - p.mouth[1]) > far + .15) { best = m; g.tx = x; g.ty = y; } }
  }
  if (p.gulps.length && p.gulps[0].age > 6) p.gulps.shift();
  bow(p, p.effort, d);
}
const turned = p => { for (let i = 0; i <= K; i++) p.pa[i] = p.h; for (let i = 0; i <= K; i++) { const x = p.L * p.k * (1 - 2 * i / K); p.px[i] = x * Math.cos(p.h); p.py[i] = x * Math.sin(p.h); } };
/* The shape of the moment: a bent spine for long bodies, arms that trail and row for the others. */
function bow(p, effort, d) {
  const a = p.a, o = p.o, wide = a[o + A.width], L = p.L * p.k, still = cam.s > INSIDE ? .35 : 1, root = a[o + A.root];
  /* The heading runs down the body from the head, so that a turn is something that travels. */
  p.lag[0] = p.h;
  const pass = 1 - Math.exp(-d * 24);
  for (let i = 1; i <= K; i++) p.lag[i] += near(p.lag[i - 1] - p.lag[i], 2 * Math.PI) * pass;
  const q = Math.sin(p.phase + .6 * Math.sin(p.phase)), shiver = p.flinch > .1 ? .07 * p.flinch * Math.sin(clock * 47) : 0;
  p.long = (1 + .2 * p.lunge - .22 * p.flinch + .02 * Math.sin(clock * 1.9 + p.id)) * (p.dead ? 1 - .15 * p.dead : 1);
  p.broad = (1 - .1 * p.lunge + .14 * p.flinch + .022 * Math.sin(clock * 1.9 + p.id + 1));
  p.flap = clamp(wide - 1, 0, 1) * Math.min(1.2, effort) * still * (1 - .7 * root); p.beat = q;
  if (root > .15 && !p.dead) { const [u, v] = current(p.x, p.y), s = root * L * (.9 + .5 * Math.sin(clock * 1.3 + p.x)); p.sx = clamp(u * s, -.25 * L, .25 * L) + .03 * L * Math.sin(clock * .9 + p.y); p.sy = clamp(v * s, -.25 * L, .25 * L) + .03 * L * Math.cos(clock * .8 + p.x); } else p.sx = p.sy = 0;
  if (!p.wavy) {
    p.swirl = .2 * Math.min(1.2, effort + .15) * still;
    for (let i = 0; i <= K; i++) { const u = i / K, off = near(p.lag[i >> 1] - p.h, 2 * Math.PI); p.pa[i] = p.h + .8 * Math.tanh(off / .8) * still + shiver; p.pw[i] = 1 + .1 * p.flap * Math.sin(p.phase - 2.2 * u); }
    return;
  }
  const slim = clamp(1.3 - wide, .06, .8) / .8, wave = .5 * slim * (.12 + .88 * Math.min(1.4, effort)) * still * (1 - .6 * root);
  const seek = .28 * slim * still * (1 - .5 * Math.min(1, effort)) * Math.sin(clock * .83 + p.id) * Math.sin(clock * .37 + p.id * 2);
  let x = 0, y = 0, mx = 0, my = 0;
  for (let i = 0; i <= K; i++) {
    const u = i / K, off = near(p.lag[i] - p.h, 2 * Math.PI);
    p.pa[i] = p.h + 1.15 * Math.tanh(off / 1.15) * still + wave * (.2 + .8 * u) * Math.sin(p.phase - 5.4 * u) + seek * (1 - u) * (1 - u) + shiver * Math.cos(u * 9);
    p.pw[i] = p.broad * (1 + (p.plump - 1) * Math.sin(Math.PI * clamp(u, .08, .92))) * (1 + .05 * effort * Math.sin(p.phase - 5.4 * u + 1));
  }
  for (const g of p.gulps) { const x = mix(g.x, g.tx, ease(g.e, 0, 1)) * p.k, f = (L - x) / (2 * L) * K; for (let i = Math.max(0, Math.floor(f - 2)); i <= Math.min(K, f + 2); i++) p.pw[i] *= 1 + .1 * Math.exp(-((i - f) ** 2)) * clamp(3 - g.age, 0, 1); }
  const step = 2 * L * p.long / K;
  for (let i = 0; i <= K; i++) {
    if (i) { const w = (p.pa[i] + p.pa[i - 1]) / 2; x -= step * Math.cos(w); y -= step * Math.sin(w); }
    p.px[i] = x; p.py[i] = y; mx += x; my += y;
  }
  /* The middle of the spine stays where the organism is. */
  mx /= K + 1; my /= K + 1;
  for (let i = 0; i <= K; i++) { p.px[i] -= mx; p.py[i] -= my; }
}
/* Where a point of a body is now (X, Y), and which way the flesh around it is turned (C, S). */
let X = 0, Y = 0, C = 1, S = 0;
function place(p, x, y) {
  const L = p.L * p.k, z = p.size; x *= p.k; y *= p.k;
  if (p.wavy) {
    if (p.flap) { const v = Math.min(1.2, Math.abs(y) / L); x -= p.flap * p.beat * .3 * v * v * L; y *= 1 - .13 * p.flap * p.beat * v; }
    const f = clamp((L - x) / (2 * L), 0, 1) * K, i = Math.min(K - 1, Math.floor(f)), e = f - i;
    const w = mix(p.pa[i], p.pa[i + 1], e), over = x > L ? x - L : x < -L ? x + L : 0, b = y * mix(p.pw[i], p.pw[i + 1], e);
    C = Math.cos(w); S = Math.sin(w);
    X = mix(p.px[i], p.px[i + 1], e) + C * over - S * b; Y = mix(p.py[i], p.py[i + 1], e) + S * over + C * b;
  } else {
    x *= p.long; y *= p.broad;
    const u = Math.min(1, Math.hypot(x, y) / L), f = u * K, i = Math.min(K - 1, Math.floor(f)), e = f - i;
    const w = mix(p.pa[i], p.pa[i + 1], e) + p.swirl * u * u * Math.sin(p.phase - 2.6 * u + Math.atan2(y, x)), r = mix(p.pw[i], p.pw[i + 1], e) * p.plump ** .5;
    C = Math.cos(w); S = Math.sin(w);
    X = (x * C - y * S) * r; Y = (x * S + y * C) * r;
  }
  if (p.sx || p.sy) { const u = Math.min(1, (x * x + y * y) / (L * L)); X += p.sx * u; Y += p.sy * u; }
  X = p.X + X * z; Y = p.Y + Y * z;
}
/* Bring a puppet to the copy of the torus nearest the camera. */
function face(p, dx = 0, dy = 0) {
  const a = p.a, o = p.o, go = .28 * p.lunge + (p.flap ? -.05 * p.L * p.flap * Math.cos(p.phase) : 0);
  p.X = cam.x + near(p.x - cam.x, W) + dx + go * Math.cos(p.h); p.Y = cam.y + near(p.y - cam.y, H) + dy + go * Math.sin(p.h);
}
