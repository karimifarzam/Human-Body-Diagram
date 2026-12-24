// Accumulation, glow, outline, film response.
@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var a: texture_2d<f32>;
@group(0) @binding(2) var b: texture_2d<f32>;
@group(0) @binding(3) var g: texture_2d<f32>;
@group(0) @binding(4) var lin: sampler;
@group(0) @binding(5) var core: texture_2d<f32>;

struct V { @builtin(position) p: vec4f, @location(0) uv: vec2f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let q = vec2f(f32(i & 1u) * 2.0, f32(i >> 1u) * 2.0);
  return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y));
}

// a: new sample, b: running mean
@fragment fn fs_accumulate(v: V) -> @location(0) vec4f {
  let px = vec2i(v.p.xy);
  let x = textureLoad(a, px, 0);
  let m = textureLoad(b, px, 0);
  let n = F.mode.z;
  let r = mix(m, x, 1.0 / n);
  // Half floats run out of steps after ~100 samples; dither so the mean keeps moving
  let ulp = exp2(floor(log2(max(abs(r), vec4f(1e-5)))) - 10.0);
  let h = hash3(vec3u(vec2u(px), u32(n) + 977u));
  return r + ulp * (vec4f(h, h.x) - 0.5) * step(1.5, n);
}

@fragment fn fs_down(v: V) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(a));
  var c = textureSampleLevel(a, lin, v.uv, 0.0) * 4.0;
  c += textureSampleLevel(a, lin, v.uv + t * vec2f(-1.0, -1.0), 0.0);
  c += textureSampleLevel(a, lin, v.uv + t * vec2f(1.0, -1.0), 0.0);
  c += textureSampleLevel(a, lin, v.uv + t * vec2f(-1.0, 1.0), 0.0);
  c += textureSampleLevel(a, lin, v.uv + t * vec2f(1.0, 1.0), 0.0);
  return c / 8.0;
}

fn agx(c: vec3f) -> vec3f {
  let m = mat3x3f(0.842479062253094, 0.0423282422610123, 0.0423756549057051, 0.0784335999999992, 0.878468636469772, 0.0784336, 0.0792237451477643, 0.0791661274605434, 0.879142973793104);
  let mi = mat3x3f(1.19687900512017, -0.0528968517574562, -0.0529716355144438, -0.0980208811401368, 1.15190312990417, -0.0980434501171241, -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
  var v = clamp((log2(max(m * c, vec3f(1e-7))) + 12.47393) / 16.5, vec3f(0.0), vec3f(1.0));
  let v2 = v * v; let v4 = v2 * v2;
  v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
  // Look: deeper contrast and richer colour
  v = pow(max(v, vec3f(0.0)), vec3f(1.32));
  let l = dot(v, vec3f(0.2126, 0.7152, 0.0722));
  v = l + (v - l) * 1.16;
  return clamp(mi * v, vec3f(0.0), vec3f(1.0));
}

fn scene(px: vec2i) -> vec4f {
  let q = clamp(px, vec2i(0), vec2i(F.size.xy) - 1);
  return mix(textureLoad(a, q, 0), textureLoad(b, q, 0), F.opt.w);
}

fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.6, 0.1)); }

@fragment fn fs_final(v: V) -> @location(0) vec4f {
  let px = vec2i(v.p.xy);
  var s = scene(px);
  let n = scene(px + vec2i(0, -1)); let u = scene(px + vec2i(0, 1));
  let w = scene(px + vec2i(-1, 0)); let e = scene(px + vec2i(1, 0));
  // Cheap edge smoothing while moving; the accumulated image is already clean
  if (F.opt.w < 0.98) {
    let l = vec4f(luma(n.rgb), luma(u.rgb), luma(w.rgb), luma(e.rgb));
    let c = luma(s.rgb);
    let hi = max(max(max(l.x, l.y), max(l.z, l.w)), c); let lo = min(min(min(l.x, l.y), min(l.z, l.w)), c);
    let k = smoothstep(0.10, 0.5, (hi - lo) / (hi + 0.02)) * (1.0 - F.opt.w);
    let gx = abs(l.x + l.y - 2.0 * c); let gy = abs(l.z + l.w - 2.0 * c);
    let across = select((w + e) * 0.5, (n + u) * 0.5, gx > gy);
    s = mix(s, mix(s, across, 0.5), k);
  }
  var c = s.rgb;
  if (F.pulse.z + F.pulse.w > 0.0) {
    // The overlay was drawn with this frame's sub-pixel jitter; undo it so lines stay still
    let q = v.uv + vec2f(F.bg0.w, F.bg1.w) * F.size.zw;
    c += textureSampleLevel(core, lin, q, 0.0).rgb + textureSampleLevel(g, lin, q, 0.0).rgb * 0.16;
  }
  c = agx(c * F.opt.y);
  // On paper the backdrop itself is the white point
  if (F.opt.x > 0.5) { c = min(c * 0.949 / agx(F.bg0.rgb * F.opt.y), vec3f(1.0)); }
  // Outline of the selected structure from its own anti-aliased mask
  let far = scene(px + vec2i(-1, -1)).a + scene(px + vec2i(1, -1)).a + scene(px + vec2i(-1, 1)).a + scene(px + vec2i(1, 1)).a;
  let mean = (n.a + u.a + w.a + e.a + far) / 8.0;
  let edge = clamp((mean - s.a) * 2.6, 0.0, 1.0);
  c = mix(c, mix(vec3f(1.0), vec3f(0.08), F.opt.x), edge * 0.9);
  // Fine dither hides banding in the dark backdrop
  let h = hash3(vec3u(vec2u(px), u32(F.mode.y) & 63u));
  c += (h + h.yzx - 1.0) / 255.0;
  return vec4f(c, 1.0);
}
