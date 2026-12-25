// Deferred lighting. While moving: softboxes in closed form plus one soft shadow.
// At rest: every frame adds real shadowed light samples, so occlusion, penumbrae and
// light glowing through thin tissue converge to the full lighting integral.
@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var g_albedo: texture_2d<f32>;
@group(0) @binding(2) var g_nrm: texture_2d<f32>;
@group(0) @binding(3) var g_z: texture_2d<f32>;
@group(0) @binding(4) var g_id: texture_2d<u32>;
@group(0) @binding(5) var parts: texture_2d<f32>;
@group(0) @binding(6) var shadow: texture_depth_2d;
@group(0) @binding(7) var cmp: sampler_comparison;
@group(0) @binding(8) var g_ao: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn unproject(px: vec2f, z: f32) -> vec3f {
  let ndc = vec2f(px.x * F.size.z * 2.0 - 1.0, 1.0 - px.y * F.size.w * 2.0);
  let v = vec3f((ndc - F.proj.zw) * F.proj.xy * z, -z);
  return F.eye.xyz + v.x * vec3f(F.view[0].x, F.view[1].x, F.view[2].x) + v.y * vec3f(F.view[0].y, F.view[1].y, F.view[2].y) + v.z * vec3f(F.view[0].z, F.view[1].z, F.view[2].z);
}

fn backdrop(px: vec2f) -> vec3f {
  let q = (px * F.size.zw - vec2f(0.5, 0.42)) * vec2f(F.size.x * F.size.w, 1.0);
  return mix(F.bg0.rgb, F.bg1.rgb, smoothstep(0.05, 0.95, length(q)));
}

// ---- Spherical-Gaussian lights ----
fn sg_diffuse(mu: f32, k: f32) -> f32 {
  let em = exp(-k); let em2 = em * em; let r = 1.0 / k;
  let scale = 1.0 + 2.0 * em2 - r;
  let bias = (em - em2) * r - em2;
  let x = sqrt(max(1.0 - scale, 0.0));
  let x0 = 0.36 * mu; let x1 = 0.694 * x;
  let q = x0 + x1;
  let y = select(max(mu, 0.0), q * q / max(x, 1e-4), abs(x0) <= x1);
  return (scale * y + bias) * 2.0 * PI * r * (1.0 - em2);
}

fn sg_spec(n: vec3f, e: vec3f, ax: vec4f, m2: f32, nv: f32) -> f32 {
  // GGX lobe as a warped Gaussian, integrated against the light in closed form
  let r = reflect(-e, n);
  let ks = 2.0 / m2 / (4.0 * max(nv, 0.12));
  let amp = 1.0 / (PI * m2);
  let l = length(ks * r + ax.w * ax.xyz);
  let ex = exp(l - ks - ax.w) * amp;
  let nl = max(dot(n, r), 0.0);
  let vis = 1.0 / ((nl + sqrt(m2 + (1.0 - m2) * nl * nl)) * (nv + sqrt(m2 + (1.0 - m2) * nv * nv)) + 1e-4);
  return 2.0 * PI * ex * (1.0 - exp(-2.0 * l)) / l * vis * nl;
}

fn ggx(n: vec3f, e: vec3f, l: vec3f, m2: f32, nv: f32, nl: f32, f0: f32) -> f32 {
  let h = normalize(e + l);
  let nh = clamp(dot(n, h), 0.0, 1.0);
  let d = nh * nh * (m2 - 1.0) + 1.0;
  let D = m2 / (PI * d * d);
  let V = 0.5 / (nl * sqrt(m2 + (1.0 - m2) * nv * nv) + nv * sqrt(m2 + (1.0 - m2) * nl * nl) + 1e-4);
  let fr = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(e, h), 0.0, 1.0), 5.0);
  return D * V * fr;
}

// ---- Shadow maps (a 2 x 2 atlas at rest, one full map while moving) ----
fn light_uv(i: u32, p: vec3f) -> vec3f {
  let c = F.lvp[i] * vec4f(p, 1.0);
  return vec3f(c.xy * vec2f(0.5, -0.5) + 0.5, c.z);
}

