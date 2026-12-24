//! What the interface asks of the engine: picking, measuring muscles, tracing signals, vital signs.
use crate::Engine;
use glam::{Vec2, Vec3};

pub struct Hit {
    pub part: usize,
    pub at: Vec3,
    pub depth: f32,
}

/// Contracting shape of the heart over one beat, `t` in 0..1 from the start of the P wave
fn atria(t: f32) -> f32 {
    bump(t, 0.02, 0.10, 0.20)
}
fn ventricles(t: f32) -> f32 {
    bump(t, 0.20, 0.42, 0.62)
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
    ventricle: Vec<usize>,
    atrium: Vec<usize>,
    lung: Vec<usize>,
    breathe: Option<usize>,
}

impl Vitals {
    pub fn new(e: &Engine) -> Vitals {
        let find = |w: &[&str], sys: &str| {
            (0..e.atlas.parts.len()).filter(|&i| {
                let d = &e.atlas.man.parts[e.atlas.parts[i].src];
                d.s == sys && w.iter().any(|w| d.n.contains(w))
            }).collect::<Vec<_>>()
        };
        Vitals {
            on: false,
            bpm: 62.0,
            breaths: 14.0,
            ventricle: find(&["entricle"], "heart"),
            atrium: find(&["atrium"], "heart"),
            lung: find(&["lobe of right lung", "lobe of left lung"], "organ"),
            breathe: e.rig.dof("breathe"),
            ..Default::default()
        }
    }
}

