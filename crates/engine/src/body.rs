//! What the interface asks of the engine: picking, measuring muscles, tracing signals, vital signs.
use crate::Engine;
use glam::{Vec2, Vec3};
use std::rc::Rc;

/// Flow groups of the lines that carry signals; the others carry blood or lymph
const NERVES: std::ops::Range<i32> = 5..7;

pub struct Hit {
    pub part: usize,
    pub at: Vec3,
    pub depth: f32,
}

/// So many triangles share a box
const RUN: usize = 24;

/// A part in the pose it is in, for finding what a ray meets
pub(crate) struct Cast {
    /// the pose it was worked out for
    when: u64,
    pos: Vec<Vec3>,
    tri: Vec<[u32; 3]>,
    /// around each run of triangles, and around all
    boxes: Vec<(Vec3, Vec3)>,
    whole: (Vec3, Vec3),
}

/// Where a ray enters a box and leaves it; `inv` is one over its direction
fn through(o: Vec3, inv: Vec3, (l, h): (Vec3, Vec3)) -> (f32, f32) {
    let (a, b) = ((l - o) * inv, (h - o) * inv);
    (a.min(b).max_element(), a.max(b).min_element())
}

/// Contracting shape of the heart over one beat, `t` in 0..1 from the start of the P wave. The
/// ventricles begin to squeeze at `a` and to relax at `r`.
fn atria(t: f32, a: f32) -> f32 {
    bump(t, 0.1 * a, 0.55 * a, 1.1 * a)
}
fn ventricles(t: f32, a: f32, r: f32) -> f32 {
    bump(t, a, a + 0.7 * (r - a), (r + 0.35 * (r - a)).min(1.0))
}
/// How far along a ray a triangle lies that it passes through
pub(crate) fn crossing(o: Vec3, d: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (b - a, c - a);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = o - a;
    let u = s.dot(h) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| e2.dot(q) / det)
}

fn bump(t: f32, a: f32, b: f32, c: f32) -> f32 {
    let s = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    s((t - a) / (b - a)) * (1.0 - s((t - b) / (c - b)))
}

#[derive(Default)]
pub struct Vitals {
    pub on: bool,
    pub bpm: f32,
    pub breaths: f32,
    pub beat: f32,
    pub breath: f32,
    /// share of the beat at which the ventricles start to squeeze, and to relax
    pub squeezes: [f32; 2],
    /// what the body shows at the moment
    shown: Option<[f32; 4]>,
    /// centre of the valves, long axis over its length, and how far each half has squeezed
    base: Vec3,
    axis: Vec3,
    squeeze: [f32; 2],
    heart: Vec<usize>,
    lung: Vec<usize>,
    breathe: Option<usize>,
}

impl Vitals {
    pub fn new(e: &Engine) -> Vitals {
        let find = |w: &[&str], sys: &str| {
            (0..e.atlas.man.count).filter(|&i| {
                let d = &e.atlas.man.parts[e.atlas.parts[i].src];
                d.s == sys && w.iter().any(|w| d.n.contains(w))
            }).collect::<Vec<_>>()
        };
        let mean = |v: &[usize]| v.iter().map(|&i| e.atlas.parts[i].centre).sum::<Vec3>() / v.len().max(1) as f32;
        let base = mean(&find(&["atrioventricular valve"], "heart"));
        // The apex lies at the far corner of the left ventricle: left, down and forward
        let apex = find(&["Left ventricle"], "heart").first().map_or(base - Vec3::Y * 0.08, |&i| e.atlas.parts[i].centre + e.atlas.parts[i].half * Vec3::new(0.85, -0.9, 0.55));
        let axis = (apex - base) / (apex - base).length_squared();
        let mut heart = find(&[""], "heart");
        for sys in ["artery", "vein"] {
            heart.extend(find(&["coronary", "interventricular", "Coronary", "Circumflex artery of heart", "cardiac vein", "Inferior vein of left ventricle"], sys));
        }
        Vitals {
            on: false,
            bpm: 62.0,
            breaths: 14.0,
            squeezes: [0.18, 0.51],
            heart,
            base,
            axis,
            lung: find(&["lobe of right lung", "lobe of left lung"], "organ"),
            breathe: e.rig.dof("breathe"),
            ..Default::default()
        }
    }
}

impl Vitals {
    /// Take the place of another heart and go on beating
    pub fn lie_like(&mut self, o: Vitals) {
        (self.base, self.axis) = (o.base, o.axis);
    }
    pub fn beat_uniform(&self) -> [glam::Vec4; 2] {
        [self.base.extend(self.squeeze[0]), self.axis.extend(self.squeeze[1])]
    }
    /// Everything that shapes heart and lungs; none while they rest
    fn state(&self) -> Option<[f32; 4]> {
        self.on.then_some([self.beat, self.breath, self.squeezes[0], self.squeezes[1]])
    }
    /// Whether the next frame would look different
    pub fn stirs(&self) -> bool {
        self.on && (self.bpm > 0.0 || self.breaths > 0.0) || self.state() != self.shown
    }
}

