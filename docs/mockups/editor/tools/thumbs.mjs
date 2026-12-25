// Draws the assets' thumbnails: each one alone, under one light, as an asset
// browser would render it. A small ray marcher, so that no file has to come from anywhere.
//
//   node tools/thumbs.mjs <folder>        writes sprite.pam (7 x 3 tiles of 192 px) and ball.pam
//   magick <folder>/sprite.pam -quality 90 assets/thumbs.webp
//   magick <folder>/ball.pam -quality 92 assets/ball.webp
//
//   node tools/thumbs.mjs <folder> <n>    writes runner-<n>.pam, a step of a figure's run, 0 to 11
//   magick <folder>/runner-{0..11}.pam +append -quality 86 assets/runner.webp

import { writeFileSync } from "node:fs";

const { hypot, abs, max, min, floor, sqrt, sin, cos, PI, exp } = Math;
const clamp = (x, a = 0, b = 1) => min(b, max(a, x));
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const hash = (x, y) => { const s = sin(x * 127.1 + y * 311.7) * 43758.5453; return s - floor(s); };
const norm = (v) => { const l = hypot(...v); return v.map((x) => x / l); };
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const hex = (h) => [1, 3, 5].map((i) => (parseInt(h.slice(i, i + 2), 16) / 255) ** 2.2);

// --- Surfaces: a colour from two coordinates ----------------------------------------------------

const brick = (u, v) => {
  const row = floor(v * 4), x = u * 2 + (row % 2 ? 0.5 : 0), column = floor(x);
  const fx = x - column, fy = v * 4 - row;
  if (fx < 0.04 || fx > 0.96 || fy < 0.08 || fy > 0.92) return hex("#8d857c");
  return mix(hex("#8f3527"), hex("#b7573f"), hash(column, row) * 0.8 + hash(floor(u * 60), floor(v * 60)) * 0.2);
};
const wood = (u, v) => {
  const plank = floor(v * 4), edge = v * 4 - plank;
  if (edge < 0.05) return hex("#3b2410");
  const grain = 0.5 + 0.5 * sin((v * 60 + sin(u * 5 + plank * 3) * 1.6) * 2);
  return mix(hex("#8a5a26"), hex("#c08a43"), 0.35 + 0.4 * grain * hash(plank, 3) + 0.2 * hash(plank, 7));
};
const tiles = (u, v) => {
  const x = u * 4, y = v * 4, fx = x - floor(x), fy = y - floor(y);
  if (min(fx, fy) < 0.045 || max(fx, fy) > 0.955) return hex("#6d6d69");
  return mix(hex("#b5b5af"), hex("#d6d6d0"), hash(floor(x), floor(y)));
};
const plain = (h) => () => hex(h);

// --- Shapes: distances, each with its surface ---------------------------------------------------

const box = (p, [a, b, c], r = 0.02) => {
  const q = [abs(p[0]) - a + r, abs(p[1]) - b + r, abs(p[2]) - c + r];
  return hypot(max(q[0], 0), max(q[1], 0), max(q[2], 0)) + min(max(...q), 0) - r;
};
const ball = (p, r) => hypot(...p) - r;
const post = (p, r, h) => { const d = [hypot(p[0], p[2]) - r, abs(p[1]) - h]; return min(max(...d), 0) + hypot(max(d[0], 0), max(d[1], 0)) - 0.01; };
const torus = (p, R, r) => hypot(hypot(p[0], p[2]) - R, p[1]) - r;
const at = (p, x, y, z) => [p[0] - x, p[1] - y, p[2] - z];
const turn = (p, a) => [p[0] * cos(a) - p[2] * sin(a), p[1], p[0] * sin(a) + p[2] * cos(a)];

