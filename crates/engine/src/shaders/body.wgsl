// Every solid structure: skinning, muscle bulge, tissue materials, shadow, ghost and pulse passes.
// Parts that fade in or out are thinned pixel by pixel. All others use a version without `discard`,
// so the GPU can reject what is hidden before shading it.
override FADE: f32 = 0.0;
const JOINTS = 136u;     // rig joints, then the same list mirrored
const TRACKS = 120u;     // muscles on a track, then their twins
const STOP = 240u;       // joint numbers from here on are stations of the part's own track

@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var<uniform> J: array<vec4f, 544>;
@group(0) @binding(2) var parts: texture_2d<f32>;
@group(0) @binding(3) var rep: sampler;
@group(0) @binding(4) var fibre: texture_2d<f32>;
@group(0) @binding(5) var cloud: texture_3d<f32>;
@group(0) @binding(6) var cells: texture_3d<f32>;
// Places marked on a part, such as a break in a bone: how many there are, then three entries for each.
// A ball (middle, radius), or all beyond a plane (a point on it, 0). Direction of the plane, and the
// part. Colour, and how soft the edge is in metres.
@group(0) @binding(7) var<uniform> M: array<vec4f, 50>;
// How far each place moves from the man's body to the woman's. Behind the field for all that lies inside
// stands the one for the skin.
@group(0) @binding(8) var shape: texture_3d<f32>;
@group(1) @binding(0) var<uniform> tile: vec4u;
@group(2) @binding(0) var scene_z: texture_2d<f32>;

struct In {
  // 0 for what is stored, 1 for its mirror image
  @builtin(instance_index) half: u32,
  @location(0) pos: vec4u,
  @location(1) joints: vec4u,
  @location(2) weights: vec4f,
  @location(3) nrm: vec2f,
  @location(4) uv: vec2u,
  @location(5) aux: vec4f,
}

struct Body {
  @builtin(position) @invariant clip: vec4f,
  @location(0) wpos: vec3f,
  @location(1) rest: vec3f,
  @location(2) n: vec3f,
  @location(3) uv: vec2f,
  @location(4) aux: vec4f,
  @location(5) @interpolate(flat) id: u32,
  @location(6) @interpolate(flat) half: u32,
}

// 1 for the outside of a surface, -1 for its inside. The mirror image is wound the other way round.
fn side(half: u32, ff: bool) -> f32 {
  return select(-1.0, 1.0, ff != (half == 1u));
}

fn part(i: u32, k: u32) -> vec4f {
  return textureLoad(parts, vec2u((i & 255u) * 4u + k, i >> 8u), 0);
}

// How far a place of the man's body is from where it lies in the woman's; see shape.rs. `skin` is 0 inside,
// 1 for the skin, and in between for what lies between the two.
fn shift(p: vec3f, skin: f32) -> vec3f {
  let q = vec3f(abs(p.x), p.yz);
  let n = vec3f(textureDimensions(shape)) * vec3f(1.0, 1.0, 0.5);
  let g = clamp((q - F.shape[0].xyz) * F.shape[1].xyz, vec3f(0.0), n.zyx - 1.0).zyx + 0.5;
  var d = vec3f(0.0);
  if (skin < 1.0) {
    d = (textureSampleLevel(shape, rep, g / vec3f(n.xy, n.z * 2.0), 0.0).xyz + q * F.shape[2].xyz + F.shape[3].xyz) * (1.0 - skin);
  }
  if (skin > 0.0) {
    let at = vec3f(g.xy, g.z + n.z);
    d += (textureSampleLevel(shape, rep, at / vec3f(n.xy, n.z * 2.0), 0.0).xyz + q * F.shape[4].xyz + F.shape[5].xyz) * skin;
  }
  return vec3f(select(d.x, -d.x, p.x < 0.0), d.yz);
}