fn tile_uv(i: u32, uv: vec2f) -> vec2f {
  if (F.mode.x < 1.5) { return uv; }
  return (clamp(uv, vec2f(0.002), vec2f(0.998)) + vec2f(f32(i & 1u), f32(i >> 1u))) * 0.5;
}

fn lit(i: u32, p: vec3f) -> f32 {
  let s = light_uv(i, p);
  if (any(s.xy < vec2f(0.0)) || any(s.xy > vec2f(1.0))) { return 1.0; }
  return textureSampleCompareLevel(shadow, cmp, tile_uv(i, s.xy), s.z);
}

fn depth_inside(i: u32, p: vec3f) -> f32 {
//#if GL
  return 0.05 * (1.0 - lit(i, p));
//#else
  let s = light_uv(i, p);
  let dim = vec2f(textureDimensions(shadow));
  let z = textureLoad(shadow, vec2u(clamp(tile_uv(i, s.xy), vec2f(0.0), vec2f(0.9999)) * dim), 0);
  return max(s.z - z, 0.0) * F.ldir[i].w;
//#endif
}

struct Px { c: vec3f, rough: f32, n: vec3f, ao: f32, sss: f32, p: vec3f, z: f32 }

fn fetch(px: vec2i) -> Px {
  let z = textureLoad(g_z, px, 0).r;
  let a = textureLoad(g_albedo, px, 0);
  let n = textureLoad(g_nrm, px, 0);
  return Px(a.rgb * a.rgb, a.a, oct_decode(n.xy), n.z, n.w, unproject(vec2f(px) + 0.5, z), z);
}

// Ground-truth ambient occlusion (Jimenez et al. 2016) at half resolution, only while moving
@fragment fn fs_ao(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let px = vec2i(p.xy) * 2 + vec2i(vec2u(p.xy).yx & vec2u(1u));
  let z = textureLoad(g_z, px, 0).r;
  if (z <= 0.0) { return vec4f(1.0); }
  let P = unproject(vec2f(px) + 0.5, z);
  let N = oct_decode(textureLoad(g_nrm, px, 0).xy);
  let V = normalize(F.eye.xyz - P);
  let right = vec3f(F.view[0].x, F.view[1].x, F.view[2].x);
  let up = vec3f(F.view[0].y, F.view[1].y, F.view[2].y);
  let R = clamp(F.opt.z * 130.0, 0.012, 0.05);
  let reach = clamp(R / (z * F.proj.y * 2.0 * F.size.w), 6.0, 110.0);
  let r0 = ign(p.xy); let r1 = fract(r0 * 7.13 + 0.37);
  var sum = 0.0;
  for (var i = 0; i < 2; i++) {
    let phi = (f32(i) + r0) * PI * 0.5;
    let d2 = vec2f(cos(phi), sin(phi));
    let dir = right * d2.x + up * d2.y;
    let ortho = dir - dot(dir, V) * V;
    let axis = normalize(cross(dir, V));
    let pn = N - axis * dot(N, axis);
    let ln = max(length(pn), 1e-4);
    let cn = clamp(dot(pn, V) / ln, 0.0, 1.0);
    let n = sign(dot(ortho, pn)) * acos(cn);
    for (var side = -1.0; side <= 1.0; side += 2.0) {
      var ch = cos(n + side * PI * 0.5);
      for (var j = 0; j < 4; j++) {
        let t = (f32(j) + r1) * 0.25;
        let q = px + vec2i(vec2f(d2.x, -d2.y) * side * max(t * t * reach, 1.5 + f32(j)));
        if (any(q < vec2i(0)) || any(q >= vec2i(F.size.xy))) { continue; }
        let zq = textureLoad(g_z, q, 0).r;
        if (zq <= 0.0) { continue; }
        let D = unproject(vec2f(q) + 0.5, zq) - P;
        let l = length(D);
        let w = clamp(2.0 - 2.0 * l / R, 0.0, 1.0);
        ch = max(ch, mix(ch, dot(D, V) / l, w));
      }
      let h = n + clamp(side * acos(clamp(ch, -1.0, 1.0)) - n, -PI * 0.5, PI * 0.5);
      sum += ln * (cn + 2.0 * h * sin(n) - cos(2.0 * h - n)) * 0.25;
    }
  }
  return vec4f(clamp(sum * 0.5, 0.0, 1.0));
}