const byFace = (surface, scale = 1) => (p, n) => {
  const [x, y, z] = n.map(abs);
  if (y > x && y > z) return surface(p[0] * scale + 5, p[2] * scale + 5);
  return x > z ? surface(p[2] * scale + 5, p[1] * scale + 5) : surface(p[0] * scale + 5, p[1] * scale + 5);
};
const round = (surface, n = 4, m = 2) => (p, normal) => surface((Math.atan2(normal[2], normal[0]) / PI) * 0.5 * n + 10, (Math.asin(clamp(normal[1], -1, 1)) / PI) * m + 10);

const crate = (p) => [box(p, [0.62, 0.62, 0.62], 0.03), byFace(wood, 0.8)];
const steel = plain("#6a7580"), red = plain("#e0483a"), teal = plain("#30c0cd");
const SCENES = {
  crate: (p) => [crate(at(p, 0, 0.62, 0))],
  wall: (p) => [[box(at(p, 0, 0.55, 0), [1.0, 0.55, 0.16], 0.01), byFace(brick, 1.1)]],
  pillar: (p) => [[post(at(p, 0, 0.85, 0), 0.3, 0.85), steel]],
  sphere: (p) => [[ball(at(p, 0, 0.7, 0), 0.7), red]],
  ring: (p) => [[torus(at(p, 0, 0.26, 0), 0.68, 0.24), teal, 0.5]],
  floor: (p) => [[box(at(p, 0, 0.06, 0), [1.05, 0.06, 1.05], 0.01), byFace(tiles, 0.6)]],
  lamp: (p) => [[post(at(p, 0, 0.6, 0), 0.13, 0.6), steel], [ball(at(p, 0, 1.42, 0), 0.24), red, 0.25]],
  sample: (p) => [
    [box(at(p, 0, 0.04, 0), [1.1, 0.04, 1.1], 0.01), byFace(tiles, 0.6)],
    [box(at(p, 0.45, 0.33, -0.3), [0.25, 0.25, 0.25], 0.02), byFace(wood, 2)],
    [ball(at(p, -0.3, 0.33, -0.45), 0.25), red], [torus(at(p, 0.5, 0.17, 0.55), 0.24, 0.09), teal, 0.5],
    [box(at(p, -0.45, 0.3, 0.35), [0.5, 0.22, 0.07], 0.01), byFace(brick, 2.2)],
  ],
  brick: (p) => [[ball(at(p, 0, 0.8, 0), 0.8), round(brick, 3, 3)]],
  wood: (p) => [[ball(at(p, 0, 0.8, 0), 0.8), round(wood, 3, 2)]],
  steel: (p) => [[ball(at(p, 0, 0.8, 0), 0.8), steel]],
  paint: (p) => [[ball(at(p, 0, 0.8, 0), 0.8), red]],
  glow: (p) => [[ball(at(p, 0, 0.8, 0), 0.8), teal, 0.5]],
  slab: (p) => [[ball(at(p, 0, 0.8, 0), 0.8), round(tiles, 1.5, 1)]],
  shapes: (p) => [
    [box(turn(at(p, -0.5, 0.36, 0.1), 0.5), [0.34, 0.34, 0.34], 0.03), plain("#5b8bd8")],
    [ball(at(p, 0.45, 0.4, 0.3), 0.4), plain("#d9a441")], [post(at(p, 0.15, 0.55, -0.6), 0.27, 0.55), plain("#62a96b")],
  ],
  post: (p) => [[post(at(p, 0, 0.8, 0), 0.16, 0.8), steel]],
};