// One continuous motion for the whole heart, its vessels included: atria squeeze, then the
// ventricles narrow and twist while the plane of the valves is drawn toward the apex.
fn heartbeat(p0: vec3f) -> vec3f {
  let v = F.beat[0].w; let a = F.beat[1].w;
  let len = 1.0 / length(F.beat[1].xyz);
  let ax = F.beat[1].xyz * len;
  let r = p0 - F.beat[0].xyz;
  let s = dot(r, F.beat[1].xyz);
  var side = r - ax * dot(r, ax);
  let wv = smoothstep(-0.12, 0.45, s);
  let wa = smoothstep(-0.85, -0.45, s) * (1.0 - smoothstep(-0.15, 0.15, s));
  let turn = 0.16 * v * smoothstep(0.0, 1.0, s);
  side = side * cos(turn) + cross(ax, side) * sin(turn);
  side *= 1.0 - 0.17 * v * wv - 0.09 * a * wa;
  let along = s + 0.12 * v * smoothstep(-0.95, -0.1, s) * (1.0 - smoothstep(0.1, 1.0, s));
  return F.beat[0].xyz + side + ax * along * len;
}

// Dual quaternion of a joint, or of a station on track `t`
struct Dual { q: vec4f, t: vec4f }
fn joint(j: u32, o: u32, t: u32) -> Dual {
  if (j >= STOP) {
    let x = vec2u((t & 31u) * 32u + (j - STOP) * 2u, 32u + (t >> 5u));
    return Dual(textureLoad(parts, x, 0), textureLoad(parts, x + vec2u(1u, 0u), 0));
  }
  return Dual(J[(j + o) * 2u], J[(j + o) * 2u + 1u]);
}

// `least` is how far it is drawn outward on screen, `lean` how far it is drawn in front of what lies below
struct Posed { p: vec3f, n: vec3f, rest: vec3f, id: u32, least: f32, lean: f32 }

fn pose(v: In) -> Posed {
  var p = F.lo.xyz + vec3f(v.pos.xyz) / 65535.0 * F.ext.xyz;
  var n = oct_decode(v.nrm);
  let rest = p;
  var id = v.pos.w;
  let own = part(id, 3u);
  // The twin, the track, whether this is stored as it lies in the woman's body, whether its corners say
  // themselves how much they go by the field for the skin: those of fat, or those of a tube; and whether
  // it marks where a muscle is attached
  let code = u32(own.x);
  let slot = (code >> 13u) & 127u;
  let mirrored = v.half == 1u;
  if (F.shape[0].w > 0.0) {
    let k = F.shape[0].w - f32((code >> 20u) & 1u);
    if (k != 0.0) {
      let bare = u32(part(id, 0u).w + 0.5) == 10u;
      var skin = select(0.0, 1.0, bare);
      if ((code & (1u << 21u)) != 0u) { skin = f32(v.uv.x) / 1024.0; }
      if ((code & (1u << 22u)) != 0u) { skin = v.aux.z; }
      // The surface turns as two short ways across it do. Those near the skin are as long as a cell of the
      // grid, whose edges would show otherwise. The skin itself knows how it lies in her.
      let u = normalize(cross(select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), abs(n.y) < 0.8), n)) * mix(0.003, 0.008, skin);
      let w = cross(n, u);
      let here = shift(p, skin);
      if (bare) {
        // stored as the way from the one in him, in steps of which 2048 lead around
        let from_his = vec2i(v.uv >> vec2u(5u)) - 1024 + vec2i(floor((v.nrm + 1.0) * 1023.5 + 0.25));
        n = normalize(mix(n, oct_decode(vec2f(from_his & vec2i(2047)) / 1023.0 - 1.0), clamp(k, 0.0, 1.0)));
      } else {
        n = normalize(cross(u + k * (shift(p + u, skin) - here), w + k * (shift(p + w, skin) - here)));
      }
      p += k * here;
    }
  }
  if (mirrored) { id = code & 8191u; }
  let d = part(id, 2u);
  // Belly swells as the muscle shortens (constant volume); tendon keeps its girth.
  p += n * (max(d.x, 0.0) * v.aux.w * 0.05 * (1.0 - v.aux.z));
  if (d.y < 0.0) {
    p = heartbeat(p);
  } else {
    p = own.yzw + (p - own.yzw) * d.y;   // lungs filling
  }
  if (mirrored) { p.x = -p.x; n.x = -n.x; }

  let o = select(0u, JOINTS, mirrored);
  let track = slot + select(0u, TRACKS, mirrored);
  let first = joint(v.joints.x, o, track);
  var q = first.q * v.weights.x;
  var t = first.t * v.weights.x;
  for (var k = 1u; k < 4u; k++) {
    if (v.weights[k] > 0.0) {
      let a = joint(v.joints[k], o, track);
      let w = v.weights[k] * select(-1.0, 1.0, dot(a.q, first.q) >= 0.0);
      q += a.q * w; t += a.t * w;
    }
  }
  let l = 1.0 / length(q);
  q *= l; t *= l;
  p += 2.0 * cross(q.xyz, cross(q.xyz, p) + q.w * p) + 2.0 * (q.w * t.xyz - t.w * q.xyz + cross(q.xyz, t.xyz));
  n += 2.0 * cross(q.xyz, cross(q.xyz, n) + q.w * n);
  // Thin nerves and vessels must not break into dots, nor small nodes vanish, when seen from afar
  let px = F.opt.z * max(1.0, F.size.y * 0.001);
  var least = max(-d.x, 0.0) * px;
  // Skin, fat and what runs near its surface: moved toward the eye they keep their place on screen, and
  // no gap opens where two faces meet at an edge
  var lean = 0.0;
  if ((code & (1u << 21u)) != 0u || part(id, 0u).w == 10.0) { lean = least; least = 0.0; }
  if ((code & (1u << 22u)) != 0u) { lean = 2.6 * px * smoothstep(0.5, 1.0, v.aux.z); }
  // Where a muscle is attached the mark lies on the bone, and each has its own corners
  if ((code & (1u << 23u)) != 0u) { lean = 0.0006; }
  return Posed(p, n, rest, id, least, lean);
}

