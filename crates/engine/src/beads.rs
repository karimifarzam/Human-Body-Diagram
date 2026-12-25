//! Balls that stand for findings of a known size, such as a nodule or a stone, and the spot in the body where
//! one belongs.
use crate::{Engine, HIDDEN, Look, atlas::BEADS, tubes};
use glam::Vec3;

const RINGS: usize = 14;
const SIDES: usize = 22;
/// Vertices and indices of a ball
pub const BALL: (usize, usize) = ((RINGS + 1) * (SIDES + 1), RINGS * SIDES * 6);

/// Gut: a finding sits in its wall
const HOLLOW: u8 = 12;

#[derive(Clone, Copy)]
pub struct Bead {
    /// middle, where the atlas has it
    pub at: Vec3,
    pub r: f32,
    /// the part it moves with
    pub on: usize,
    pub colour: Vec3,
}

impl Engine {
    /// Show these balls and no others
    pub fn set_beads(&mut self, b: &[Bead]) {
        self.beads = b[..b.len().min(BEADS)].to_vec();
        self.string_beads();
    }

    /// Hand the balls to the graphics chip, behind the walls of the vessels
    pub(crate) fn string_beads(&mut self) {
        if self.lines.lines.is_empty() {
            return;
        }
        let (s, (v0, i0)) = (self.atlas.keys.len() - 1, self.lines.size());
        let scale = Vec3::splat(65535.0) / self.ext;
        for k in 0..BEADS {
            let id = self.atlas.man.count + k;
            let Some(&b) = self.beads.get(k) else {
                self.atlas.parts[id].ranges = None;
                self.look(id, HIDDEN, true);
                continue;
            };
            let (j, w) = self.grip[b.on];
            // Balls keep their size, so once the body has changed they are stored where they lie in it
            let own = self.share() == 1.0 || self.atlas.parts[b.on].own;
            let place = if own { self.shaped(b.on, b.at) } else { b.at };
            let mut m = tubes::Mesh::default();
            for r in 0..=RINGS {
                let (up, y) = (r as f32 / RINGS as f32 * std::f32::consts::PI).sin_cos();
                for c in 0..=SIDES {
                    let (z, x) = (c as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                    let n = Vec3::new(x * up, y, z * up);
                    let p = ((place + n * b.r - self.lo) * scale + 0.5).clamp(Vec3::ZERO, Vec3::splat(65535.0));
                    let q = tubes::oct(n);
                    m.a.push([p.x as u16, p.y as u16, p.z as u16, id as u16]);
                    let g = w.map(|w| (w * 255.0 + 0.5) as u8);
                    m.b.push([j[0], j[1], j[2], j[3], g[0], g[1], g[2], g[3]]);
                    m.c.push([q[0] as u16, q[1] as u16, 0, 0]);
                    m.d.push([255, 255, 0, 0]);
                    if r < RINGS && c < SIDES {
                        let (a, d) = ((v0 + k * BALL.0 + m.a.len() - 1) as u32, SIDES as u32 + 1);
                        m.idx.extend([a, a + 1, a + d, a + 1, a + d + 1, a + d]);
                    }
                }
            }
            let v = v0 + k * BALL.0;
            self.gpu.write_stream(s, 0, v, bytemuck::cast_slice(&m.a));
            self.gpu.write_stream(s, 1, v, bytemuck::cast_slice(&m.b));
            self.gpu.write_stream(s, 2, v, bytemuck::cast_slice(&m.c));
            self.gpu.write_stream(s, 3, v, bytemuck::cast_slice(&m.d));
            self.gpu.write_stream(s, 4, i0 + k * BALL.1, bytemuck::cast_slice(&m.idx));
            let centre = self.shaped(b.on, b.at);
            let p = &mut self.atlas.parts[id];
            (p.centre, p.radius, p.half) = (centre, b.r, Vec3::splat(b.r));
            p.own = own;
            p.ranges = Some([[(i0 + k * BALL.1) as u32, BALL.1 as u32]; 3]);
            self.grip[id] = (j, w);
            self.set_tint(id, b.colour);
            self.look(id, Look { solid: 1.0, ..HIDDEN }, false);
        }
        self.touch();
    }

    /// Where a ball of radius `r` goes that belongs at a point of a part, as near as that is known: there, if
    /// the tissue is solid around it (then the second value is true), or else on the nearest bit of the
    /// surface, sunk in a little.
    pub fn seat(&self, i: usize, p: Vec3, r: f32) -> (Vec3, bool) {
        let part = &self.atlas.parts[i];
        let near = |a: Vec3, b: Vec3| a.distance_squared(p) < b.distance_squared(p);
        if part.sys + 1 == self.atlas.keys.len() {
            let side = if part.src == i { Vec3::ONE } else { Vec3::new(-1.0, 1.0, 1.0) };
            let nodes = self.lines.lines.iter().filter(|l| l.part == part.src).flat_map(|l| &self.lines.nodes[l.first..l.first + l.len]);
            return (nodes.map(|q| q.p * side).reduce(|a, b| if near(b, a) { b } else { a }).unwrap_or(p), false);
        }
        let Some((idx, _)) = self.mesh(i) else { return (p, false) };
        // Odd numbers of walls on the way out mean that the point is inside. Two of three ways decide.
        let ways = [Vec3::new(0.31, 0.89, 0.33), Vec3::new(-0.83, 0.12, 0.55), Vec3::new(0.27, -0.21, -0.94)];
        let mut walls = [0; 3];
        let mut best = (idx[0], self.still(i, idx[0]));
        for t in idx.chunks_exact(3) {
            let c = [t[0], t[1], t[2]].map(|v| self.still(i, v));
            for (n, d) in walls.iter_mut().zip(ways) {
                *n += crate::body::crossing(p, d, c).is_some_and(|t| t > 0.0) as u32;
            }
            for (v, c) in t.iter().zip(c) {
                if near(c, best.1) {
                    best = (*v, c);
                }
            }
        }
        if part.mat != HOLLOW && walls.iter().filter(|n| **n % 2 == 1).count() > 1 {
            return (p, true);
        }
        let mut n = Vec3::ZERO;
        for t in idx.chunks_exact(3).filter(|t| t.contains(&best.0)) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|v| self.still(i, v));
            n += (b - a).cross(c - a);
        }
        let out = if part.src == i { 1.0 } else { -1.0 };
        (best.1 - n.normalize_or_zero() * out * r * 0.35, false)
    }
}