// A figure of capsules that runs: `phase`, 0 to 1, is the place in the loop of two steps.
const limb = (p, a, b, ra, rb) => {
  const d = b.map((v, i) => v - a[i]), q = p.map((v, i) => v - a[i]);
  const h = clamp(dot(q, d) / dot(d, d));
  return hypot(q[0] - d[0] * h, q[1] - d[1] * h, q[2] - d[2] * h) - (ra + (rb - ra) * h);
};
const runner = (phase) => {
  const f = norm([0.97, 0, 0.34]), l = [-f[2], 0, f[0]], turnOf = phase * 2 * PI;
  const go = (from, angle, long) => from.map((v, i) => v + (f[i] * sin(angle) - (i === 1 ? cos(angle) : 0)) * long);
  const aside = (from, way) => from.map((v, i) => v + l[i] * way);
  const hip = [-0.05 * f[0], 0.86 + 0.035 * cos(2 * turnOf + 0.6), -0.05 * f[2]];
  const neck = go(hip, PI - 0.2, 0.52), head = go(neck, PI - 0.1, 0.2);
  const skin = plain("#b9c0c9"), joint = plain("#30c0cd"), parts = [];
  parts.push([hip, go(hip, PI - 0.2, 0.2), 0.105, 0.1, skin], [go(hip, PI - 0.2, 0.26), neck, 0.105, 0.125, skin], [neck, head, 0.05, 0.05, skin], [head, go(head, PI - 0.1, 0.05), 0.105, 0.1, skin]);
  for (const [way, t] of [[0.1, turnOf], [-0.1, turnOf + PI]]) {
    const thigh = 0.22 + 0.78 * sin(t), knee = go(aside(hip, way), thigh, 0.4);
    const shin = thigh - (0.22 + 1.45 * max(0, cos(t + 0.2))), foot = go(knee, shin, 0.4);
    parts.push([aside(hip, way), knee, 0.085, 0.06, skin], [knee, foot, 0.058, 0.042, skin], [knee, knee.map((v) => v + 0.001), 0.066, 0.066, joint], [foot, go(foot, shin + 1.45, 0.13), 0.042, 0.034, skin]);
    const swing = -0.1 - 0.72 * sin(t), shoulder = aside(neck.map((v, i) => v - (i === 1 ? 0.03 : 0)), way * 1.75), elbow = go(shoulder, swing, 0.27);
    parts.push([shoulder, elbow, 0.058, 0.045, skin], [elbow, go(elbow, swing + 1.55, 0.25), 0.044, 0.036, skin], [elbow, elbow.map((v) => v + 0.001), 0.05, 0.05, joint]);
  }
  return (p) => (ball(at(p, 0, 0.8, 0), 1.05) > 0.4 ? [[ball(at(p, 0, 0.8, 0), 1.05), skin]] : parts.map(([a, b, ra, rb, surface]) => [limb(p, a, b, ra, rb), surface]));
};
const TEXTURES = {
  tiles: (u, v) => tiles(u, v),
  sky: (u, v) => mix(hex("#4f79b8"), hex("#cfdcea"), clamp(v * 1.15) ** 1.4),
};

// --- The picture ----------------------------------------------------------------------------------

const LIGHT = norm([-0.55, 0.95, 0.5]);
const scene = (shapes, p) => { let best = [9, null, 0]; for (const s of shapes(p)) if (s[0] < best[0]) best = s; return best; };
const march = (shapes, o, d, far) => {
  for (let t = 0, i = 0; i < 90 && t < far; i++) {
    const h = scene(shapes, [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t])[0];
    if (h < 0.0015) return t;
    t += h * 0.95;
  }
  return -1;
};
const eye = [2.35, 2.15, 3.1], target = [0, 0.62, 0];
const forward = norm(target.map((v, i) => v - eye[i]));
const side = norm([-forward[2], 0, forward[0]]);
const up = [side[1] * forward[2] - side[2] * forward[1], side[2] * forward[0] - side[0] * forward[2], side[0] * forward[1] - side[1] * forward[0]];