// Where on the texture, or for skin how much of it is lip and nail
fn texture_at(v: In, id: u32) -> vec2f {
  if (part(id, 0u).w == 10.0) { return vec2f(v.uv & vec2u(31u)) / 31.0; }
  return vec2f(v.uv) / 1024.0;
}

@vertex fn vs(v: In) -> Body {
  let s = pose(v);
  let p = s.p + s.n * s.least + normalize(F.eye.xyz - s.p) * s.lean;
  var o: Body;
  o.clip = F.vp * vec4f(p, 1.0);
  o.wpos = p;
  o.rest = s.rest;
  o.n = s.n;
  o.uv = texture_at(v, s.id);
  o.aux = v.aux;
  o.id = s.id;
  o.half = v.half;
  return o;
}

// Light in thin tubes keeps a minimum width on screen so a signal can be followed from afar
@vertex fn vs_pulse(v: In) -> Body {
  let s = pose(v);
  let grow = s.least + F.opt.z * select(0.4, 1.2, F.pulse.w > 1.0);
  var o: Body;
  o.clip = F.vp * vec4f(s.p + s.n * grow + normalize(F.eye.xyz - s.p) * s.lean, 1.0);
  o.wpos = s.p;
  o.rest = s.rest;
  o.n = s.n;
  o.uv = texture_at(v, s.id);
  o.aux = v.aux;
  o.id = s.id;
  o.half = v.half;
  return o;
}

@vertex fn vs_shadow(v: In) -> @builtin(position) vec4f {
  return F.lvp[tile.x] * vec4f(pose(v).p, 1.0);
}

struct G {
  @location(0) albedo: vec4f,   // sqrt colour, roughness
  @location(1) nrm: vec4f,      // octahedral normal, occlusion, translucency
  @location(2) z: f32,
  @location(3) id: u32,
}

fn grad_u(p: vec3f, u: f32, n: vec3f) -> vec3f {
  let px = dpdx(p); let py = dpdy(p);
  let a = cross(py, n); let b = cross(n, px);
  let det = dot(px, a);
  return (a * dpdx(u) + b * dpdy(u)) * sign(det) / max(abs(det), 1e-14);
}

struct Surf { c: vec3f, rough: f32, n: vec3f, sss: f32 }

fn bump(n: vec3f, g: vec3f, k: f32) -> vec3f {
  let d = (g - 0.5) * k;
  return normalize(n - (d - n * dot(d, n)));
}

// Fibre relief; squeezed fibres must not turn the surface away from the light
fn ridge(n: vec3f, g: vec3f) -> vec3f {
  return normalize(n - g * min(1.0, 0.65 / max(length(g), 1e-5)));
}

