//! Vessels and nerves are shipped as centrelines and given their walls here.
use crate::atlas::LinesDesc;
use glam::Vec3;

#[derive(Clone, Copy)]
pub struct Node {
    pub p: Vec3,
    pub r: f32,
    pub j: [u8; 4],
    pub w: [f32; 4],
    pub tau: f32,
    /// how far it goes by the field for the skin, not by the one for all inside, see `shape.rs`
    pub skin: f32,
    /// upstream node, or usize::MAX at a source
    pub up: usize,
}

pub struct Line {
    pub part: usize,
    pub first: usize,
    pub len: usize,
    /// widest radius, which sets how finely the wall is divided
    girth: f32,
    sides: usize,
    /// where its wall begins among all vertices and indices
    pub v0: usize,
    pub i0: usize,
}

#[derive(Default)]
pub struct Lines {
    pub nodes: Vec<Node>,
    pub lines: Vec<Line>,
}

/// The walls of a run of lines, ready to be copied to the graphics chip
#[derive(Default)]
pub struct Mesh {
    pub a: Vec<[u16; 4]>,
    pub b: Vec<[u8; 8]>,
    pub c: Vec<[u16; 4]>,
    pub d: Vec<[u8; 4]>,
    pub idx: Vec<u32>,
}

/// The box that positions are measured in, and the longest way from the heart
#[derive(Clone, Copy)]
pub struct Frame {
    pub lo: Vec3,
    pub ext: Vec3,
    pub tau_max: f32,
}

/// One ring of a wall
struct Ring {
    at: Vec3,
    r: f32,
    /// directions along the tube and across it
    t: Vec3,
    u: Vec3,
    /// how far the ends round off
    cap: f32,
    live: f32,
    tau: f32,
}

impl Lines {
    /// Streams: position+radius u16x4, joints+weights u8x8, tau u16x2, upstream offset u32
    pub fn decode(bytes: &[u8], d: &LinesDesc, lo: Vec3, ext: Vec3) -> Lines {
        let n = d.points;
        let u16at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as f32;
        let nodes: Vec<Node> = (0..n)
            .map(|i| {
                let (a, b, c, u) = (i * 8, n * 8 + i * 8, n * 16 + i * 4, n * 20 + i * 4);
                let up = i32::from_le_bytes(bytes[u..u + 4].try_into().unwrap());
                Node {
                    p: lo + Vec3::new(u16at(a), u16at(a + 2), u16at(a + 4)) / 65535.0 * ext,
                    r: u16at(a + 6) / 65535.0 * d.r_max,
                    j: bytes[b..b + 4].try_into().unwrap(),
                    w: std::array::from_fn(|k| bytes[b + 4 + k] as f32 / 255.0),
                    tau: u16at(c) / 65535.0 * d.tau_max,
                    skin: u16at(c + 2) / 65535.0,
                    up: if up == 0 { usize::MAX } else { (i as i32 - up) as usize },
                }
            })
            .collect();
        let (mut first, mut v0, mut i0) = (0, 0, 0);
        let lines = d
            .list
            .iter()
            .map(|&[part, len]| {
                let girth = nodes[first..first + len].iter().map(|q| q.r).fold(0.0, f32::max);
                let sides = if girth > 0.004 { 14 } else if girth > 0.0016 { 9 } else if girth > 0.0007 { 7 } else { 5 };
                let l = Line { part, first, len, girth, sides, v0, i0 };
                first += len;
                // A ring at each node and one more to round off each end
                v0 += (len + 2) * (sides + 1);
                i0 += (len + 1) * sides * 6;
                l
            })
            .collect();
        Lines { nodes, lines }
    }

    /// Vertices and indices of all walls
    pub fn size(&self) -> (usize, usize) {
        self.lines.last().map_or((0, 0), |l| (l.v0 + (l.len + 2) * (l.sides + 1), l.i0 + (l.len + 1) * l.sides * 6))
    }