const shade = (shapes, x, y, zoom) => {
  const d = norm(forward.map((f, i) => f * zoom + side[i] * x + up[i] * y));
  const t = march(shapes, eye, d, 8);
  if (t < 0) {
    // The ground catches the shadow alone.
    const g = -eye[1] / d[1];
    if (g < 0) return [0, 0, 0, 0];
    const p = eye.map((e, i) => e + d[i] * g);
    let open = 1;
    for (let s = 0.03, i = 0; i < 24 && s < 3; i++) { const h = scene(shapes, p.map((v, k) => v + LIGHT[k] * s))[0]; open = min(open, (h * 7) / s); s += clamp(h, 0.03, 0.25); }
    const contact = exp(-max(scene(shapes, p)[0], 0) * 5) * 0.35;
    return [0, 0, 0, clamp((1 - clamp(open)) * 0.5 + contact, 0, 0.7)];
  }
  const p = eye.map((e, i) => e + d[i] * t), e = 0.001;
  const f = (a, b, c) => scene(shapes, [p[0] + a, p[1] + b, p[2] + c])[0];
  const n = norm([f(e, 0, 0) - f(-e, 0, 0), f(0, e, 0) - f(0, -e, 0), f(0, 0, e) - f(0, 0, -e)]);
  const hit = scene(shapes, p), glow = hit[2] || 0, base = hit[1](p, n);
  let open = 1;
  for (let s = 0.03, i = 0; i < 24 && s < 3; i++) { const h = scene(shapes, p.map((v, k) => v + n[k] * 0.01 + LIGHT[k] * s))[0]; open = min(open, (h * 9) / s); s += clamp(h, 0.03, 0.25); }
  const lit = max(dot(n, LIGHT), 0) * clamp(open), sky = 0.5 + 0.5 * n[1];
  const half = norm(LIGHT.map((l, i) => l - d[i]));
  const shine = max(dot(n, half), 0) ** 38 * 0.28 * clamp(open);
  const rim = (1 - max(-dot(n, d), 0)) ** 3 * 0.12;
  return [...base.map((c) => c * (lit * 1.7 + sky * 0.42 + glow) + shine + rim), 1];
};

const tone = (c) => clamp(c / (c * 0.28 + 0.86)) ** (1 / 2.2);
const draw = (name, size, zoom) => {
  const out = new Uint8Array(size * size * 4), S = 3;
  for (let j = 0; j < size; j++) for (let i = 0; i < size; i++) {
    const sum = [0, 0, 0, 0];
    for (let k = 0; k < S * S; k++) {
      const x = (i + ((k % S) + 0.5) / S) / size, y = (j + (floor(k / S) + 0.5) / S) / size;
      const c = TEXTURES[name] ? [...TEXTURES[name](x, y), 1] : shade(SCENES[name], x * 2 - 1, 1 - y * 2, zoom);
      for (let q = 0; q < 3; q++) sum[q] += c[q] * c[3];
      sum[3] += c[3];
    }
    const o = (j * size + i) * 4;
    for (let q = 0; q < 3; q++) out[o + q] = sum[3] ? tone(sum[q] / sum[3]) * 255 : 0;
    out[o + 3] = (sum[3] / (S * S)) * 255;
  }
  return out;
};
const save = (path, width, height, data) => writeFileSync(path, Buffer.concat([Buffer.from(`P7\nWIDTH ${width}\nHEIGHT ${height}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n`), data]));

const folder = process.argv[2] || ".";
// The order is the one of the numbers that data.js gives.
const NAMES = ["crate", "floor", "wall", "sphere", "pillar", "ring", "lamp", "tiles", "brick", "wood", "sky", "post", "sample", "shapes", "steel", "paint", "glow", "slab"];
const ZOOM = { sample: 2.3, floor: 2.55 };
if (process.argv[3]) {
  const n = Number(process.argv[3]), size = 300;
  SCENES.runner = runner(n / 12);
  save(`${folder}/runner-${n}.pam`, size, size, Buffer.from(draw("runner", size, 2.75)));
  process.exit();
}
const T = 192, sprite = Buffer.alloc(T * 7 * T * 3 * 4);
NAMES.forEach((name, n) => {
  const tile = draw(name, T, ZOOM[name] || 2.75), left = (n % 7) * T, top = floor(n / 7) * T;
  for (let j = 0; j < T; j++) Buffer.from(tile.buffer, j * T * 4, T * 4).copy(sprite, ((top + j) * T * 7 + left) * 4);
});
save(`${folder}/sprite.pam`, T * 7, T * 3, sprite);
save(`${folder}/ball.pam`, 520, 520, Buffer.from(draw("brick", 520, 3.6)));