fn tissue(v: Body, base: vec3f, mat: u32, n0: vec3f, act: f32) -> Surf {
  var s = Surf(base, 0.5, n0, 0.5);
  let mask = v.aux.z;
  let ca = textureSample(cloud, rep, v.rest * 21.0);
  let cb = textureSample(cloud, rep, v.rest * 83.0 + 0.31);
  // One cell pattern, sized for what it stands for: pores of bone and skin, or lobules
  let ce = textureSample(cells, rep, v.rest * select(select(57.0, 240.0, mat == 10u), 190.0, mat == 0u));
  let f = textureSample(fibre, rep, v.uv);
  let f2 = textureSample(fibre, rep, v.uv * vec2f(0.29, 0.45) + vec2f(0.37, 0.11));
  // Slopes are taken here for every tissue: browsers refuse them once the ways part
  let gu = grad_u(v.wpos, v.uv.x, n0);
  let gv = grad_u(v.wpos, v.uv.y, n0);
  let du = dpdx(v.uv); let dv = dpdy(v.uv);
  let rx = dpdx(v.rest); let ry = dpdy(v.rest);
  switch mat {
    case 1u, 14u: {
      // Muscle: fascicles, thin fascia film, tendon fraying into the belly
      let t = smoothstep(0.32, 0.68, mask + (f.b - 0.5) * 0.55 * smoothstep(0.02, 0.4, mask) * smoothstep(0.98, 0.6, mask));
      let h = f.r * 0.62 + f2.r * 0.38;
      var red = base * (0.44 + 0.95 * h) * (0.84 + 0.32 * ca.r);
      red = mix(red, red * vec3f(1.18, 1.02, 0.92), smoothstep(0.35, 0.8, f.b));
      let film = smoothstep(0.46, 0.95, f2.a * 0.75 + ca.r * 0.28) * 0.24 * (1.0 - 0.55 * act);
      red = mix(red, vec3f(0.50, 0.37, 0.31), film * (0.35 + 0.65 * h));
      let white = vec3f(0.74, 0.66, 0.54) * (0.80 + 0.30 * f.b) * (0.92 + 0.16 * cb.r);
      s.c = mix(red, white, t);
      let slope = ((f.g - 0.5) * 0.030 + (f2.g - 0.5) * 0.050) * mix(1.0, 0.45, t);
      s.n = ridge(n0, gu * slope);
      s.n = bump(s.n, cb.gba, 0.10);
      s.rough = mix(0.47 - 0.10 * film, 0.34, t) + 0.10 * (cb.r - 0.5);
      s.sss = mix(0.85, 0.55, t);
    }
    case 0u: {
      // Bone, with cartilage where the mask says so
      let tone = 0.70 + 0.46 * ca.r;
      var b = base * tone * mix(vec3f(1.06, 0.97, 0.86), vec3f(1.0), smoothstep(0.35, 0.65, cb.r));
      b *= 1.0 - 0.10 * smoothstep(0.25, 0.0, ce.r) * smoothstep(0.42, 0.62, ca.r);
      let cart = vec3f(0.58, 0.61, 0.58) * (0.94 + 0.1 * ca.r);
      let t = smoothstep(0.35, 0.65, mask);
      s.c = mix(b, cart, t);
      s.n = bump(bump(n0, cb.gba, 0.20 * (1.0 - t)), ce.gba, 0.12 * (1.0 - t));
      s.rough = mix(0.52 + 0.12 * (cb.r - 0.5), 0.24, t);
      s.sss = mix(0.35, 0.6, t);
    }
    case 2u: {
      s.c = base * (0.80 + 0.34 * f.b) * (0.90 + 0.2 * ca.r);
      s.n = bump(n0, cb.gba, 0.34);
      s.rough = 0.40; s.sss = 0.5;
    }
    case 3u, 18u: {
      s.c = base * (0.86 + 0.28 * ca.r);
      s.n = bump(n0, cb.gba, 0.22);
      s.rough = 0.34; s.sss = 0.9;
    }
    case 20u: {
      // Fascia: two layers of collagen crossing over whatever lies below, joined by strong lengthwise
      // cords where the sheet is dense. Seen edge-on there is more of it in the way.
      let dense = v.aux.w;
      let a = v.uv.x + 3.0 * v.uv.y; let b = v.uv.x - 3.0 * v.uv.y;
      let fa = textureSampleGrad(fibre, rep, vec2f(a, v.uv.y), vec2f(du.x + 3.0 * du.y, du.y), vec2f(dv.x + 3.0 * dv.y, dv.y));
      let fb = textureSampleGrad(fibre, rep, vec2f(b, v.uv.y), vec2f(du.x - 3.0 * du.y, du.y), vec2f(dv.x - 3.0 * dv.y, dv.y));
      let strap = smoothstep(0.55, 0.95, dense);
      let cord = f.r * 0.6 + f.b * 0.4;
      let weave = mix(max(fa.r * fa.r, fb.r * fb.r), cord, strap);
      let below = mix(vec3f(0.60, 0.43, 0.23), vec3f(0.36, 0.085, 0.055), smoothstep(0.05, 0.75, mask)) * (0.84 + 0.32 * ca.r);
      let veil = clamp(0.10 + 0.62 * dense + (weave - 0.42) * mix(0.62, 0.75, strap) * (1.0 - 0.30 * dense) + 0.34 * (ca.r - 0.5) + 0.16 * (cb.r - 0.5), 0.02, 0.97);
      let nv = clamp(dot(n0, normalize(F.eye.xyz - v.wpos)), 0.22, 1.0);
      let film = vec3f(0.80, 0.725, 0.65) * mix(0.86 + 0.20 * weave, 0.60 + 0.72 * weave, strap);
      s.c = mix(below, film, 1.0 - pow(1.0 - veil, 1.0 / nv));
      let ga = (gu + 3.0 * gv) * (fa.g - 0.5); let gb = (gu - 3.0 * gv) * (fb.g - 0.5);
      s.n = ridge(n0, mix(ga + gb, gu * (f.g - 0.5) * 3.2, strap) * 0.0050);
      s.n = bump(s.n, cb.gba, 0.10);
      s.rough = 0.35 + 0.12 * (cb.r - 0.5) - 0.06 * strap; s.sss = 0.5;
    }
    case 23u: {
      // Fat: lobules, each made of smaller ones, in thin bags of white fibre. Where it is only a film the
      // fibre shows and the fat lies in it in islands; in palm, sole and scalp the bags are tight and thick.
      let tight = v.aux.w; let cut = smoothstep(0.3, 0.9, mask);
      let k = 22.0;
      let at = v.rest + (cb.gba - 0.5) * 0.0030 + (ca.gba - 0.5) * 0.0060;
      let lobe = textureSampleGrad(cells, rep, at * k, rx * k, ry * k);
      let wall = smoothstep(mix(0.10, 0.26, tight) + 0.05 * (ca.r - 0.5), 0.0, lobe.r);
      let seam = smoothstep(0.16, 0.0, ce.r) * mix(0.30, 0.45, tight);
      let gold = base * mix(vec3f(1.05, 0.93, 0.74), vec3f(0.98, 1.02, 1.12), smoothstep(0.32, 0.68, ca.r)) * (0.90 + 0.20 * cb.r);
      let bag = vec3f(0.74, 0.64, 0.50) * (0.90 + 0.20 * cb.r);
      let full = smoothstep(0.10, 0.95, v.uv.y / mix(3.4, 2.4, tight) + 0.55 * (ca.r - 0.5) + 0.30 * (lobe.r - 0.35));
      let film = mix(vec3f(0.66, 0.44, 0.27), vec3f(0.76, 0.62, 0.42), smoothstep(0.3, 0.7, cb.r));
      s.c = mix(film, gold, full);
      s.c = mix(s.c, bag, clamp(max(wall * mix(0.55, 0.88, tight), seam) + 0.10 * tight, 0.0, 0.95));
      // Here and there a small vessel follows the fibres
      s.c = mix(s.c, vec3f(0.42, 0.10, 0.07), 0.42 * smoothstep(0.045, 0.0, lobe.r) * smoothstep(0.56, 0.66, ca.r));
      // The relief gives way where a pixel covers more than a lobule, as at a glancing angle
      let wide = max(length(rx), length(ry)) * k * 7.0;
      let round = (1.0 - lobe.r) * (1.0 - 0.7 * cut) * (0.35 + 0.65 * full) / (1.0 + 5.0 * wide * wide);
      s.n = bump(n0, vec3f(0.5) + (lobe.gba - 0.5) * round, mix(0.90, 0.65, tight));
      s.n = bump(bump(s.n, ce.gba, 0.20 * (1.0 - 0.5 * cut) / (1.0 + 30.0 * wide * wide)), cb.gba, 0.06);
      s.rough = 0.33 + 0.10 * (cb.r - 0.5) + 0.08 * tight; s.sss = 0.9;
    }
    case 4u, 5u: {
      s.c = base * (0.86 + 0.28 * cb.r);
      s.n = bump(n0, cb.gba, 0.10);
      s.rough = 0.30; s.sss = 0.65;
    }
    case 6u: {
      s.c = base * (0.78 + 0.36 * f2.b);
      s.n = ridge(n0, gu * (f2.g - 0.5) * 0.004);
      s.rough = 0.42; s.sss = 0.7;
    }
    case 21u, 22u: {
      // Lymph vessels: a thin wall over pale fluid, drawn in at every valve like beads on a string
      let metres = F.lo.w * 1024.0 / 65535.0;
      let at = v.uv.y * metres / 0.0065;
      let near = smoothstep(0.42, 0.10, (abs(du.y) + abs(dv.y)) * metres / 0.0065);
      s.c = base * (0.90 + 0.20 * cb.r) * (1.0 - 0.16 * near * smoothstep(0.10, 1.0, cos(at * 2.0 * PI)));
      s.n = normalize(n0 + gv * (metres * 0.26 * near * sin(at * 2.0 * PI)));
      s.rough = 0.28; s.sss = 0.12;
    }
    case 7u: {
      s.c = base * (0.86 + 0.26 * ca.r) * mix(vec3f(1.05, 0.93, 0.92), vec3f(1.0), smoothstep(0.3, 0.7, cb.r));
      s.n = bump(n0, cb.gba, 0.16);
      s.rough = 0.30; s.sss = 0.9;
    }
    case 9u: {
      let wall = smoothstep(0.16, 0.0, ce.r);
      s.c = mix(base * (0.84 + 0.32 * ca.r), base * vec3f(0.50, 0.42, 0.45), wall * 0.55);
      s.n = bump(bump(n0, ce.gba, 0.16), cb.gba, 0.16);
      s.rough = 0.36; s.sss = 0.9;
    }
    case 10u: {
      s.c = base * mix(vec3f(1.025, 0.965, 0.95), vec3f(0.985, 1.01, 1.015), smoothstep(0.30, 0.70, ca.r));
      // Lips and nails by texture coordinate, hair by mask
      let lip = v.uv.x; let nail = v.uv.y;
      s.c = mix(s.c, vec3f(0.42, 0.145, 0.120) * (0.88 + 0.24 * cb.r), lip * 0.78);
      s.c = mix(s.c, vec3f(0.62, 0.40, 0.32), nail * 0.8);
      s.c = mix(s.c, vec3f(0.030, 0.018, 0.012), select(0.62 * smoothstep(0.05, 0.95, mask), 1.0, mask > 0.998));
      s.n = bump(bump(n0, cb.gba, 0.08), ce.gba, 0.10 * (1.0 - nail));
      s.rough = mix(mix(0.46, 0.33, max(lip * 0.7, nail)), 0.55, mask); s.sss = 0.55 * (1.0 - 0.8 * mask);
    }
    case 12u: {
      s.c = base * (0.84 + 0.30 * ca.r) * mix(vec3f(1.1, 0.88, 0.86), vec3f(1.0), smoothstep(0.42, 0.56, cb.r));
      s.n = bump(bump(n0, cb.gba, 0.20), ca.gba, 0.10);
      s.rough = 0.28; s.sss = 0.9;
    }
    case 17u: { s.rough = 0.16; s.sss = 0.5; s.c = base * (0.94 + 0.12 * ca.r); }
    case 15u: {
      // The mask holds the distance from the middle of the pupil; the white of the eye is 1
      let r = mask * 8.0;
      let rays = 0.72 + 0.7 * textureSampleLevel(cloud, rep, v.rest * 420.0, 0.0).r;
      let iris = mix(vec3f(0.115, 0.052, 0.020), vec3f(0.235, 0.120, 0.045), smoothstep(5.4, 2.6, r)) * rays * (1.0 - 0.75 * smoothstep(4.9, 6.2, r));
      let white = vec3f(0.80, 0.765, 0.725) * (0.93 + 0.10 * ca.r);
      s.c = mix(mix(iris, vec3f(0.004), smoothstep(2.05, 1.75, r)), white, smoothstep(0.955, 0.99, mask));
      s.rough = 0.12; s.sss = 0.35 * smoothstep(0.9, 1.0, mask);
    }
    case 19u: { s.rough = 0.05; s.sss = 0.3; }
    case 16u: { s.c = base * (0.92 + 0.16 * ca.r); s.n = bump(n0, cb.gba, 0.10); s.rough = 0.30; s.sss = 0.7; }
    default: {
      let wall = smoothstep(0.14, 0.0, ce.r);
      s.c = base * (0.82 + 0.34 * ca.r) * (1.0 - 0.12 * wall) * mix(vec3f(1.05, 0.92, 0.90), vec3f(1.0), smoothstep(0.35, 0.6, cb.r));
      s.n = bump(bump(n0, cb.gba, 0.18), ce.gba, 0.05);
      s.rough = 0.29; s.sss = 0.85;
    }
  }
  return s;
}