impl Engine {
    /// Move heart and lungs, if they are moving
    pub fn live(&mut self, dt: f32) {
        let mut v = std::mem::take(&mut self.vitals);
        if v.on {
            v.beat = (v.beat + dt * v.bpm / 60.0) % 1.0;
            v.breath = (v.breath + dt * v.breaths / 60.0) % 1.0;
        } else {
            v.beat = 0.0;
            v.breath = 0.0;
        }
        let now = v.state();
        if now != v.shown {
            v.shown = now;
            let [a, r] = v.squeezes;
            v.squeeze = if v.on { [ventricles(v.beat, a, r), atria(v.beat, a)] } else { [0.0; 2] };
            for &i in &v.heart {
                self.drive[i][2] = if v.on { -1.0 } else { 1.0 };
            }
            // Inhale a little faster than exhale
            let b = v.breath;
            let air = if b < 0.42 { 0.5 - 0.5 * (b / 0.42 * std::f32::consts::PI).cos() } else { 0.5 + 0.5 * ((b - 0.42) / 0.58 * std::f32::consts::PI).cos() };
            let air = if v.on { air } else { 0.0 };
            for &i in &v.lung {
                self.drive[i][2] = 1.0 + 0.035 * air;
            }
            if let Some(d) = v.breathe {
                self.set_dof(d, air * 0.8);
            }
            self.touch();
        }
        // One pulse leaves with every beat
        self.phase[0] = v.beat - v.squeezes[0];
        self.vitals = v;
    }

    /// Bring the skeleton up to date with the joint angles now rather than at the next frame.
    pub fn settle(&mut self) {
        self.rig.update();
    }

    /// Shift the body so the feet stay on the floor: 1 keeps the ankles where they stand, 2 the
    /// balls of the feet, 3 rests the lowest point of either foot on the ground.
    pub fn plant(&mut self, how: u32) {
        let Some(at) = ["pelvis.left", "pelvis.up", "pelvis.forward"].iter().map(|n| self.rig.dof(n)).collect::<Option<Vec<_>>>() else { return };
        if how == 0 {
            return;
        }
        let side = [self.rig.pose[at[0]], 0.0, 0.0];
        for (k, &i) in at.iter().enumerate() {
            self.set_dof(i, side[k]);
        }
        self.settle();
        let joint = |n: &str| self.rig.names.iter().position(|x| x == n);
        let mut gap = Vec3::ZERO;
        match how {
            1 | 2 => {
                let names = if how == 1 { ["talus.l", "talus.r"] } else { ["tp2.l", "tp2.r"] };
                for j in names.iter().filter_map(|n| joint(n)) {
                    gap += (self.rig.rest(j) - self.rig.pivot(j)) * 0.5;
                }
                gap.x = 0.0;
            }
            _ => {
                let mut low = f32::MAX;
                for (part, end, j) in [("Calcaneus", -0.8, "foot"), ("Distal phalanx of first finger of foot", 0.9, "td1"), ("Fifth metatarsal bone", 0.9, "foot"), ("First metatarsal bone", 0.9, "foot"), ("Distal phalanx of third finger of foot", 0.9, "td3")] {
                    let Some(i) = self.atlas.man.parts.iter().position(|p| p.n == part && p.s == "bone") else { continue };
                    let (c, h) = (self.atlas.parts[i].centre, self.atlas.parts[i].half);
                    let q = Vec3::new(c.x, c.y - h.y, c.z + h.z * end);
                    for (s, m) in [("l", 1.0), ("r", -1.0)] {
                        if let Some(j) = joint(&format!("{j}.{s}")) {
                            low = low.min(self.rig.world[j].apply(q * Vec3::new(m, 1.0, 1.0)).y - 0.001);
                        }
                    }
                }
                if low < f32::MAX {
                    gap.y = -low;
                }
            }
        }
        for (k, &i) in at.iter().enumerate() {
            self.set_dof(i, side[k] + gap[k]);
        }
        self.settle();
    }

    /// Where a joint is now
    pub fn joint_at(&self, name: &str) -> Option<Vec3> {
        self.rig.names.iter().position(|x| x == name).map(|j| self.rig.pivot(j))
    }