impl Engine {
    /// Move heart and lungs. Returns true while they are moving.
    pub fn live(&mut self, dt: f32) -> bool {
        let mut v = std::mem::take(&mut self.vitals);
        let was = v.on || v.beat != 0.0 || v.breath != 0.0;
        if v.on {
            v.beat = (v.beat + dt * v.bpm / 60.0) % 1.0;
            v.breath = (v.breath + dt * v.breaths / 60.0) % 1.0;
        } else {
            v.beat = 0.0;
            v.breath = 0.0;
        }
        if was {
            let centre = self.heart_centre;
            for (list, f, k) in [(&v.ventricle, ventricles(v.beat), 0.13), (&v.atrium, atria(v.beat), 0.10)] {
                for &i in list {
                    self.drive[i][2] = 1.0 - k * f;
                    self.pivot[i] = centre;
                }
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
        self.vitals = v;
        was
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
                let p = Vec3::new(if flip { -s.0 } else { s.0 }, s.1, s.2);
                let j = if flip { s.3.map(|j| if j == 255 { 255 } else { self.rig.mirror[j as usize] as u8 }) } else { s.3 };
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
        let mut best: Option<Hit> = None;
        let grow = if self.rig.at_rest { 1.02 } else { 1.3 };
        for (i, p) in self.atlas.parts.iter().enumerate() {
            if p.ranges.is_none() || self.goal_look(i).solid < 0.5 || p.sys + 1 == self.atlas.keys.len() {
                continue;
            }
            let c = self.centre(i) - o;
            let t = c.dot(d);
            if (c - d * t).length() > p.radius * grow || t + p.radius < 0.0 {
                continue;
            }
            if best.as_ref().is_some_and(|b| b.depth < t - p.radius * grow) {
                continue;
            }
            if let Some(t) = self.hit_mesh(i, o, d) {
                if best.as_ref().is_none_or(|b| t < b.depth) {
                    best = Some(Hit { part: i, at: o + d * t, depth: t });
                }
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
                let c = self.centre(id) - o;
                let t = c.dot(d);
                if (c - d * t).length() > self.atlas.parts[id].radius * grow + 0.03 {
                    continue;
                }
                let at = |k: usize| self.node(k, id != l.part);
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

    /// Centreline node in the current pose
    fn node(&self, k: usize, flip: bool) -> Vec3 {
        let n = &self.lines.nodes[k];
        if flip {
            self.rig.skin(n.p * Vec3::new(-1.0, 1.0, 1.0), &n.j.map(|j| self.rig.mirror[j as usize] as u8), &n.w)
        } else {
            self.rig.skin(n.p, &n.j, &n.w)
        }
    }

    fn hit_mesh(&self, i: usize, o: Vec3, d: Vec3) -> Option<f32> {
        let p = &self.atlas.parts[i];
        let m = &self.mem[p.sys];
        let lv = if m.loaded[1] { 1 } else if m.loaded[0] { 0 } else { return None };
        let r = p.ranges?[2 - lv];
        let flip = p.src != i;
        let at = |v: u32| {
            let q = &m.pos[v as usize];
            let mut x = self.lo + Vec3::new(q[0] as f32, q[1] as f32, q[2] as f32) / 65535.0 * self.ext;
            if flip {
                x.x = -x.x;
            }
            if self.rig.at_rest {
                return x;
            }
            let k = &m.skin[v as usize];
            let j: [u8; 4] = std::array::from_fn(|c| if flip && k[c] != 255 { self.rig.mirror[k[c] as usize] as u8 } else { k[c] });
            self.rig.skin_part(i, x, &j, &std::array::from_fn(|c| k[4 + c] as f32 / 255.0))
        };
        let mut best = f32::MAX;
        for t in m.idx[lv][r[0] as usize..(r[0] + r[1]) as usize].chunks_exact(3) {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            let (e1, e2) = (b - a, c - a);
            let h = d.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-14 {
                continue;
            }
            let s = o - a;
            let u = s.dot(h) / det;
            let q = s.cross(e1);
            let v = d.dot(q) / det;
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = e2.dot(q) / det;
            if t > 0.0 && t < best {
                best = t;
            }
        }
        (best < f32::MAX).then_some(best)
    }

    /// Light one route from the motor cortex through `nerves` to `muscle`. Returns the route from
    /// brain to muscle as world points with the distance travelled, or nothing if no nerve reaches it.
    pub fn signal(&mut self, nerves: &[usize], muscle: usize, start: usize) -> Vec<[f32; 4]> {
        let flip = self.atlas.parts[muscle].src != muscle;
        let src = self.atlas.parts[muscle].src;
        let belly: Vec<Vec3> = self.atlas.man.parts[src].q.iter().map(|s| Vec3::new(s.0, s.1, s.2)).collect();
        let belly = if belly.is_empty() { vec![self.atlas.parts[src].centre] } else { belly };
        let own: Vec<usize> = nerves.iter().map(|&n| self.atlas.parts[n].src).collect();
        let mut best = (f32::MAX, usize::MAX);
        for l in self.lines.lines.iter().filter(|l| own.contains(&l.part)) {
            for k in l.first..l.first + l.len {
                let n = &self.lines.nodes[k];
                // Prefer the middle of the belly, where motor points lie
                let d = belly.iter().enumerate().map(|(i, b)| b.distance(n.p) + 0.02 * (i as f32 / (belly.len().max(2) - 1) as f32 - 0.4).abs()).fold(f32::MAX, f32::min);
                if d < best.0 {
                    best = (d, k);
                }
            }
        }
        if best.1 == usize::MAX {
            return vec![];
        }
        let mut path = vec![];
        let mut k = best.1;
        while k != usize::MAX && path.len() < 4000 {
            path.push(k);
            k = self.lines.nodes[k].up;
        }
        let root = self.lines.nodes[*path.last().unwrap()].p;
        // Inside the cord and brain the signal follows the corticospinal tract
        let tract = self.atlas.man.parts.iter().position(|p| p.n == "Corticospinal tract");
        if let Some(l) = tract.and_then(|t| self.lines.lines.iter().filter(|l| l.part == t).nth(start)) {
            let mut at = (f32::MAX, l.first);
            for k in l.first..l.first + l.len {
                let d = (self.lines.nodes[k].p.y - (root.y + 0.012)).abs() + if self.lines.nodes[k].p.x < 0.0 { 0.05 } else { 0.0 };
                if d < at.0 {
                    at = (d, k);
                }
            }
            let mut k = at.1;
            while k != usize::MAX && path.len() < 6000 {
                path.push(k);
                k = self.lines.nodes[k].up;
            }
        }
        path.reverse();
        let mut live = vec![0.0f32; self.lines.nodes.len()];
        let mut out: Vec<[f32; 4]> = vec![];
        let mut s = 0.0;
        for (i, &k) in path.iter().enumerate() {
            live[k] = 1.0;
            let p = self.node(k, flip);
            if i > 0 {
                s += p.distance(Vec3::new(out[i - 1][0], out[i - 1][1], out[i - 1][2]));
            }
            out.push([p.x, p.y, p.z, s]);
        }
        // Points on the route carry the running distance so one pulse crosses from line to line
        let mut tau: Vec<f32> = self.lines.nodes.iter().map(|n| n.tau).collect();
        for (i, &k) in path.iter().enumerate() {
            tau[k] = out[i][3];
        }
        self.lit = vec![0.0; self.atlas.parts.len()];
        for &k in &path {
            let l = self.lines.lines.iter().find(|l| k >= l.first && k < l.first + l.len).unwrap();
            let id = if flip { self.atlas.parts[l.part].mirror.unwrap_or(l.part) } else { l.part };
            self.lit[id] = 1.0;
        }
        self.write_live(&|k| live[k], &|k| tau[k]);
        self.touch();
        out
    }

    /// Light every nerve again.
    pub fn signal_all(&mut self) {
        self.lit = vec![1.0; self.atlas.parts.len()];
        let tau: Vec<f32> = self.lines.nodes.iter().map(|n| n.tau).collect();
        self.write_live(&|_| 1.0, &|k| tau[k]);
        self.touch();
    }

    fn write_live(&self, live: &dyn Fn(usize) -> f32, tau: &dyn Fn(usize) -> f32) {
        if self.lines.nodes.is_empty() {
            return;
        }
        let m = self.lines.mesh(self.lo, self.ext, self.atlas.man.lines.tau_max, live, tau);
        let s = self.atlas.keys.len() - 1;
        self.gpu.write_vertices(s, 0, [&[], &[], bytemuck::cast_slice(&m.c), bytemuck::cast_slice(&m.d)]);
    }

    /// Parts the route runs through, for the interface to reveal
    pub fn lit_parts(&self) -> Vec<u32> {
        self.lit.iter().enumerate().filter(|(_, v)| **v > 0.0).map(|(i, _)| i as u32).collect()
    }
}
