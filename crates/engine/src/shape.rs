//! The second body. Every place in the man's body has one in the woman's: two smooth fields say how far away
//! it is, one for all that lies inside and one for the skin. The atlas stores what both have as it is in him,
//! and what only she has as it is in her. The vertex shader does the same sums.
use crate::{Engine, atlas::{Atlas, ShapeDesc}, body::Vitals, grid, rig::Rig};
use glam::{Vec3, Vec4};

/// Seconds in which one body turns into the other
const TURN: f32 = 1.3;

pub struct Shape {
    n: [usize; 3],
    lo: Vec3,
    /// cells per metre
    per: Vec3,
    step: f32,
    /// an even stretch along the axes, inside and for the skin: per metre, and the start
    even: [[Vec3; 2]; 2],
    /// what is left, in whole steps
    d: [Vec<[i16; 3]>; 2],
}

impl Shape {
    pub fn new(desc: &ShapeDesc, bytes: &[u8]) -> Shape {
        let n = desc.n;
        let all = n[0] * n[1] * n[2];
        let (low, high) = bytes.split_at(all * 6);
        let mut at = 0;
        let mut d = [0, 1].map(|_| vec![[0i16; 3]; all]);
        let mut v = vec![0; all];
        for f in &mut d {
            for k in 0..3 {
                grid::walk(n, &mut v, |_, guess| {
                    let u = low[at] as i32 | (high[at] as i32) << 8;
                    at += 1;
                    guess + (u >> 1 ^ -(u & 1))
                });
                f.iter_mut().zip(&v).for_each(|(f, v)| f[k] = *v as i16);
            }
        }
        let (lo, hi) = (Vec3::from(desc.lo), Vec3::from(desc.hi));
        let cells = Vec3::from(n.map(|n| n as f32 - 1.0));
        let even = desc.even.map(|e| [0, 1].map(|k| Vec3::new(e[0][k], e[1][k], e[2][k])));
        Shape { n, lo, per: cells / (hi - lo), step: desc.step, even, d }
    }

    /// How far a place of the man's body is from where it lies in the woman's
    pub fn shift(&self, p: Vec3, skin: bool) -> Vec3 {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let g = ((q - self.lo) * self.per).clamp(Vec3::ZERO, Vec3::from(self.n.map(|n| n as f32 - 1.0)) - 1e-3);
        let (i, f) = (g.floor(), g.fract());
        let first = (i.x as usize * self.n[1] + i.y as usize) * self.n[2] + i.z as usize;
        let d = &self.d[skin as usize];
        let at = |k: usize| Vec3::from(d[first + (k >> 2) * self.n[1] * self.n[2] + (k >> 1 & 1) * self.n[2] + (k & 1)].map(|x| x as f32));
        let along = |k: usize| at(k).lerp(at(k + 1), f.z);
        let left = along(0).lerp(along(2), f.y).lerp(along(4).lerp(along(6), f.y), f.x);
        let [per, from] = self.even[skin as usize];
        let s = left * self.step + q * per + from;
        if p.x < 0.0 { Vec3::new(-s.x, s.y, s.z) } else { s }
    }

    /// Both fields for the graphics chip, side by side along the last axis: size, and four half floats a place
    pub fn texels(&self) -> ([u32; 3], Vec<[u16; 4]>) {
        let half = |x: i16| half(x as f32 * self.step);
        let v = self.d.iter().flatten().map(|d| [half(d[0]), half(d[1]), half(d[2]), 0]).collect();
        ([self.n[2] as u32, self.n[1] as u32, self.n[0] as u32 * 2], v)
    }

    /// What the shader needs besides, with how far the change has come
    pub fn uniforms(&self, share: f32) -> [Vec4; 6] {
        let ([a, b], [c, d]) = (self.even[0], self.even[1]);
        [self.lo.extend(share), self.per.extend(0.0), a.extend(0.0), b.extend(0.0), c.extend(0.0), d.extend(0.0)]
    }
}

fn eased(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// Sixteen bits are enough for a few centimetres
fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 0xff) as i32 - 112;
    if e <= 0 {
        // too small for the usual form
        return sign | (x.abs() * 16_777_216.0).round() as u16;
    }
    let m = (b & 0x7f_ffff) + 0x1000;
    sign | (((e as u32) << 10) + (m >> 13)).min(0x7bff) as u16
}

/// The skeleton and the tracks of the muscles in a body in which each place lies where `at` says
pub fn rig(atlas: &Atlas, at: &dyn Fn(Vec3) -> Vec3) -> Rig {
    let mut rig = Rig::new(&atlas.man.joints, atlas.man.dofs.clone(), &atlas.man.glides, at);
    rig.slot = vec![None; atlas.parts.len()];
    // All left tracks first, then their twins in the same order
    for right in [false, true] {
        for (i, d) in atlas.man.parts.iter().enumerate().filter(|(_, d)| !d.us.is_empty()) {
            let twin = |i: usize| if right { atlas.parts[i].mirror } else { Some(i) };
            if let Some(id) = twin(i) {
                rig.add_track(id, d, twin, right, at);
            }
        }
    }
    rig
}

/// Middle and half size of the box around a part in him and in her
pub type Boxes = [(Vec3, Vec3); 2];