fn marked(id: u32, rest: vec3f) -> vec4f {
  var c = vec4f(0.0);
  for (var k = 0u; k < u32(M[0].x); k++) {
    let a = M[k * 3u + 1u]; let b = M[k * 3u + 2u]; let e = M[k * 3u + 3u];
    if (u32(b.w) != id) { continue; }
    let r = rest - a.xyz;
    let d = select(dot(r, b.xyz), a.w - length(r), a.w > 0.0);
    c = mix(c, vec4f(e.rgb, 1.0), smoothstep(-e.w, e.w, d));
  }
  return c;
}

@fragment fn fs(v: Body, @builtin(front_facing) ff: bool) -> G {
  let st = part(v.id, 1u);
  if (FADE > 0.5) {
    if (st.x <= fract(ign(v.clip.xy) + F.mode.y * 0.61803)) { discard; }
  }
  let c = part(v.id, 0u);
  let d = part(v.id, 2u);
  let toward = normalize(F.eye.xyz - v.wpos);
  var n0 = normalize(v.n) * side(v.half, ff);
  // Where a thin sheet is strained inside out its visible side still faces the viewer
  if (dot(n0, toward) < -0.18) { n0 = -n0; }
  let m = marked(v.id, v.rest);
  let mc = m.rgb / max(m.a, 0.001);
  var s = tissue(v, mix(c.rgb, mc, m.a), u32(c.a + 0.5), n0, st.w);
  // Tendon and cartilage have colours of their own
  s.c = mix(s.c, mc, m.a * v.aux.z);
  // Dimmed context recedes: darker and greyer
  let g = dot(s.c, vec3f(0.3, 0.5, 0.2));
  s.c = mix(s.c, vec3f(g) * 0.42, d.z);
  // Keep detail normals from facing away at grazing angles
  let nv = dot(s.n, toward);
  if (nv < 0.02) { s.n = normalize(s.n + toward * (0.02 - nv)); }
  var o: G;
  o.albedo = vec4f(sqrt(clamp(s.c, vec3f(0.0), vec3f(1.0))), clamp(s.rough, 0.06, 1.0));
  o.nrm = vec4f(oct_encode(s.n), mix(mix(1.0, v.aux.y, 0.35 + 0.65 * F.ext.w), v.aux.x, d.w), s.sss);
  o.z = dot(F.eye.xyz - v.wpos, vec3f(F.view[0].z, F.view[1].z, F.view[2].z));
  o.id = v.id + 1u;
  return o;
}

