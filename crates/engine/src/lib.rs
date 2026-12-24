//! Interactive human anatomy renderer (Rust, WebGPU with a WebGL2 fallback).
pub mod atlas;
pub mod body;
pub mod camera;
pub mod gpu;
pub mod noise;
pub mod palette;
pub mod rig;
pub mod studio;
pub mod tubes;
#[cfg(target_arch = "wasm32")]
mod web;

use atlas::Atlas;
use camera::Camera;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use gpu::{Draw, Frame, Gpu, Lists};
use rig::Rig;
use studio::Studio;
use tubes::Lines;

/// Geometry of one system kept for picking and measuring (two coarser levels only)
#[derive(Default)]
struct Mem {
    v0: [usize; 4],
    i0: [usize; 4],
    loaded: [bool; 3],
    pos: Vec<[u16; 4]>,
    skin: Vec<[u8; 8]>,
    idx: [Vec<u32>; 2],
}

/// Displayed state of one part, eased toward its goal
#[derive(Clone, Copy)]
pub struct Look {
    pub solid: f32,
    pub ghost: f32,
    pub light: f32,
    pub dim: f32,
}

/// Sizes shared with the vertex shader
const JOINTS: usize = 136;
const TRACKS: usize = 120;

const HIDDEN: Look = Look { solid: 0.0, ghost: 0.0, light: 0.0, dim: 0.0 };