impl Engine {
    /// Take in the fields, as unpacked
    pub fn set_shape(&mut self, bytes: &[u8]) {
        let Some(desc) = &self.atlas.man.shape else { return };
        let s = Shape::new(desc, bytes);
        let (size, texels) = s.texels();
        self.gpu.set_shape(size, bytemuck::cast_slice(&texels));
        self.boxes = (0..self.atlas.man.count)
            .map(|i| {
                let p = &self.atlas.parts[i];
                let d = &self.atlas.man.parts[p.src];
                let (c, h) = (Vec3::from(d.c) * if p.src == i { Vec3::ONE } else { Vec3::new(-1.0, 1.0, 1.0) }, Vec3::from(d.h));
                if p.own {
                    return [(c - s.shift(c, p.outer), h), (c, h)];
                }
                let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
                for k in 0..27 {
                    let q = c + h * (Vec3::new((k / 9) as f32, (k / 3 % 3) as f32, (k % 3) as f32) - 1.0);
                    let q = q + s.shift(q, p.outer);
                    (lo, hi) = (lo.min(q), hi.max(q));
                }
                [(c, h), ((lo + hi) * 0.5, (hi - lo) * 0.5)]
            })
            .collect();
        self.shape = Some(s);
    }

    /// Turn into the woman (1) or back into the man (0), at once or before the eyes of whoever is looking
    pub fn turn_into(&mut self, share: f32, snap: bool) {
        if self.shape.is_none() {
            return;
        }
        self.share_goal = share;
        if snap && self.share != share {
            (self.turned, self.share) = (share, share);
            self.reshape();
        }
        self.dirty = true;
    }

    /// Go on turning. Whether anything changed
    pub(crate) fn turn(&mut self, dt: f32) -> bool {
        if self.turned == self.share_goal {
            return false;
        }
        let d = self.share_goal - self.turned;
        self.turned += d.clamp(-dt / TURN, dt / TURN);
        self.share = eased(self.turned);
        self.reshape();
        true
    }

    /// Answer all questions for the body as it will be once it has turned, until this is called with `false`
    pub fn ahead(&mut self, on: bool) {
        let share = if on { self.share_goal } else { eased(self.turned) };
        if self.share != share {
            self.share = share;
            self.reshape();
        }
    }

    /// Where places of the man's body lie in the woman's, or the other way round. Each has a fourth number:
    /// how much it goes with the skin rather than with what lies inside
    pub fn carry(&self, v: &[Vec4], back: bool) -> Vec<Vec3> {
        let Some(s) = &self.shape else { return v.iter().map(|q| q.truncate()).collect() };
        let shift = |p: Vec3, skin: f32| if skin == 0.0 { s.shift(p, false) } else { s.shift(p, false).lerp(s.shift(p, true), skin) };
        v.iter()
            .map(|q| {
                let p = q.truncate();
                if back { (0..9).fold(p, |x, _| p - shift(x, q.w)) } else { p + shift(p, q.w) }
            })
            .collect()
    }

    /// How far the body has turned into the woman's
    pub fn share(&self) -> f32 {
        self.share
    }

    /// Where a place that the atlas gives for a part lies in the body shown, at rest
    pub fn shaped(&self, i: usize, p: Vec3) -> Vec3 {
        let q = &self.atlas.parts[i];
        self.carried(p, q.own, q.outer as u8 as f32)
    }

    /// The same for a node of a vessel or nerve, which may lie anywhere between the fascia and the skin
    pub(crate) fn threaded(&self, i: usize, p: Vec3, skin: f32) -> Vec3 {
        self.carried(p, self.atlas.parts[i].own, skin)
    }

    fn carried(&self, p: Vec3, own: bool, skin: f32) -> Vec3 {
        let k = if own { self.share - 1.0 } else { self.share };
        let Some(s) = &self.shape else { return p };
        if self.share == 0.0 || k == 0.0 {
            return p;
        }
        let d = if skin == 0.0 || skin == 1.0 { s.shift(p, skin == 1.0) } else { s.shift(p, false).lerp(s.shift(p, true), skin) };
        p + d * k
    }

    /// How much larger things are at such a place than the atlas has them
    pub fn scale(&self, i: usize, p: Vec3) -> f32 {
        const H: f32 = 0.004;
        let d = |a: Vec3| (self.shaped(i, p + a * H) - self.shaped(i, p - a * H)) / (2.0 * H);
        d(Vec3::X).dot(d(Vec3::Y).cross(d(Vec3::Z))).max(0.01).cbrt()
    }

    /// Bring all that is worked out here in line with the shape of the body
    fn reshape(&mut self) {
        for (p, b) in self.atlas.parts.iter_mut().zip(&self.boxes) {
            p.centre = b[0].0.lerp(b[1].0, self.share);
            p.half = b[0].1.lerp(b[1].1, self.share);
            p.radius = p.half.length();
        }
        for (v, p) in self.pivot.iter_mut().zip(&self.atlas.parts) {
            *v = p.centre;
        }
        let mut r = rig(&self.atlas, &|p| self.carried(p, false, 0.0));
        std::mem::swap(&mut r.pose, &mut self.rig.pose);
        r.turn = self.rig.turn;
        self.rig = r;
        self.measure();
        let heart = Vitals::new(self);
        self.vitals.lie_like(heart);
        self.rig.update();
        self.string_beads();
        self.pose_dirty = true;
        self.touch();
    }

    /// Resting length of every muscle in the body shown
    pub(crate) fn measure(&mut self) {
        let rest = self.rig.at_rest;
        self.rig.at_rest = true;
        for k in 0..self.muscles.len() {
            self.muscles[k].1 = self.belly(self.muscles[k].0).max(1e-3);
        }
        self.rig.at_rest = rest;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn halves() {
        for x in [0.0f32, 1e-6, 2e-5, -3.7e-4, 0.0123, -0.0457, 0.06103, 0.999, 1.0, 1.5] {
            let h = super::half(x);
            let (e, m) = ((h >> 10 & 31) as i32, (h & 1023) as f32);
            let back = if e == 0 { m / 16_777_216.0 } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) } * if h >> 15 > 0 { -1.0 } else { 1.0 };
            assert!((back - x).abs() <= (x.abs() / 2000.0).max(4e-8), "{x} came back as {back}");
        }
    }
}