fn soft_ao(px: vec2i, z: f32) -> f32 {
  let hi = vec2i(textureDimensions(g_ao)) - 1;
  let c = (px - 1) / 2;
  var a = 0.0; var w = 1e-4;
  for (var y = -1; y <= 2; y++) {
    for (var x = -1; x <= 2; x++) {
      let q = clamp(c + vec2i(x, y), vec2i(0), hi);
      let zq = textureLoad(g_z, min(q * 2, vec2i(F.size.xy) - 1), 0).r;
      let k = exp(-abs(zq - z) / (0.0035 + 0.004 * z * F.proj.y));
      a += textureLoad(g_ao, q, 0).r * k; w += k;
    }
  }
  return a / w;
}

// Light that has bounced inside a cavity picks up the tissue's own colour (Jimenez et al. 2016)
fn bounce(ao: f32, c: vec3f) -> vec3f {
  let a = 2.0404 * c - 0.3324; let b = -4.7951 * c + 0.6417; let d = 2.7552 * c + 0.6903;
  return max(vec3f(ao), ((ao * a + b) * ao + d) * ao);
}

// Blood lets only red through. Bone, gristle and other pale tissue holds little of it, and glows amber.
fn pale(c: vec3f) -> f32 { return smoothstep(0.55, 0.8, c.g / max(c.r, 0.01)); }

fn moving(s: Px, px: vec2f) -> vec3f {
  let e = normalize(F.eye.xyz - s.p);
  let nv = clamp(dot(s.n, e), 0.02, 1.0);
  let m2 = pow(s.rough, 4.0);
  let ao = s.ao;
  let occ = bounce(ao, s.c);
  let sw = s.sss;
  var dif = vec3f(0.0); var spec = vec3f(0.0);
  // Soft key shadow
  let key = F.sg[0].xyz;
  let a0 = ign(px) * 6.2831;
  var vis = 0.0;
  let q = s.p + s.n * (F.mode.w * 1.4 + 0.0009);
  let up = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(key.y) > 0.9);
  let tx = normalize(cross(up, key)); let ty = cross(key, tx);
  for (var i = 0; i < 10; i++) {
    let r = sqrt((f32(i) + 0.5) / 10.0) * 0.0055; let a = a0 + f32(i) * 2.399963;
    vis += lit(0u, q + (tx * cos(a) + ty * sin(a)) * r);
  }
  vis *= 0.1;
  for (var i = 0; i < 6; i++) {
    let ax = F.sg[i * 2]; let co = F.sg[i * 2 + 1].rgb;
    let mu = dot(s.n, ax.xyz);
    // Scattering widens the terminator, most in red
    let k = vec3f(ax.w * 1.0, ax.w, ax.w);
    let kr = ax.w * 6.0 / (ax.w + 6.0 / max(sw, 0.05) * 1.0);
    let ir = vec3f(mix(sg_diffuse(mu, ax.w), sg_diffuse(mu * 0.86 + 0.14, max(kr, 1.2)) * (kr / ax.w), 0.55 * sw), sg_diffuse(mu, k.y), sg_diffuse(mu, k.z));
    var v = vec3f(occ);
    var sv = clamp(pow(nv + ao, exp2(-16.0 * m2 - 1.0)) - 1.0 + ao, 0.0, 1.0);
    if (i == 0) {
      let soft = vec3f(vis) + (1.0 - vis) * vis * mix(vec3f(1.0, 0.30, 0.20), vec3f(0.95, 0.58, 0.30), pale(s.c)) * 0.6 * sw;
      v = soft * mix(vec3f(1.0), occ, 0.45); sv *= vis;
    }
    dif += co * ir * v;
    let f = 0.04 + 0.96 * pow(1.0 - nv, 5.0) * (1.0 - s.rough) * 0.6;
    spec += co * sg_spec(s.n, e, ax, m2, nv) * f * sv;
  }
  let sky = mix(F.sg[11].w, F.sg[9].w, s.n.y * 0.5 + 0.5);
  dif += vec3f(1.0, 0.98, 0.95) * sky * PI * occ;
  let coat = 0.5 * pow(1.0 - nv, 4.0) * ao * sky * PI;
  return dif * s.c / PI + spec + coat * 0.25;
}