/// Fine structures keep a least width on screen: what vessels, nerves and lymph nodes gain at
/// the rim, in pixels. Negative, since the shader reads swelling muscle from the same place.
fn slender(mat: u8) -> Option<f32> {
    match mat {
        4..=6 => Some(-0.45),
        11 => Some(-1.1),
        // The sheet rides just clear of the muscles, whose outline is coarser from afar
        20 => Some(-0.8),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct Quality {
    /// largest geometric error tolerated, in pixels
    pub error_px: f32,
    /// samples in a finished still
    pub samples: u32,
    /// light samples per frame at rest (1 or 4)
    pub lights: usize,
}

pub struct Engine {
    pub atlas: Atlas,
    pub rig: Rig,
    pub cam: Camera,
    pub gpu: Gpu,
    pub quality: Quality,
    pub light_theme: bool,
    pub exposure: f32,
    /// Replaces the studio backdrop (centre, edge), for cut-outs
    pub backdrop: Option<[Vec3; 2]>,
    /// pulse overlay: blood glow, nerve glow
    pub glow: [f32; 2],
    glow_now: [f32; 2],
    /// how far the pulses have come: in vessels as a share of a beat, along nerves in metres
    pub phase: [f32; 2],
    /// the same as last drawn
    drawn: [f32; 2],
    /// metres per second along nerves
    pub flow_speed: f32,
    mem: Vec<Mem>,
    lines: Lines,
    look: Vec<Look>,
    goal: Vec<Look>,
    /// activation, swelling, scale
    pub drive: Vec<[f32; 3]>,
    pub pivot: Vec<Vec3>,
    tint: Vec<Vec3>,
    /// skin of each part's centre, to follow it in any pose
    grip: Vec<([u8; 4], [f32; 4])>,
    context: Vec<f32>,
    /// 1 in the rest pose, easing to 0 once the body moves
    settled: f32,
    lists: Lists,
    studio: Studio,
    n: u32,
    pose_dirty: bool,
    parts_dirty: bool,
    dirty: bool,
    time: f64,
    jitter: Vec2,
    last: Option<Frame>,
    lo: Vec3,
    ext: Vec3,
    /// source parts from the outside of the body inward, so what lies underneath is rejected early
    order: Vec<usize>,
    /// what the shadow maps cover: centre, radius
    lamp: (Vec3, f32),
    /// muscles with a measured belly: part, resting length
    pub muscles: Vec<(usize, f32)>,
    /// which vessels and nerves carry the pulse overlay
    lit: Vec<f32>,
    pub vitals: body::Vitals,
}

impl Engine {
    /// `step` is awaited after each slow part of starting up; see `gpu::STEPS`
    pub async fn new(atlas: Atlas, device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, gl: bool, shadow: u32, quality: Quality, step: impl AsyncFn(bool)) -> Engine {
        let n = atlas.parts.len();
        let sys = atlas.keys.len();
        let mut gpu = Gpu::new(device, queue, format, gl, shadow, sys, step).await;
        let mut mem: Vec<Mem> = (0..sys).map(|_| Mem::default()).collect();
        for (s, d) in atlas.man.systems.iter().enumerate() {
            for k in 0..3 {
                mem[s].v0[k + 1] = mem[s].v0[k] + d.levels[k].verts;
                mem[s].i0[k + 1] = mem[s].i0[k] + d.levels[k].indices;
            }
            gpu.alloc_system(s, mem[s].v0[3], mem[s].i0[3]);
        }
        let mut rig = Rig::new(&atlas.man.joints, atlas.man.dofs.clone(), &atlas.man.glides);
        rig.slot = vec![None; n];
        // All left tracks first, then their twins in the same order
        for right in [false, true] {
            for (i, d) in atlas.man.parts.iter().enumerate().filter(|(_, d)| !d.us.is_empty()) {
                let twin = |i: usize| if right { atlas.parts[i].mirror } else { Some(i) };
                if let Some(id) = twin(i) {
                    rig.add_track(id, d, twin, right);
                }
            }
        }
        let name = |i: usize| atlas.man.parts[atlas.parts[i].src].n.as_str();
        let tint = (0..n).map(|i| palette::colour(name(i), atlas.parts[i].mat, atlas.parts[i].flow, atlas.parts[i].src)).collect();
        let (lo, hi) = (Vec3::from(atlas.man.lo), Vec3::from(atlas.man.hi));
        let depth = |i: &usize| match atlas.man.parts[*i].s.as_str() { "skin" => 0, "fascia" => 1, "muscle" => 2, "deep" => 3, _ => 4 };
        let mut order: Vec<usize> = (0..atlas.man.parts.len()).collect();
        order.sort_by_key(depth);
        let mut e = Engine {
            order,
            lamp: (Vec3::ZERO, 1.0),
            muscles: vec![],
            lit: vec![1.0; n],
            vitals: Default::default(),
            rig,
            cam: Camera::new(),
            gpu,
            quality,
            light_theme: false,
            exposure: 1.0,
            backdrop: None,
            glow: [0.0; 2],
            glow_now: [0.0; 2],
            phase: [0.0; 2],
            drawn: [0.0; 2],
            flow_speed: 0.55,
            mem,
            lines: Lines::default(),
            look: vec![HIDDEN; n],
            goal: vec![HIDDEN; n],
            drive: vec![[0.0, 0.0, 1.0]; n],
            pivot: atlas.parts.iter().map(|p| p.centre).collect(),
            tint,
            grip: vec![([0; 4], [1.0, 0.0, 0.0, 0.0]); n],
            context: vec![1.0; sys],
            settled: 1.0,
            lists: Lists::default(),
            studio: Studio::dark(),
            n: 0,
            pose_dirty: true,
            parts_dirty: true,
            dirty: true,
            time: 0.0,
            jitter: Vec2::ZERO,
            last: None,
            lo,
            ext: hi - lo,
            atlas,
        };
        e.muscles = (0..n).filter(|&i| e.atlas.man.parts[e.atlas.parts[i].src].q.len() > 3).map(|i| (i, 0.0)).collect();
        for k in 0..e.muscles.len() {
            e.muscles[k].1 = e.belly(e.muscles[k].0).max(1e-3);
        }
        e.vitals = body::Vitals::new(&e);
        e
    }

    // ---- Loading ----

    /// One decoded geometry pack. `level` counts from coarse (0) to fine (2).
    pub fn chunk(&mut self, s: usize, level: usize, bytes: &[u8]) {
        let d = &self.atlas.man.systems[s].levels[level];
        let (nv, ni) = (d.verts, d.indices);
        let m = &mut self.mem[s];
        let at = [0, nv * 8, nv * 16, nv * 24, nv * 28, nv * 28 + ni * 4];
        let cut = |k: usize| &bytes[at[k]..at[k + 1]];
        self.gpu.write_vertices(s, m.v0[level], [cut(0), cut(1), cut(2), cut(3)]);
        self.gpu.write_indices(s, m.i0[level], cut(4));
        if level < 2 {
            m.pos.resize(m.v0[level + 1].max(m.pos.len()), [0; 4]);
            m.skin.resize(m.v0[level + 1].max(m.skin.len()), [0; 8]);
            let v0 = m.v0[level];
            for i in 0..nv {
                m.pos[v0 + i] = bytemuck::pod_read_unaligned(&bytes[i * 8..i * 8 + 8]);
                m.skin[v0 + i] = bytemuck::pod_read_unaligned(&bytes[at[1] + i * 8..at[1] + i * 8 + 8]);
            }
            m.idx[level] = cut(4).chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        }
        m.loaded[level] = true;
        if level == 0 {
            // Average skinning per part
            let nj = self.rig.names.len();
            let mut acc: std::collections::HashMap<usize, Vec<f32>> = Default::default();
            for (p, k) in m.pos[..nv].iter().zip(&m.skin[..nv]) {
                let a = acc.entry(p[3] as usize).or_insert_with(|| vec![0.0; nj]);
                for c in 0..4 {
                    if (k[c] as usize) < nj {
                        a[k[c] as usize] += k[4 + c] as f32;
                    }
                }
            }
            for (i, a) in acc {
                self.set_grip(i, a);
            }
        }
        self.dirty = true;
    }

    fn set_grip(&mut self, i: usize, a: Vec<f32>) {
        let mut o: Vec<usize> = (0..a.len()).collect();
        o.sort_by(|x, y| a[*y].total_cmp(&a[*x]));
        let s: f32 = o[..4].iter().map(|&j| a[j]).sum::<f32>().max(1e-6);
        let j: [usize; 4] = std::array::from_fn(|k| o[k]);
        let w = j.map(|j| a[j] / s);
        self.grip[i] = (j.map(|j| j as u8), w);
        if let Some(m) = self.atlas.parts[i].mirror {
            self.grip[m] = (j.map(|j| self.rig.mirror[j] as u8), w);
        }
    }

    /// Centrelines of vessels, nerves and ducts.
    pub fn lines(&mut self, bytes: &[u8]) {
        let d = &self.atlas.man.lines;
        self.lines = Lines::decode(bytes, d, self.lo, self.ext);
        let nodes: Vec<f32> = self.lines.nodes.iter().map(|n| n.tau).collect();
        let mesh = self.lines.mesh(self.lo, self.ext, d.tau_max, &|_| 1.0, &|k| nodes[k], false);
        let s = self.atlas.keys.len() - 1;
        self.gpu.alloc_system(s, mesh.a.len(), mesh.idx.len());
        self.gpu.write_vertices(s, 0, [bytemuck::cast_slice(&mesh.a), bytemuck::cast_slice(&mesh.b), bytemuck::cast_slice(&mesh.c), bytemuck::cast_slice(&mesh.d)]);
        self.gpu.write_indices(s, 0, bytemuck::cast_slice(&mesh.idx));
        for (p, r) in &mesh.ranges {
            self.atlas.parts[*p].ranges = Some([*r; 3]);
            if let Some(m) = self.atlas.parts[*p].mirror {
                self.atlas.parts[m].ranges = Some([*r; 3]);
            }
        }
        let nj = self.rig.names.len();
        let mut acc: std::collections::HashMap<usize, Vec<f32>> = Default::default();
        for l in &self.lines.lines {
            let a = acc.entry(l.part).or_insert_with(|| vec![0.0; nj]);
            for q in &self.lines.nodes[l.first..l.first + l.len] {
                for c in 0..4 {
                    a[q.j[c] as usize] += q.w[c];
                }
            }
        }
        for (i, a) in acc {
            self.set_grip(i, a);
        }
        self.mem[s] = Mem { v0: [0, mesh.a.len(), 0, 0], i0: [0, 0, 0, 0], loaded: [true; 3], ..Default::default() };
        self.dirty = true;
    }

    // ---- State ----

    pub fn look(&mut self, i: usize, l: Look, snap: bool) {
        self.goal[i] = l;
        if snap {
            self.look[i] = l;
        }
        self.parts_dirty = true;
    }

    pub fn goal_look(&self, i: usize) -> Look {
        self.goal[i]
    }

    pub fn set_tint(&mut self, i: usize, c: Vec3) {
        self.tint[i] = c;
        self.parts_dirty = true;
    }

    pub fn set_dof(&mut self, i: usize, v: f32) {
        if self.rig.pose[i] != v {
            self.rig.pose[i] = v;
            self.pose_dirty = true;
        }
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.parts_dirty = true;
    }

    /// The view changed: redraw, but part and pose data stand
    pub fn touch_view(&mut self) {
        self.dirty = true;
    }

    /// Whether `tick` would draw anything
    pub fn wants(&mut self, now: f64) -> bool {
        let idle = self.n >= self.quality.samples && !self.dirty && !self.parts_dirty && !self.pose_dirty && !self.cam.moving() && !self.flows();
        if idle {
            self.time = now;
        }
        !idle
    }

    /// Whether anything beats, breathes or travels along vessels and nerves
    fn flows(&self) -> bool {
        self.vitals.stirs() || self.glow != self.glow_now || self.phase != self.drawn || self.glow[1] > 0.0 && self.flow_speed != 0.0
    }

    /// Activation 0..1 of each measured muscle
    pub fn activate(&mut self, v: &[f32]) {
        for (m, a) in self.muscles.iter().zip(v) {
            if (self.drive[m.0][0] - a).abs() > 1e-3 {
                self.drive[m.0][0] = *a;
                self.parts_dirty = true;
            }
        }
        if self.parts_dirty {
            self.swell();
        }
    }

    pub fn set_theme(&mut self, light: bool) {
        self.light_theme = light;
        self.studio = if light { Studio::light() } else { Studio::dark() };
        self.dirty = true;
    }

    /// Centre of a part in the current pose
    pub fn centre(&self, i: usize) -> Vec3 {
        self.sphere(i).0
    }

    /// Ball around a part in the current pose
    pub fn sphere(&self, i: usize) -> (Vec3, f32) {
        let p = &self.atlas.parts[i];
        if self.rig.at_rest {
            return (p.centre, p.radius);
        }
        if let Some((c, d)) = self.rig.spread(i, p.centre) {
            return (c, p.radius + d);
        }
        let (j, w) = &self.grip[i];
        (self.rig.skin(p.centre, j, w), p.radius * 1.25)
    }

    fn ease(&mut self, dt: f32) -> bool {
        let k = 1.0 - (-dt * 11.0).exp();
        let mut moved = false;
        let go = |a: &mut f32, b: f32, moved: &mut bool| {
            if *a != b {
                *a += (b - *a) * k;
                if (*a - b).abs() < 0.012 {
                    *a = b;
                }
                *moved = true;
            }
        };
        for (a, b) in self.look.iter_mut().zip(&self.goal) {
            go(&mut a.solid, b.solid, &mut moved);
            go(&mut a.ghost, b.ghost, &mut moved);
            go(&mut a.light, b.light, &mut moved);
            go(&mut a.dim, b.dim, &mut moved);
        }
        moved
    }

    fn write_parts(&mut self) {
        // How complete each system is decides how much its neighbours' baked shade applies
        let sys = self.atlas.keys.len();
        let (mut seen, mut all) = (vec![0f32; sys], vec![0f32; sys]);
        for (p, l) in self.atlas.parts.iter().zip(&self.look) {
            let v = p.radius * p.radius;
            all[p.sys] += v;
            seen[p.sys] += v * l.solid;
        }
        for s in 0..sys {
            // Baked contact shade is only true at rest with the neighbours in place
            let whole = if all[s] > 0.0 { (seen[s] / all[s] * 3.0 - 2.0).clamp(0.0, 1.0) } else { 0.0 };
            self.context[s] = whole * self.settled;
        }
        for (i, p) in self.atlas.parts.iter().enumerate() {
            let (l, d, c, at) = (self.look[i], self.drive[i], self.tint[i], self.pivot[i]);
            let own = if p.src == i { at } else { at * Vec3::new(-1.0, 1.0, 1.0) };
            let tube = p.sys + 1 == sys;
            // Slot 3 is read before mirroring, so a source part also names its twin
            let twin = p.mirror.unwrap_or(i);
            self.gpu.part_data[i] = [
                c.extend(p.mat as f32),
                Vec4::new(l.solid, l.ghost, l.light, d[0]),
                Vec4::new(slender(p.mat).unwrap_or(d[1]), d[2], l.dim, if tube { self.lit[i] } else { self.context[p.sys] }),
                Vec4::ZERO,
            ];
            let slot = self.rig.slot[i].unwrap_or(0) % (self.rig.tracks.len() / 2).max(1);
            self.gpu.part_data[i][3] = Vec4::new((twin + slot * 4096) as f32, own.x, own.y, own.z);
        }
        self.gpu.write_parts();
    }

    /// Bounding sphere of everything solid or ghosted in the current pose
    pub fn bounds(&self, solid_only: bool) -> (Vec3, f32) {
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for (i, l) in self.goal.iter().enumerate() {
            if self.atlas.parts[i].ranges.is_some() && (l.solid > 0.0 || !solid_only && l.ghost > 0.0) {
                let (c, h) = (self.centre(i), self.atlas.parts[i].half);
                let h = if self.rig.at_rest { h } else { Vec3::splat(h.length() * 0.8) };
                lo = lo.min(c - h);
                hi = hi.max(c + h);
            }
        }
        if lo.x > hi.x { (Vec3::new(0.0, 0.88, 0.0), 0.9) } else { ((lo + hi) * 0.5, (hi - lo).length() * 0.5) }
    }

    fn build_lists(&mut self, f: &Frame, lights: usize) {
        let mut l = Lists::default();
        let eye = self.cam.eye();
        let (r, u, b) = self.cam.axes();
        let (_, k) = self.cam.proj(Vec2::ZERO);
        let ppm1 = self.cam.size.y / (2.0 * k.y); // pixels per metre at one metre
        let near = self.cam.near();
        let push = |v: &mut Vec<Draw>, s: usize, a: u32, n: u32| {
            if n == 0 {
                return;
            }
            if let Some(x) = v.last_mut() {
                if x.0 == s && x.1.end == a {
                    x.1.end = a + n;
                    return;
                }
            }
            v.push((s, a..a + n));
        };
        for m in 0..2 {
            for &i in &self.order {
                let id = if m == 0 { i } else { match self.atlas.parts[i].mirror { Some(x) => x, None => continue } };
                let (p, k0) = (&self.atlas.parts[i], self.look[id]);
                let Some(rg) = p.ranges else { continue };
                if k0.solid <= 0.0 && k0.ghost <= 0.0 {
                    continue;
                }
                let mem = &self.mem[p.sys];
                if !mem.loaded[0] {
                    continue;
                }
                let (at_c, rad) = self.sphere(id);
                let c = at_c - eye;
                let z = -c.dot(b);
                // Outside the view: still needed for shadows, not for the image
                let zf = z.max(near);
                let sx = (c.dot(r) / (k.x * zf) + k.z).abs();
                let sy = (c.dot(u) / (k.y * zf) + k.w).abs();
                let seen = z > -rad && sx < 1.0 + rad / (k.x * zf) * 1.1 && sy < 1.0 + rad / (k.y * zf) * 1.1 || c.length() < rad * 1.2;
                let px = ppm1 / (c.length() - rad).max(near);
                let mut lod = 2;
                while lod > 0 && self.atlas.man.lod_error[lod] * px > self.quality.error_px {
                    lod -= 1;
                }
                while lod < 2 && !mem.loaded[2 - lod] {
                    lod += 1;
                }
                let at = |lod: usize| (mem.i0[2 - lod] as u32 + rg[lod][0], rg[lod][1]);
                let tube = p.sys + 1 == self.atlas.keys.len();
                let at = |lod: usize| if tube { (rg[0][0], rg[0][1]) } else { at(lod) };
                let (a, n) = at(lod);
                if k0.solid > 0.0 {
                    let two = !(tube || matches!(p.mat, 0 | 1 | 11 | 16 | 17));
                    if seen {
                        push(&mut l.solid[m][two as usize][(k0.solid < 0.999) as usize], p.sys, a, n);
                    }
                    if k0.solid > 0.5 {
                        // Only what stands between a light and the part of the body its map covers
                        let (a, n) = at(lod.max(1));
                        let d = at_c - self.lamp.0;
                        for (k, s) in l.shadow.iter_mut().enumerate().take(lights) {
                            let ray = f.ldir[k].truncate();
                            if (d - ray * d.dot(ray)).length() < self.lamp.1 * std::f32::consts::SQRT_2 + rad {
                                push(&mut s[m], p.sys, a, n);
                            }
                        }
                    }
                }
                if k0.ghost > 0.0 && seen {
                    push(&mut l.ghost[m], p.sys, a, n);
                }
                if tube && p.flow >= 0 && seen && k0.solid + k0.ghost > 0.0 {
                    push(&mut l.pulse[m], p.sys, a, n);
                }
            }
        }
        self.lists = l;
    }

    fn light_matrix(&self, l: Vec3, spin: f32, c: Vec3, r: f32, sc: Vec3, sr: f32) -> (Mat4, f32) {
        let (x, y) = l.any_orthonormal_pair();
        let q = Quat::from_axis_angle(l, spin);
        let (x, y) = (q * x, q * y);
        let d = sr + c.distance(sc);
        let row = |v: Vec3, k: f32, o: f32| Vec4::new(v.x * k, v.y * k, v.z * k, o - v.dot(c) * k);
        let m = Mat4::from_cols(row(x, 1.0 / r, 0.0), row(y, 1.0 / r, 0.0), row(l, -0.5 / d, 0.5), Vec4::W).transpose();
        (m, d * 2.0)
    }

    /// Advance and draw. Returns whether another frame is wanted.
    pub fn tick(&mut self, out: &wgpu::TextureView, now: f64) {
        let dt = if self.time == 0.0 { 0.016 } else { (now - self.time).clamp(0.0, 0.1) as f32 };
        self.time = now;
        let mut moved = std::mem::take(&mut self.dirty);
        moved |= self.cam.update(dt);
        self.live(dt);
        let mut eased = self.ease(dt);
        let calm = if self.rig.pose.iter().all(|v| v.abs() < 1.5) { 1.0 } else { 0.0 };
        if self.settled != calm {
            self.settled += (calm - self.settled) * (1.0 - (-dt * 9.0).exp());
            if (self.settled - calm).abs() < 0.02 {
                self.settled = calm;
            }
            eased = true;
        }
        if eased || std::mem::take(&mut self.parts_dirty) {
            self.write_parts();
            moved = true;
        }
        if std::mem::take(&mut self.pose_dirty) {
            self.rig.update();
            self.swell();
            self.write_parts();
            let mut j = vec![Vec4::ZERO; JOINTS * 4];
            let mut put = |i: usize, r: &rig::Rigid| {
                let d = r.dual();
                (j[i * 2], j[i * 2 + 1]) = (d[0], d[1]);
            };
            for i in 0..self.rig.names.len() {
                put(i, &self.rig.world[i]);
                put(JOINTS + i, &self.rig.world[self.rig.mirror[i]]);
            }
            let half = self.rig.tracks.len() / 2;
            let mut t = vec![Vec4::ZERO; 8 * 1024];
            for (k, r) in self.rig.placed.iter().enumerate() {
                let row = (if k < half { k } else { TRACKS + k - half }) * rig::STOPS * 2;
                for (i, r) in r.iter().enumerate() {
                    t[row + i * 2..row + i * 2 + 2].copy_from_slice(&r.dual());
                }
            }
            self.gpu.write_joints(&j, &t);
            moved = true;
        }
        for k in 0..2 {
            self.glow_now[k] += (self.glow[k] - self.glow_now[k]) * (1.0 - (-dt * 6.0).exp());
            if (self.glow_now[k] - self.glow[k]).abs() < 0.004 {
                self.glow_now[k] = self.glow[k];
            }
        }
        self.phase[1] = (self.phase[1] + dt * self.flow_speed) % 1000.0;
        self.drawn = self.phase;
        let pulse = self.glow_now[0] + self.glow_now[1] > 0.0;
        if moved {
            self.n = 0;
        } else {
            self.n += 1;
        }
        // A finished picture is shown again rather than skipped: a surface once taken must be filled
        let done = self.n > self.quality.samples;
        let sample = self.n > 0;
        let redraw = !done;
        let lights = if sample { self.quality.lights } else { 1 };
        let mut f = if redraw || self.last.is_none() { self.frame(sample) } else { self.last.unwrap() };
        if redraw {
            self.build_lists(&f, lights);
        }
        f.eye.w = self.time as f32;
        f.pulse = Vec4::new(self.phase[0], self.phase[1], self.glow_now[0], self.glow_now[1]);
        // Cross-fade from the moving image to the converged one
        let len = self.quality.samples as f32;
        let (a, b) = (10.0f32.min(len * 0.2), 46.0f32.min(len * 0.6));
        let t = if sample { ((self.n as f32 - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
        f.opt.w = t * t * (3.0 - 2.0 * t);
        self.gpu.render(out, &f, &self.lists, sample, redraw, lights, pulse);
        self.last = Some(f);
    }

    fn frame(&mut self, sample: bool) -> Frame {
        let axes = self.cam.axes();
        self.jitter = Vec2::ZERO;
        if sample {
            // R2 sequence with a slightly wide tent filter
            let i = self.n as f32;
            let tent = |x: f32| if x < 0.5 { (2.0 * x).sqrt() - 1.0 } else { 1.0 - (2.0 - 2.0 * x).sqrt() };
            self.jitter = Vec2::new(tent((0.5 + i * 0.754_877_7) % 1.0), tent((0.5 + i * 0.569_840_3) % 1.0)) * 0.75;
        }
        let (proj, k) = self.cam.proj(self.jitter);
        let view = self.cam.view();
        let (sc, sr) = self.bounds(true);
        let sr = sr * 1.02 + 0.004;
        // Shadow maps cover what the camera can see of the visible structures
        let reach = self.cam.now.span * (self.cam.size.max_element() / self.cam.size.min_element()).min(1.8) * 1.25;
        let (c, r) = if reach < sr { (self.cam.now.target, reach) } else { (sc, sr) };
        self.lamp = (c, r);
        let count = if sample { self.quality.lights } else { 0 };
        let mut lvp = [Mat4::IDENTITY; 4];
        let mut ldir = [Vec4::ZERO; 4];
        let mut lrad = [Vec4::ZERO; 4];
        if sample {
            for i in 0..count {
                let idx = (self.n - 1) * count as u32 + i as u32;
                let (l, w) = self.studio.sample(idx, axes);
                let (m, d) = self.light_matrix(l, idx as f32 * 2.399, c, r, sc, sr);
                lvp[i] = m;
                ldir[i] = l.extend(d);
                lrad[i] = (w / count as f32).extend(0.0);
            }
        } else {
            let l = self.studio.key(axes);
            let (m, d) = self.light_matrix(l, 0.0, c, r, sc, sr);
            lvp[0] = m;
            ldir[0] = l.extend(d);
        }
        let tile = self.gpu.shadow_size() as f32 / if count > 1 { 2.0 } else { 1.0 };
        let (bg0, bg1) = if self.light_theme { (Vec3::splat(1.6), Vec3::splat(1.6)) } else { (Vec3::splat(0.0125), Vec3::splat(0.0010)) };
        let (bg0, bg1) = self.backdrop.map_or((bg0, bg1), |b| (b[0], b[1]));
        Frame {
            vp: proj * view,
            view,
            lvp,
            ldir,
            lrad,
            sg: self.studio.uniforms(axes),
            eye: self.cam.eye().extend(0.0),
            proj: k,
            size: Vec4::new(self.cam.size.x, self.cam.size.y, 1.0 / self.cam.size.x, 1.0 / self.cam.size.y),
            lo: self.lo.extend(self.atlas.man.lines.tau_max),
            ext: self.ext.extend(self.settled),
            mode: Vec4::new(count as f32, if sample { self.n as f32 } else { 0.0 }, self.n as f32, 2.0 * r / tile),
            opt: Vec4::new(self.light_theme as u32 as f32, self.exposure, self.cam.metres_per_pixel(), 0.0),
            bg0: bg0.extend(self.jitter.x),
            bg1: bg1.extend(self.jitter.y),
            pulse: Vec4::ZERO,
            beat: self.vitals.beat_uniform(),
        }
    }

    /// Samples gathered since the image last changed
    pub fn samples(&self) -> u32 {
        self.n
    }
}
