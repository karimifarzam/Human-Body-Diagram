struct Frame {
  vp: mat4x4f,
  view: mat4x4f,
  lvp: array<mat4x4f, 4>,
  ldir: array<vec4f, 4>,   // xyz toward the light, w depth range of its shadow map in metres
  lrad: array<vec4f, 4>,   // radiance / probability / count
  sg: array<vec4f, 12>,    // six softboxes: (axis, sharpness), (colour, 0)
  eye: vec4f,              // w time
  proj: vec4f,             // tan x, tan y, shift x, shift y
  size: vec4f,             // width, height, 1/width, 1/height
  lo: vec4f,               // w longest path in metres
  ext: vec4f,              // w 1 in the rest pose, 0 once moved
  mode: vec4f,             // x lights (0 while moving), y frame seed, z samples so far, w metres per shadow texel
  opt: vec4f,              // x light theme, y exposure, z metres per pixel at the target, w blend of accumulated image
  bg0: vec4f,
  bg1: vec4f,
  pulse: vec4f,            // x phase of the pulse wave (m), y nerve phase (m), z blood glow, w nerve glow
  beat: array<vec4f, 2>,   // heart: (centre of its valves, ventricles), (long axis / length, atria)
  shape: array<vec4f, 6>,  // the grid `shift` reads: (its corner, how far the body has turned into the woman's), cells per
                           // metre; then an even stretch per metre and its start, inside and for the skin
}

const PI = 3.14159265;

fn oct_encode(n: vec3f) -> vec2f {
  let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
  return select(p, (1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0)), n.z < 0.0);
}

fn oct_decode(e: vec2f) -> vec3f {
  var n = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-n.z, 0.0);
  n = vec3f(n.xy + select(vec2f(t), vec2f(-t), n.xy >= vec2f(0.0)), n.z);
  return normalize(n);
}

fn ign(p: vec2f) -> f32 {
  return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}

fn hash3(p: vec3u) -> vec3f {
  var v = p * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> vec3u(16u);
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return vec3f(v & vec3u(0xffffffu)) / 16777216.0;
}