// ---- Ghosted context: only the nearest layer, brightest where it turns away ----
@fragment fn fs_ghost(v: Body, @builtin(front_facing) ff: bool) -> @location(0) vec4f {
  let z = dot(F.eye.xyz - v.wpos, vec3f(F.view[0].z, F.view[1].z, F.view[2].z));
  let sz = textureLoad(scene_z, vec2u(v.clip.xy), 0).r;
  if (sz > 0.0 && sz < z) { discard; }
  let st = part(v.id, 1u);
  let c = part(v.id, 0u).rgb;
  let n = normalize(v.n) * side(v.half, ff);
  let e = normalize(F.eye.xyz - v.wpos);
  let nv = clamp(dot(n, e), 0.0, 1.0);
  let rim = pow(1.0 - nv, 2.4);
  let r = reflect(-e, n);
  var spec = 0.0; var dif = 0.0;
  for (var i = 0; i < 4; i++) {
    let ax = F.sg[i * 2];
    let co = F.sg[i * 2 + 1].rgb;
    let k = dot(co, vec3f(0.33));
    spec += k * exp(26.0 * (dot(r, ax.xyz) - 1.0));
    dif += k * max(dot(n, ax.xyz) * 0.5 + 0.5, 0.0) * 6.0 / ax.w;
  }
  let lum = dot(c, vec3f(0.3, 0.55, 0.15));
  let tint = mix(vec3f(lum), c, 0.75);
  let paper = F.opt.x;
  let a = st.y * clamp(mix(0.045 + 0.60 * rim, 0.07 + 0.78 * rim, paper), 0.0, 1.0);
  let col = tint * (0.10 + 0.32 * dif) + vec3f(0.10) * spec;
  // Light glass on black, tinted film on white
  return vec4f(mix(col * (0.65 + 0.9 * rim), tint * 0.42, paper) * a + spec * 0.022 * st.y * (1.0 - paper), a);
}

