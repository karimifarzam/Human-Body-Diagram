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
    /// upstream node, or usize::MAX at a source
    pub up: usize,
}

pub struct Line {
    pub part: usize,
    pub first: usize,
    pub len: usize,
    /// widest radius, which sets how finely the wall is divided
    girth: f32,
}

#[derive(Default)]
pub struct Lines {
    pub nodes: Vec<Node>,
    pub lines: Vec<Line>,
}

pub struct Mesh {
    pub a: Vec<[u16; 4]>,
    pub b: Vec<[u8; 8]>,
    pub c: Vec<[u16; 4]>,
    pub d: Vec<[u8; 4]>,
    pub idx: Vec<u32>,
    /// index range per part
    pub ranges: Vec<(usize, [u32; 2])>,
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
                    up: if up == 0 { usize::MAX } else { (i as i32 - up) as usize },
                }
            })
            .collect();
        let lines = d.list.iter().map(|l| Line { part: l[0], first: l[1], len: l[2], girth: nodes[l[1]..l[1] + l[2]].iter().map(|q| q.r).fold(0.0, f32::max) }).collect();
        Lines { nodes, lines }
    }

    /// `only_active` collapses every line that carries no signal, so just the route remains
    pub fn mesh(&self, lo: Vec3, ext: Vec3, tau_max: f32, active: &dyn Fn(usize) -> f32, tau: &dyn Fn(usize) -> f32, only_active: bool) -> Mesh {
        let mut m = Mesh { a: vec![], b: vec![], c: vec![], d: vec![], idx: vec![], ranges: vec![] };
        for l in &self.lines {
            let start = m.idx.len() as u32;
            let p = &self.nodes[l.first..l.first + l.len];
            let rmax = l.girth;
            let sides = if rmax > 0.004 { 14 } else if rmax > 0.0016 { 9 } else if rmax > 0.0007 { 7 } else { 5 };
            let dir = |i: usize| {
                let a = if i > 0 { (p[i].p - p[i - 1].p).normalize_or_zero() } else { Vec3::ZERO };
                let b = if i + 1 < p.len() { (p[i + 1].p - p[i].p).normalize_or_zero() } else { Vec3::ZERO };
                (a + b).normalize_or(if a == Vec3::ZERO { b } else { a }).normalize_or(Vec3::Y)
            };
            let mut t = dir(0);
            let mut u = t.any_orthonormal_vector();
            let ring = |m: &mut Mesh, at: Vec3, r: f32, t: Vec3, u: Vec3, q: &Node, flat: Vec3, live: f32, tau: f32| {
                let v = t.cross(u);
                for s in 0..=sides {
                    let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                    let n = u * a.cos() + v * a.sin();
                    let r = if only_active && live == 0.0 { 0.0 } else { r };
                    let x = ((at + n * r - lo) / ext * 65535.0).round().clamp(Vec3::ZERO, Vec3::splat(65535.0));
                    m.a.push([x.x as u16, x.y as u16, x.z as u16, l.part as u16]);
                    let w = q.w.map(|w| (w * 255.0).round() as u8);
                    m.b.push([q.j[0], q.j[1], q.j[2], q.j[3], w[0], w[1], w[2], w[3]]);
                    let o = oct((n + flat).normalize());
                    let turns = (rmax * std::f32::consts::TAU / 0.004).ceil().max(1.0);
                    m.c.push([o[0] as u16, o[1] as u16, (s as f32 / sides as f32 * turns * 1024.0) as u16, (tau / tau_max * 65535.0) as u16]);
                    m.d.push([(live * 255.0) as u8, 235, 0, 60]);
                }
            };
            let n0 = m.a.len() as u32;
            let mut rings = 0u32;
            for i in 0..p.len() {
                let nt = dir(i);
                // Parallel transport keeps the ring from twisting
                let ax = t.cross(nt);
                if ax.length_squared() > 1e-10 {
                    let q = glam::Quat::from_rotation_arc(t, nt);
                    u = (q * u).normalize();
                }
                t = nt;
                u = (u - t * u.dot(t)).normalize();
                // Mitre the ring where the path bends so the wall keeps its girth
                let (live, tq) = (active(l.first + i), tau(l.first + i));
                if i == 0 {
                    ring(&mut m, p[0].p - t * p[0].r * 0.5, p[0].r * 0.15, t, u, &p[0], -t * 3.0, live, tq);
                    rings += 1;
                }
                ring(&mut m, p[i].p, p[i].r, t, u, &p[i], Vec3::ZERO, live, tq);
                rings += 1;
                if i + 1 == p.len() {
                    ring(&mut m, p[i].p + t * p[i].r * 0.5, p[i].r * 0.15, t, u, &p[i], t * 3.0, live, tq);
                    rings += 1;
                }
            }
            let k = sides as u32 + 1;
            for r in 0..rings - 1 {
                for s in 0..sides as u32 {
                    let a = n0 + r * k + s;
                    m.idx.extend([a, a + 1, a + k, a + 1, a + k + 1, a + k]);
                }
            }
            let end = m.idx.len() as u32;
            match m.ranges.last_mut() {
                Some(x) if x.0 == l.part => x.1[1] += end - start,
                _ => m.ranges.push((l.part, [start, end - start])),
            }
        }
        m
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