    /// Box around some parts in the present pose, along the axes of a view: right, up and depth,
    /// each as min then max.
    pub fn extent(&self, parts: &[usize], yaw: f32, pitch: f32) -> [f32; 6] {
        let (r, u, b) = crate::camera::Camera::axes_at(yaw, pitch);
        let mut e = [f32::MAX, f32::MIN, f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for &i in parts {
            let p = &self.atlas.parts[i];
            let mut add = |q: Vec3| {
                for (a, d) in [r, u, b].iter().enumerate() {
                    let x = q.dot(*d);
                    e[a * 2] = e[a * 2].min(x);
                    e[a * 2 + 1] = e[a * 2 + 1].max(x);
                }
            };
            let m = &self.mem[p.sys];
            if let (false, true, Some(rg)) = (self.rig.at_rest, m.loaded[0] && p.sys + 1 < self.atlas.keys.len(), p.ranges) {
                // Bent: ask the coarse surface itself
                let (a, n) = (rg[2][0] as usize, rg[2][1] as usize);
                for v in m.idx[0][a..a + n].iter().step_by((n / 300).max(1)) {
                    add(self.vertex(i, *v));
                }
                continue;
            }
            let (j, w) = &self.grip[i];
            for k in 0..8 {
                let s = Vec3::new(if k & 1 > 0 { 1.0 } else { -1.0 }, if k & 2 > 0 { 1.0 } else { -1.0 }, if k & 4 > 0 { 1.0 } else { -1.0 });
                add(self.rig.skin(p.centre + p.half * s, j, w));
            }
        }
        e
    }

    /// A corner of the surface kept in memory, as the atlas has it
    pub(crate) fn still(&self, part: usize, v: u32) -> Vec3 {
        let p = &self.atlas.parts[part];
        let q = &self.mem[p.sys].pos[v as usize];
        let x = self.lo + Vec3::new(q[0] as f32, q[1] as f32, q[2] as f32) / 65535.0 * self.ext;
        if p.src != part { x * Vec3::new(-1.0, 1.0, 1.0) } else { x }
    }

    /// The same in the current pose
    fn vertex(&self, part: usize, v: u32) -> Vec3 {
        let x = self.shaped(part, self.still(part, v));
        if self.rig.at_rest {
            return x;
        }
        let p = &self.atlas.parts[part];
        let flip = p.src != part;
        let k = &self.mem[p.sys].skin[v as usize];
        let j: [u8; 4] = std::array::from_fn(|c| if flip && k[c] < crate::rig::STOP { self.rig.mirror[k[c] as usize] as u8 } else { k[c] });
        self.rig.skin_part(part, x, &j, &std::array::from_fn(|c| k[4 + c] as f32 / 255.0))
    }

    /// Length of each measured muscle relative to rest, in the order of `muscles`.
    pub fn stretch(&self) -> Vec<f32> {
        self.muscles.iter().map(|m| self.belly(m.0) / m.1).collect()
    }

    /// Current length of a muscle's centreline in metres
    pub fn belly(&self, part: usize) -> f32 {
        let p = self.stations(part);
        p.windows(2).map(|w| w[0].distance(w[1])).sum()
    }

    /// Centreline of a muscle from origin to insertion in the current pose
    pub fn stations(&self, part: usize) -> Vec<Vec3> {
        let a = &self.atlas.parts[part];
        let flip = a.src != part;
        self.atlas.man.parts[a.src]
            .q
            .iter()
            .map(|s| {
                let p = self.shaped(part, Vec3::new(if flip { -s.0 } else { s.0 }, s.1, s.2));
                let j = if flip { s.3.map(|j| if j >= crate::rig::STOP { j } else { self.rig.mirror[j as usize] as u8 }) } else { s.3 };
                self.rig.skin_part(part, p, &j, &s.4)
            })
            .collect()
    }

    /// Belly swelling from shortening (constant volume) plus the firming of an active muscle.
    pub fn swell(&mut self) {
        let l = self.stretch();
        for (k, r) in l.iter().enumerate() {
            let i = self.muscles[k].0;
            let act = self.drive[i][0];
            let v = (1.0 / r.clamp(0.55, 1.6)).sqrt() - 1.0;
            // Half a thickness per side; twice the baked half-space scale
            self.drive[i][1] = (v * 0.5 + act * 0.045).clamp(-0.12, 0.22);
        }
    }

    pub fn pick(&self, x: f32, y: f32, tol: f32) -> Option<Hit> {
        let (o, d) = self.cam.ray(x, y);
        // What the ray may meet, nearest first
        let mut near: Vec<(f32, usize)> = vec![];
        for (i, p) in self.atlas.parts.iter().enumerate() {
            if p.ranges.is_none() || self.goal_look(i).solid < 0.5 || p.sys + 1 == self.atlas.keys.len() {
                continue;
            }
            let (c, r) = self.sphere(i);
            let (c, r) = (c - o, r * 1.02);
            let t = c.dot(d);
            let aside = (c - d * t).length_squared();
            if aside <= r * r && t + r >= 0.0 {
                near.push((t - (r * r - aside).sqrt(), i));
            }
        }
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<Hit> = None;
        for (front, i) in near {
            if best.as_ref().is_some_and(|b| b.depth < front) {
                break;
            }
            if let Some(m) = self.mesh(i)
                && let Some(t) = self.hit(&self.cast(i, m), o, d)
                && best.as_ref().is_none_or(|b| t < b.depth)
            {
                best = Some(Hit { part: i, at: o + d * t, depth: t });
            }
        }
        // Thin vessels and nerves get a finger-sized tolerance
        let limit = best.as_ref().map_or(f32::MAX, |b| b.depth + 0.004);
        let mut near = (tol, None);
        for l in &self.lines.lines {
            for id in [Some(l.part), self.atlas.parts[l.part].mirror].into_iter().flatten() {
                if self.goal_look(id).solid < 0.5 {
                    continue;
                }
                let (c, r) = self.sphere(id);
                let c = c - o;
                let t = c.dot(d);
                if (c - d * t).length() > r + 0.03 {
                    continue;
                }
                let at = |k: usize| self.node(k, id);
                let mut a = at(l.first);
                let mut sa = self.cam.project(a);
                for k in l.first + 1..l.first + l.len {
                    let b = at(k);
                    let sb = self.cam.project(b);
                    let (u, v) = (Vec2::new(sa.x, sa.y), Vec2::new(sb.x, sb.y));
                    let w = v - u;
                    let q = Vec2::new(x, y);
                    let s = ((q - u).dot(w) / w.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let z = sa.z + (sb.z - sa.z) * s;
                    let r = self.lines.nodes[k].r / self.cam.metres_per_pixel();
                    let e = ((u + w * s).distance(q) - r).max(0.0);
                    if e < near.0 && z < limit && z > 0.0 {
                        near = (e, Some(Hit { part: id, at: a.lerp(b, s), depth: z }));
                    }
                    (a, sa) = (b, sb);
                }
            }
        }
        near.1.or(best)
    }

    /// Centreline node of a part in the current pose
    fn node(&self, k: usize, part: usize) -> Vec3 {
        let n = &self.lines.nodes[k];
        if self.atlas.parts[part].src != part {
            self.rig.skin(self.threaded(part, n.p * Vec3::new(-1.0, 1.0, 1.0), n.skin), &n.j.map(|j| self.rig.mirror[j as usize] as u8), &n.w)
        } else {
            self.rig.skin(self.threaded(part, n.p, n.skin), &n.j, &n.w)
        }
    }

    /// The triangles of a part in the finest level that is kept here, and which level that is
    pub(crate) fn mesh(&self, i: usize) -> Option<(&[u32], usize)> {
        self.mesh_at(i, 1).or_else(|| self.mesh_at(i, 0))
    }

    fn mesh_at(&self, i: usize, level: usize) -> Option<(&[u32], usize)> {
        let p = &self.atlas.parts[i];
        let m = &self.mem[p.sys];
        // Vessels and nerves are lines: their walls are only made for the picture
        let r = p.ranges.filter(|_| m.loaded[level] && p.sys + 1 < self.atlas.keys.len())?[2 - level];
        Some((&m.idx[level][r[0] as usize..(r[0] + r[1]) as usize], level))
    }

    /// A part as it stands now. The pointer asks for the same few again and again, so they are kept until things move.
    fn cast(&self, i: usize, (idx, level): (&[u32], usize)) -> Rc<Cast> {
        if let Some(c) = self.casts.borrow().get(&(i, level)).filter(|c| c.when == self.rig.turn) {
            return c.clone();
        }
        let mut ids = idx.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let pos: Vec<Vec3> = ids.iter().map(|&v| self.vertex(i, v)).collect();
        let tri: Vec<[u32; 3]> = idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|v| ids.binary_search(&v).unwrap() as u32)).collect();
        let around = |r: &[[u32; 3]]| r.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(l, h), &v| (l.min(pos[v as usize]), h.max(pos[v as usize])));
        let (boxes, whole) = (tri.chunks(RUN).map(around).collect(), around(&tri));
        let c = Rc::new(Cast { when: self.rig.turn, pos, tri, boxes, whole });
        let mut all = self.casts.borrow_mut();
        if all.values().next().is_some_and(|c| c.when != self.rig.turn) {
            all.clear();
        }
        all.insert((i, level), c.clone());
        c
    }

    fn hit(&self, c: &Cast, o: Vec3, d: Vec3) -> Option<f32> {
        let inv = d.recip();
        let (into, out) = through(o, inv, c.whole);
        if into > out || out < 0.0 {
            return None;
        }
        let mut best = f32::MAX;
        for (around, run) in c.boxes.iter().zip(c.tri.chunks(RUN)) {
            let (into, out) = through(o, inv, *around);
            if into > out || out < 0.0 || into > best {
                continue;
            }
            for t in run {
                if let Some(x) = crossing(o, d, t.map(|v| c.pos[v as usize])).filter(|x| *x > 0.0) {
                    best = best.min(x);
                }
            }
        }
        (best < f32::MAX).then_some(best)
    }

    /// How much of some parts shows from each of several directions, in square metres: what turns that way and has
    /// nothing solid in front of it. And how much would show with nothing else there.
    pub fn shown(&self, parts: &[usize], ways: &[Vec3]) -> Vec<[f32; 2]> {
        const LOOKS: usize = 56;
        // Points spread evenly over the whole surface, with the way it faces there. A thin vessel or nerve faces
        // every way, and nothing of its own hides it.
        let (mut faces, mut all) = (vec![], 0.0);
        for &i in parts {
            for l in self.lines.lines.iter().filter(|l| l.part == self.atlas.parts[i].src) {
                for k in l.first + 1..l.first + l.len {
                    let (a, b) = (self.node(k - 1, i), self.node(k, i));
                    all += a.distance(b) * self.lines.nodes[k].r * 2.0;
                    faces.push((all, (a + b) * 0.5, Vec3::ZERO));
                }
            }
            let Some(m) = self.mesh(i) else { continue };
            let c = self.cast(i, m);
            let out = if self.atlas.parts[i].src == i { 1.0 } else { -1.0 };
            for t in &c.tri {
                let [a, b, c] = t.map(|v| c.pos[v as usize]);
                let n = (b - a).cross(c - a) * out;
                all += n.length() * 0.5;
                faces.push((all, (a + b + c) / 3.0, n.normalize_or_zero()));
            }
        }
        if faces.is_empty() {
            return vec![[0.0; 2]; ways.len()];
        }
        let share = all / LOOKS as f32;
        let looks: Vec<(Vec3, Vec3)> = (0..LOOKS).map(|k| &faces[faces.partition_point(|f| f.0 < (k as f32 + 0.5) * share).min(faces.len() - 1)]).map(|f| (f.1 + f.2 * 0.001, f.2)).collect();
        let (lo, hi) = looks.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), x| (l.min(x.0), h.max(x.0)));
        let (mid, wide) = ((lo + hi) * 0.5, lo.distance(hi) * 0.5);
        let solid = |i: &usize| {
            let p = &self.atlas.parts[*i];
            p.ranges.is_some() && p.sys + 1 != self.atlas.keys.len() && self.goal_look(*i).solid >= 0.5 && !parts.contains(i)
        };
        let solid: Vec<(usize, Vec3, f32)> = (0..self.atlas.parts.len()).filter(solid).map(|i| (i, self.sphere(i))).map(|(i, (c, r))| (i, c, r * 1.02)).collect();
        let meets = |o: Vec3, d: Vec3, c: Vec3, r: f32| {
            let t = (c - o).dot(d);
            t + r > 0.0 && (c - o - d * t).length_squared() < r * r
        };
        // Vessels thick enough to hide something: pieces of them, each with its two ends and how thick it is
        let mut pipes: Vec<(Vec3, Vec3, f32)> = vec![];
        for l in &self.lines.lines {
            for id in [Some(l.part), self.atlas.parts[l.part].mirror].into_iter().flatten() {
                if self.goal_look(id).solid < 0.5 || parts.contains(&id) {
                    continue;
                }
                let thick = |k: &usize| self.lines.nodes[*k].r > 0.0015;
                pipes.extend((l.first + 1..l.first + l.len).filter(thick).map(|k| (self.node(k - 1, id), self.node(k, id), self.lines.nodes[k].r)));
            }
        }
        ways.iter()
            .map(|&d| {
                let pipes: Vec<_> = pipes.iter().filter(|(a, b, r)| meets(mid - d * wide, d, (*a + *b) * 0.5, a.distance(*b) * 0.5 + r + wide)).collect();
                // Seen along the way, a piece is a line on a plane, and the point one spot there
                let piped = |p: Vec3| {
                    pipes.iter().any(|(a, b, r)| {
                        let (u, v) = (*a - p, *b - *a);
                        let (fu, fv) = (u - d * u.dot(d), v - d * v.dot(d));
                        let s = (-fu.dot(fv) / fv.length_squared().max(1e-12)).clamp(0.0, 1.0);
                        (u + v * s).dot(d) > *r && (fu + fv * s).length_squared() < r * r
                    })
                };
                let near: Vec<_> = solid.iter().filter(|x| meets(mid - d * wide, d, x.1, x.2 + wide)).collect();
                // The simplest shape will do for what stands in the way
                let hides = |k: usize, p: Vec3| meets(p, d, near[k].1, near[k].2) && self.mesh_at(near[k].0, 0).is_some_and(|m| self.hit(&self.cast(near[k].0, m), p, d).is_some());
                // What hid the last point is likely to hide the next one
                let mut last = 0;
                let mut open = |p: Vec3| {
                    let k = (0..near.len()).map(|k| (k + last) % near.len()).find(|&k| hides(k, p));
                    last = k.unwrap_or(last);
                    k.is_none() && !piped(p)
                };
                let mut out = [0.0; 2];
                for (p, n) in &looks {
                    let turned = if *n == Vec3::ZERO { 1.0 } else { n.dot(d) };
                    if turned > 0.0 {
                        out[1] += turned * share;
                        if open(*p) {
                            out[0] += turned * share;
                        }
                    }
                }
                out
            })
            .collect()
    }

    /// Spinal roots in order from C2, as (line, node at the cord, node at the foramen)
    fn roots(&self) -> Vec<(usize, usize, usize)> {
        let named = |n: &str| self.atlas.man.parts.iter().position(|p| p.n == n);
        let mut out = vec![];
        for name in ["Anterior root of spinal nerve", "Cauda equina"] {
            let Some(p) = named(name) else { continue };
            let mut v: Vec<(usize, usize, usize)> = self.lines.lines.iter().enumerate().filter(|(_, l)| l.part == p).map(|(i, l)| {
                let (a, b) = (l.first, l.first + l.len - 1);
                if self.lines.nodes[a].p.x.abs() < self.lines.nodes[b].p.x.abs() { (i, a, b) } else { (i, b, a) }
            }).filter(|r| self.lines.nodes[r.1].p.x.abs() < 0.004 && self.lines.nodes[r.2].p.x > 0.008).collect();
            v.sort_by(|a, b| self.lines.nodes[b.2].p.y.total_cmp(&self.lines.nodes[a.2].p.y));
            out.extend(v);
        }
        out
    }

    /// Light one route from the motor cortex to `muscle`.
    ///
    /// `nerves` are the parts the route may use; the first `last` of them may give off the final
    /// branch, and 0 means the first nerve itself ends in the muscle. With none, the branch leaves
    /// the spinal root. `segments` counts cord segments from C1 = 0; empty for cranial nerves.
    /// `tract` is the place on the motor map: 0 leg, 1 arm, 2 face. Returns x, y, z, distance and
    /// part per point.
    pub fn signal(&mut self, nerves: &[usize], last: usize, segments: &[usize], muscle: usize, tract: usize) -> Vec<[f32; 5]> {
        let man = &self.atlas.man.parts;
        let flip = self.atlas.parts[muscle].src != muscle;
        let src = self.atlas.parts[muscle].src;
        let nodes = &self.lines.nodes;
        let own: Vec<usize> = nerves.iter().map(|&n| self.atlas.parts[n].src).collect();
        let roots = self.roots();
        let cauda = man.iter().position(|p| p.n == "Cauda equina").and_then(|c| self.lines.lines.iter().position(|l| l.part == c && nodes[l.first].p.distance(nodes[l.first + l.len - 1].p) > 0.15));
        let segs: Vec<_> = segments.iter().filter_map(|&s| roots.get(s.max(1) - 1).copied()).collect();
        // Lines on offer: named nerves, the roots of these segments, and the long strand below the cord
        let mut use_: Vec<usize> = (0..self.lines.lines.len()).filter(|&i| own.contains(&self.lines.lines[i].part)).collect();
        // Muscles beside the spine have no nerve modelled: their branch leaves the root itself
        let direct = own.is_empty();
        let mine = |k: usize, l: &crate::tubes::Line| k >= l.first && k < l.first + l.len;
        use_.extend(segs.iter().map(|r| r.0));
        let low = segments.iter().any(|&s| s >= 22);
        let axis = if low { cauda } else { None };
        use_.extend(axis);
        if use_.is_empty() {
            return vec![];
        }
        let mut base = vec![0];
        for &l in &use_ {
            base.push(base.last().unwrap() + self.lines.lines[l].len);
        }
        let n = *base.last().unwrap();
        let mut node = vec![0; n];
        let mut adj: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
        for (k, &l) in use_.iter().enumerate() {
            let l = &self.lines.lines[l];
            for i in 0..l.len {
                node[base[k] + i] = l.first + i;
                if i > 0 {
                    let d = nodes[l.first + i].p.distance(nodes[l.first + i - 1].p);
                    adj[base[k] + i].push((base[k] + i - 1, d));
                    adj[base[k] + i - 1].push((base[k] + i, d));
                }
            }
        }
        for k in 0..use_.len() {
            for e in [base[k], base[k + 1] - 1] {
                let p = nodes[node[e]].p;
                for m in (0..use_.len()).filter(|&m| m != k) {
                    let (is, to) = (Some(use_[k]) == axis, Some(use_[m]) == axis);
                    if is || to && !segs.iter().any(|r| r.0 == use_[k]) {
                        continue;
                    }
                    let (mut d, mut at) = (f32::MAX, 0);
                    for i in base[m]..base[m + 1] {
                        let x = nodes[node[i]].p.distance(p);
                        if x < d {
                            (d, at) = (x, i);
                        }
                    }
                    if d < 0.075 {
                        adj[e].push((at, d * 3.0 + 0.001));
                        adj[at].push((e, d * 3.0 + 0.001));
                    }
                }
            }
        }
        let lines = &self.lines.lines;
        let strand = man.iter().position(|p| p.n == "Corticospinal tract").and_then(|t| lines.iter().filter(|l| l.part == t).nth(tract));
        let cord_end = strand.map_or(1.06, |l| nodes[l.first + l.len - 1].p.y);
        let mut dist = vec![f32::MAX; n];
        let mut from = vec![usize::MAX; n];
        let mut heap = std::collections::BinaryHeap::new();
        let mut start = |i: usize, d: f32, dist: &mut Vec<f32>| {
            dist[i] = d;
            heap.push((std::cmp::Reverse((d * 1e6) as u64), i));
        };
        if segs.is_empty() {
            // Cranial nerves leave the brainstem: the end nearest its midline
            let stem = man.iter().find(|p| p.n == "Pyramid of medulla oblongata").map_or(Vec3::new(0.0, 1.57, 0.0), |p| Vec3::new(0.004, p.c[1], p.c[2]));
            let i = (0..n).min_by(|&a, &b| nodes[node[a]].p.distance(stem).total_cmp(&nodes[node[b]].p.distance(stem))).unwrap();
            start(i, 0.0, &mut dist);
        } else if let Some(a) = axis {
            let k = use_.iter().position(|&x| x == a).unwrap();
            let i = (base[k]..base[k + 1]).min_by(|&a, &b| (nodes[node[a]].p.y - cord_end - 0.03).abs().total_cmp(&(nodes[node[b]].p.y - cord_end - 0.03).abs())).unwrap();
            start(i, 0.0, &mut dist);
        }
        for r in segs.iter().filter(|r| Some(r.0) != axis && !roots[21.min(roots.len())..].iter().any(|x| x.0 == r.0)) {
            let i = (0..n).find(|&i| node[i] == r.1).unwrap();
            start(i, 0.0, &mut dist);
        }
        while let Some((std::cmp::Reverse(d), i)) = heap.pop() {
            if d as f32 / 1e6 > dist[i] + 1e-5 {
                continue;
            }
            for &(j, w) in &adj[i] {
                if dist[i] + w < dist[j] {
                    dist[j] = dist[i] + w;
                    from[j] = i;
                    heap.push((std::cmp::Reverse((dist[j] * 1e6) as u64), j));
                }
            }
        }
        // Places to enter the muscle: evenly along its flesh, each with its nearest station
        let q = &man[src].q;
        let belly = flesh(q, man[src].qg);
        let belly = if belly.is_empty() { vec![(self.atlas.parts[src].centre, 0)] } else { belly };
        let give: Vec<usize> = own[..last.clamp(1, own.len().max(1)).min(own.len())].to_vec();
        let may_give = |k: usize| if direct { segs.iter().any(|r| mine(k, &lines[r.0])) } else { lines.iter().any(|l| give.contains(&l.part) && mine(k, l)) };
        let mut best = (f32::MAX, 0, 0);
        if last == 0 && !direct {
            // This nerve already ends inside its muscle
            for i in (0..n).filter(|&i| dist[i] < f32::MAX && lines.iter().any(|l| l.part == own[0] && node[i] >= l.first && node[i] < l.first + l.len)) {
                if -dist[i] < best.0 {
                    best = (-dist[i], i, 0);
                }
            }
        }
        for i in 0..if last == 0 { 0 } else { n } {
            if dist[i] == f32::MAX || !may_give(node[i]) {
                continue;
            }
            // Nerves enter where they first meet the muscle, as a rule above the middle of its flesh
            for (b, (p, _)) in belly.iter().enumerate() {
                let off = b as f32 / (belly.len().max(2) - 1) as f32 - 0.36;
                let c = p.distance(nodes[node[i]].p) + 0.24 * off * off + 0.12 * dist[i];
                if c < best.0 {
                    best = (c, i, b);
                }
            }
        }
        if best.0 == f32::MAX {
            return vec![];
        }
        // The branch parts from the nerve a little before that and runs beside it for a while
        if last > 0 {
            let (p, own_line) = (belly[best.2].0, |k: usize| lines.iter().position(|l| mine(k, l)));
            let (here, mut left) = (own_line(node[best.1]), nodes[node[best.1]].p.distance(p).min(0.03));
            while let Some(&k) = from.get(best.1).filter(|&&k| k != usize::MAX && own_line(node[k]) == here) {
                left -= nodes[node[k]].p.distance(nodes[node[best.1]].p);
                if left < 0.0 {
                    break;
                }
                best.1 = k;
            }
        }
        let mut path = vec![];
        let mut i = best.1;
        while i != usize::MAX {
            path.push(node[i]);
            i = from[i];
        }
        // Inside the cord and brain the signal follows the corticospinal tract
        let root = nodes[*path.last().unwrap()].p;
        if let Some(l) = strand {
            let mut at = (f32::MAX, l.first);
            for k in l.first..l.first + l.len {
                let p = nodes[k].p;
                let d = (p.y - (root.y + 0.010)).abs() + if p.x < 0.0 && !segs.is_empty() { 0.05 } else { 0.0 };
                if d < at.0 {
                    at = (d, k);
                }
            }
            // each strand is stored from the cortex down
            path.extend((l.first..=at.1).rev());
        }
        path.reverse();
        // The last branch, leaving along the nerve and entering the belly
        let twig = man.iter().position(|p| p.n == "Motor branch").and_then(|t| lines.iter().find(|l| l.part == t)).map(|l| (l.part, l.first, l.len));
        if let Some((part, first, len)) = twig.filter(|_| last > 0) {
            let g = nodes[*path.last().unwrap()];
            let before = path.iter().rev().map(|&k| nodes[k].p).find(|p| p.distance(g.p) > 0.004).unwrap_or(g.p);
            let (a, e) = (g.p, belly[best.2].0);
            let d = a.distance(e);
            let along = (a - before).normalize_or_zero();
            let (b, c) = (a + along * d * 0.35, e.lerp(a, 0.3));
            let w = q.get(belly[best.2].1).filter(|s| s.3.iter().zip(&s.4).all(|(j, w)| *j != 255 || *w == 0.0)).map(|s| (s.3, s.4));
            let (mut lo, mut hi) = (a, a);
            for k in 0..len {
                let t = k as f32 / (len - 1) as f32;
                let u = 1.0 - t;
                let p = a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + e * t * t * t;
                let (j, wt) = match w { Some((j, w)) if t > 0.5 => (j, w), _ => (g.j, g.w) };
                let r = g.r.clamp(0.0004, 0.0008) * (1.0 - 0.4 * t);
                self.lines.nodes[first + k] = crate::tubes::Node { p, r, j, w: wt, tau: 0.0, skin: g.skin * u, up: if k == 0 { *path.last().unwrap() } else { first + k - 1 } };
                (lo, hi) = (lo.min(p), hi.max(p));
            }
            path.extend(first..first + len);
            let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5 + 0.002);
            for (id, m) in [(Some(part), 1.0), (self.atlas.parts[part].mirror, -1.0)] {
                if let Some(id) = id {
                    let at = self.shaped(id, c * Vec3::new(m, 1.0, 1.0));
                    let p = &mut self.atlas.parts[id];
                    (p.centre, p.half, p.radius) = (at, h, h.length());
                    if let Some(b) = self.boxes.get_mut(id) {
                        *b = [(at, h); 2];
                    }
                }
            }
        }
        let mut live = vec![0.0f32; self.lines.nodes.len()];
        let mut out: Vec<[f32; 5]> = vec![];
        self.lit = vec![0.0; self.atlas.parts.len()];
        let mut s = 0.0;
        for (i, &k) in path.iter().enumerate() {
            live[k] = 1.0;
            let l = self.lines.lines.iter().find(|l| k >= l.first && k < l.first + l.len).unwrap();
            let id = if flip { self.atlas.parts[l.part].mirror.unwrap_or(l.part) } else { l.part };
            let p = self.node(k, id);
            if i > 0 {
                s += p.distance(Vec3::new(out[i - 1][0], out[i - 1][1], out[i - 1][2]));
            }
            self.lit[id] = 1.0;
            out.push([p.x, p.y, p.z, s, id as f32]);
        }
        // Points on the route carry the running distance so one pulse crosses from line to line
        let mut tau: Vec<f32> = self.lines.nodes.iter().map(|n| n.tau).collect();
        for (i, &k) in path.iter().enumerate() {
            tau[k] = out[i][3];
        }
        if last == 0 && !direct {
            // every branch of it carries the signal
            let lead = out.last().unwrap()[3] - dist[best.1];
            for i in (0..n).filter(|&i| dist[i] < f32::MAX) {
                if self.lines.lines.iter().any(|l| l.part == own[0] && node[i] >= l.first && node[i] < l.first + l.len) {
                    live[node[i]] = 1.0;
                    tau[node[i]] = lead + dist[i];
                }
            }
        }
        self.write_live(&|k| live[k], &|k| tau[k], true);
        self.touch();
        out
    }

    /// Let the pulse run in full only through these vessels; elsewhere it fades to `rest`.
    /// With none named, every vessel is alike.
    pub fn follow(&mut self, parts: &[usize], rest: f32) {
        for i in 0..self.lit.len() {
            let flow = self.atlas.parts[i].flow;
            if flow >= 0 && !NERVES.contains(&flow) {
                self.lit[i] = if parts.is_empty() || parts.contains(&i) { 1.0 } else { rest };
            }
        }
        self.parts_dirty = true;
    }

    /// Light every nerve again.
    pub fn signal_all(&mut self) {
        self.lit = vec![1.0; self.atlas.parts.len()];
        let tau: Vec<f32> = self.lines.nodes.iter().map(|n| n.tau).collect();
        self.write_live(&|_| 1.0, &|k| tau[k], false);
        self.touch();
    }

    /// Redraw the nerves with what they carry. Vessels stay whatever the nerves do.
    fn write_live(&mut self, live: &dyn Fn(usize) -> f32, tau: &dyn Fn(usize) -> f32, route: bool) {
        while self.weave(usize::MAX) {}
        let lines = &self.lines.lines;
        let nerve = |i: usize| i < lines.len() && NERVES.contains(&self.atlas.parts[lines[i].part].flow);
        let mut i = 0;
        while i < lines.len() {
            let from = i;
            while nerve(i) {
                i += 1;
            }
            if i > from {
                self.write_walls(from..i, live, tau, route, false);
            }
            i += 1;
        }
    }

    /// Parts the route runs through, for the interface to reveal
    pub fn lit_parts(&self) -> Vec<u32> {
        self.lit.iter().enumerate().filter(|(_, v)| **v > 0.0).map(|(i, _)| i as u32).collect()
    }
}

/// Evenly spaced places along the fleshy stretch of a muscle, with the nearest station of each
fn flesh(q: &[crate::atlas::Station], range: Option<[f32; 2]>) -> Vec<(Vec3, usize)> {
    if q.len() < 2 {
        return vec![];
    }
    let [from, to] = range.unwrap_or([0.0, q.len() as f32 - 1.0]);
    let at = |x: f32| {
        let k = (x.max(0.0) as usize).min(q.len() - 2);
        let p = |k: usize| Vec3::new(q[k].0, q[k].1, q[k].2);
        p(k).lerp(p(k + 1), x - k as f32)
    };
    // Stations crowd together where the muscle is thin, so measure along it
    const N: usize = 64;
    let fine: Vec<f32> = (0..=N).map(|k| from + (to - from) * k as f32 / N as f32).collect();
    let mut way = vec![0.0f32];
    for w in fine.windows(2) {
        way.push(way.last().unwrap() + at(w[0]).distance(at(w[1])));
    }
    (0..=16)
        .map(|k| {
            let d = way[N] * k as f32 / 16.0;
            let i = way.partition_point(|x| *x < d).min(N);
            (at(fine[i]), (fine[i].round() as usize).min(q.len() - 1))
        })
        .collect()
}