fn neighbour(px: vec2i, s: Px, off: vec2i) -> Px {
  if (all(off == vec2i(0))) { return s; }
  let q = clamp(px + off, vec2i(0), vec2i(F.size.xy) - 1);
  let z = textureLoad(g_z, q, 0).r;
  if (z <= 0.0 || abs(z - s.z) > 0.004) { return s; }
  return fetch(q);
}

// Light entering at a neighbour, plus light that crossed the tissue from behind
fn soaked(i: u32, q: Px, l: vec3f, off: f32) -> vec3f {
  let c = dot(q.n, l);
  var t = vec3f(0.0);
  if (c > 0.0) { t = vec3f(c * lit(i, q.p + q.n * off)); }
  let inside = depth_inside(i, q.p - q.n * 0.0012) + 0.0006;
  // How far each colour gets
  let far = mix(vec3f(0.0068, 0.0019, 0.0013), vec3f(0.0064, 0.0036, 0.0019), pale(q.c));
  let T = exp(-vec3f(inside) / (far * (0.35 + q.sss)));
  return t + T * clamp(0.28 - c * 0.72, 0.0, 1.0) * 0.55 * q.sss;
}

fn sampled(px: vec2i) -> vec3f {
  let s = fetch(px);
  let e = normalize(F.eye.xyz - s.p);
  let nv = clamp(dot(s.n, e), 0.02, 1.0);
  let m2 = pow(s.rough, 4.0);
  let rnd = hash3(vec3u(vec2u(px), u32(F.mode.y)));
  // Scatter: shade from a neighbour inside the tissue's mean free path, further for red
  let ppm = 1.0 / max(s.z * F.proj.y * 2.0 * F.size.w, 1e-6);
  let ang = rnd.x * 6.2831; let rad = -log(1.0 - rnd.y * 0.98) * s.sss;
  let dir = vec2f(cos(ang), sin(ang)) * rad * ppm;
  let far = neighbour(px, s, vec2i(round(dir * 0.0021)));
  let close = neighbour(px, s, vec2i(round(dir * 0.00065)));
  var sum = vec3f(0.0);
  let n_lights = u32(F.mode.x);
  let off = F.mode.w * 1.3 + 0.0006;
  for (var i = 0u; i < n_lights; i++) {
    let l = F.ldir[i].xyz; let L = F.lrad[i].rgb;
    let nl = dot(s.n, l);
    if (nl > 0.0) { sum += L * ggx(s.n, e, l, m2, nv, nl, 0.04) * nl * lit(i, s.p + s.n * off); }
    let d = vec3f(soaked(i, far, l, off).r, soaked(i, close, l, off).gb);
    sum += L * d * s.c / PI;
  }
  // Interreflection the direct samples miss
  let warm = s.c * s.c * (1.0 - s.ao) * 0.42;
  return sum + warm * F.sg[9].w * 4.0;
}

@fragment fn fs_moving(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let px = vec2i(p.xy);
  let z = textureLoad(g_z, px, 0).r;
  if (z <= 0.0) { return vec4f(backdrop(p.xy), 0.0); }
  let id = textureLoad(g_id, px, 0).r - 1u;
  let st = textureLoad(parts, vec2u((id & 255u) * 4u + 1u, id >> 8u), 0);
  var s = fetch(px);
  s.ao = min(s.ao, soft_ao(px, z)) * mix(1.0, s.ao, 0.35);
  return vec4f(moving(s, p.xy) * (1.0 + st.z * 0.22), st.z);
}

@fragment fn fs_still(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let px = vec2i(p.xy);
  let z = textureLoad(g_z, px, 0).r;
  var c = vec4f(0.0);
  if (z <= 0.0) {
    c = vec4f(backdrop(p.xy), 0.0);
  } else {
    let id = textureLoad(g_id, px, 0).r - 1u;
    let st = textureLoad(parts, vec2u((id & 255u) * 4u + 1u, id >> 8u), 0);
    c = vec4f(min(sampled(px), vec3f(24.0)) * (1.0 + st.z * 0.22), st.z);
  }
  return c;
}