    /// Add the wall of one line. `only_active` collapses it where it carries no signal, so just the route remains.
    #[inline(never)]
    pub fn wall(&self, i: usize, f: &Frame, active: &dyn Fn(usize) -> f32, tau: &dyn Fn(usize) -> f32, only_active: bool, m: &mut Mesh) {
        let l = &self.lines[i];
        let p = &self.nodes[l.first..l.first + l.len];
        let k = l.sides + 1;
        let turns = (l.girth * std::f32::consts::TAU / 0.004).ceil().max(1.0);
        // The seam is there twice, once for each end of the texture
        let mut circle = [(0f32, 0f32, 0u16); 15];
        for (s, c) in circle[..k].iter_mut().enumerate() {
            let x = s as f32 / l.sides as f32;
            let (sin, cos) = (x * std::f32::consts::TAU).sin_cos();
            *c = (cos, sin, (x * turns * 1024.0) as u16);
        }
        let circle = &circle[..k];
        let scale = Vec3::splat(65535.0) / f.ext;
        let mut ring = |q: &Node, o: Ring| {
            let v = o.t.cross(o.u);
            let r = if only_active && o.live == 0.0 { 0.0 } else { o.r };
            let at = (o.at - f.lo) * scale + 0.5;
            let w = q.w.map(|w| (w * 255.0 + 0.5) as u8);
            let far = (o.tau / f.tau_max * 65535.0) as u16;
            for &(cos, sin, turn) in circle {
                let n = o.u * cos + v * sin;
                let x = at + n * r * scale;
                let n = oct(if o.cap == 0.0 { n } else { n + o.t * o.cap });
                m.a.push([x.x as u16, x.y as u16, x.z as u16, l.part as u16]);
                m.b.push([q.j[0], q.j[1], q.j[2], q.j[3], w[0], w[1], w[2], w[3]]);
                m.c.push([n[0] as u16, n[1] as u16, turn, far]);
                m.d.push([(o.live * 255.0) as u8, 235, (q.skin * 255.0 + 0.5) as u8, 60]);
            }
        };
        let dir = |i: usize| {
            let a = if i > 0 { (p[i].p - p[i - 1].p).normalize_or_zero() } else { Vec3::ZERO };
            let b = if i + 1 < p.len() { (p[i + 1].p - p[i].p).normalize_or_zero() } else { Vec3::ZERO };
            (a + b).normalize_or(if a == Vec3::ZERO { b } else { a }).normalize_or(Vec3::Y)
        };
        let mut t = dir(0);
        let mut u = t.any_orthonormal_vector();
        for (i, q) in p.iter().enumerate() {
            let nt = dir(i);
            // Parallel transport keeps the ring from twisting
            if t.cross(nt).length_squared() > 1e-10 {
                u = (glam::Quat::from_rotation_arc(t, nt) * u).normalize();
            }
            t = nt;
            u = (u - t * u.dot(t)).normalize();
            let (live, tau) = (active(l.first + i), tau(l.first + i));
            if i == 0 {
                ring(q, Ring { at: q.p - t * q.r * 0.5, r: q.r * 0.15, t, u, cap: -3.0, live, tau });
            }
            ring(q, Ring { at: q.p, r: q.r, t, u, cap: 0.0, live, tau });
            if i + 1 == p.len() {
                ring(q, Ring { at: q.p + t * q.r * 0.5, r: q.r * 0.15, t, u, cap: 3.0, live, tau });
            }
        }
        for r in 0..l.len + 1 {
            for s in 0..l.sides {
                let (a, k) = ((l.v0 + r * k + s) as u32, k as u32);
                m.idx.extend([a, a + 1, a + k, a + 1, a + k + 1, a + k]);
            }
        }
    }
}

pub fn oct(n: Vec3) -> [i16; 2] {
    let s = n.x.abs() + n.y.abs() + n.z.abs();
    let (mut x, mut y) = (n.x / s, n.y / s);
    if n.z < 0.0 {
        (x, y) = ((1.0 - y.abs()) * if x >= 0.0 { 1.0 } else { -1.0 }, (1.0 - x.abs()) * if y >= 0.0 { 1.0 } else { -1.0 });
    }
    [(x * 32767.0).round() as i16, (y * 32767.0).round() as i16]
}