// ---- Travelling light in vessels and nerves ----
@fragment fn fs_pulse(v: Body, @builtin(front_facing) ff: bool) -> @location(0) vec4f {
  // It is added to what is there, so nothing is as good as not drawn
  if (side(v.half, ff) < 0.0) { return vec4f(0.0); }
  let d = part(v.id, 2u);
  let c = part(v.id, 0u);
  let tau = v.uv.y * 1024.0 / 65535.0 * F.lo.w;
  let e = normalize(F.eye.xyz - v.wpos);
  let nv = clamp(abs(dot(normalize(v.n), e)), 0.0, 1.0);
  var k = 0.0;
  let kind = u32(c.a + 0.5);
  if (kind == 6u) {
    // Action potentials: short bright volleys with a refractory tail, or one that is being followed
    let u = (F.pulse.y - tau) / 0.34;
    let x = select(fract(u), u, F.pulse.w > 1.0);
    k = (exp(-pow((x - 0.06) / 0.030, 2.0)) + 0.18 * exp(-max(x - 0.06, 0.0) * 9.0) * step(0.06, x)) * F.pulse.w * v.aux.x;
    let hot = clamp(k * 0.8, 0.0, 1.0);
    let line = select(0.0, 0.10, F.pulse.w > 1.0) * v.aux.x;
    let lit = mix(c.rgb * 3.0, vec3f(3.2, 3.0, 2.3), hot);
    return vec4f(lit * (k + line) * (0.5 + 0.5 * nv) * d.w, k * d.w);
  } else if (kind >= 21u) {
    // Lymph creeps along, squeezed on from valve to valve whatever the heart does
    let x = fract(tau / 0.13 + F.eye.w * 0.16);
    k = (0.75 * pow(x, 3.0) * smoothstep(1.0, 0.94, x) + 0.14) * F.pulse.z;
  } else {
    // Pressure wave outward in arteries, steadier drift home in veins; one for every beat
    let dir = select(1.0, -1.0, kind == 5u);
    let x = fract(F.pulse.x * dir - tau / 0.62);
    let y = select(x, 1.0 - x, dir < 0.0);
    k = (pow(1.0 - y, 3.0) * smoothstep(0.0, 0.05, y) + 0.05) * F.pulse.z;
  }
  let core = 0.35 + 0.65 * nv;
  return vec4f(c.rgb * 3.0 * k * core * d.w, k * d.w);
}
