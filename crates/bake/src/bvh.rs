//! Small binned-SAH BVH over triangles: occlusion rays, nearest hit, closest point.
use glam::Vec3A;

#[derive(Clone, Copy)]
struct Node {
    lo: Vec3A,
    hi: Vec3A,
    /// leaf: first triangle; inner: index of the right child (left child is always self + 1)
    a: u32,
    /// triangle count, 0 for inner nodes
    n: u32,
}

pub struct Bvh {
    nodes: Vec<Node>,
    tri: Vec<[Vec3A; 3]>,
    pub prim: Vec<u32>,
}

pub struct Hit {
    pub t: f32,
    /// triangle, as numbered on the way in
    pub tri: u32,
}

impl Bvh {
    pub fn new(tris: Vec<[Vec3A; 3]>) -> Bvh {
        let n = tris.len();
        let mut order: Vec<u32> = (0..n as u32).collect();
        let bounds: Vec<(Vec3A, Vec3A, Vec3A)> = tris
            .iter()
            .map(|t| {
                let lo = t[0].min(t[1]).min(t[2]);
                let hi = t[0].max(t[1]).max(t[2]);
                (lo, hi, (lo + hi) * 0.5)
            })
            .collect();
        let mut nodes = Vec::with_capacity(n);
        if n > 0 {
            build(&mut nodes, &mut order, 0, &bounds);
        }
        let tri = order.iter().map(|&i| tris[i as usize]).collect();
        Bvh { nodes, tri, prim: order }
    }

    /// Lower bound on the distance to any triangle (distance to the root box).
    pub fn bound(&self, p: Vec3A) -> f32 {
        self.nodes.first().map_or(f32::MAX, |n| (n.lo - p).max(p - n.hi).max(Vec3A::ZERO).length())
    }

    /// Any-hit occlusion test.
    pub fn occluded(&self, o: Vec3A, d: Vec3A, tmax: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = d.recip();
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let i = stack[sp] as usize;
            let nd = &self.nodes[i];
            if slab(nd, o, inv, tmax).is_none() {
                continue;
            }
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    if let Some(t) = isect(&self.tri[k as usize], o, d) {
                        if t < tmax {
                            return true;
                        }
                    }
                }
            } else {
                stack[sp] = nd.a;
                stack[sp + 1] = i as u32 + 1;
                sp += 2;
            }
        }
        false
    }

    pub fn nearest(&self, o: Vec3A, d: Vec3A, tmax: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = d.recip();
        let mut best = tmax;
        let mut hit = None;
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let i = stack[sp] as usize;
            let nd = &self.nodes[i];
            if slab(nd, o, inv, best).is_none() {
                continue;
            }
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    if let Some(t) = isect(&self.tri[k as usize], o, d) {
                        if t < best {
                            best = t;
                            hit = Some(Hit { t, tri: self.prim[k as usize] });
                        }
                    }
                }
            } else {
                let (l, r) = (i as u32 + 1, nd.a);
                let tl = slab(&self.nodes[l as usize], o, inv, best);
                let tr = slab(&self.nodes[r as usize], o, inv, best);
                let near_left = tl.unwrap_or(f32::MAX) <= tr.unwrap_or(f32::MAX);
                let (a, b, ta, tb) = if near_left { (l, r, tl, tr) } else { (r, l, tr, tl) };
                if tb.is_some() {
                    stack[sp] = b;
                    sp += 1;
                }
                if ta.is_some() {
                    stack[sp] = a;
                    sp += 1;
                }
            }
        }
        hit
    }

    /// Distance to the closest point, searching no farther than `limit`.
    pub fn distance(&self, p: Vec3A, limit: f32) -> f32 {
        self.closest_point(p, limit).0
    }

    pub fn closest_point(&self, p: Vec3A, limit: f32) -> (f32, Vec3A) {
        self.closest(p, limit).map_or((limit, p), |(d, at, _)| (d, at))
    }

    /// The closest point within `limit`: how far, where, and on which triangle.
    pub fn closest(&self, p: Vec3A, limit: f32) -> Option<(f32, Vec3A, u32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut hit = None;
        let mut best = limit * limit;
        let mut stack = [(0u32, 0f32); 64];
        stack[0] = (0, box_d2(&self.nodes[0], p));
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let (i, d2) = stack[sp];
            if d2 >= best {
                continue;
            }
            let nd = &self.nodes[i as usize];
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    let t = &self.tri[k as usize];
                    let c = closest(p, t[0], t[1], t[2]);
                    let d = (c - p).length_squared();
                    if d < best {
                        best = d;
                        hit = Some((c, self.prim[k as usize]));
                    }
                }
            } else {
                let (l, r) = (i + 1, nd.a);
                let dl = box_d2(&self.nodes[l as usize], p);
                let dr = box_d2(&self.nodes[r as usize], p);
                if dl < dr {
                    stack[sp] = (r, dr);
                    stack[sp + 1] = (l, dl);
                } else {
                    stack[sp] = (l, dl);
                    stack[sp + 1] = (r, dr);
                }
                sp += 2;
            }
        }
        hit.map(|(at, k)| (best.sqrt(), at, k))
    }

    /// Every triangle crossed by the segment, unsorted.
    pub fn crossings(&self, o: Vec3A, d: Vec3A, tmax: f32, out: &mut Vec<u32>) {
        out.clear();
        if self.nodes.is_empty() {
            return;
        }
        let inv = d.recip();
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let i = stack[sp] as usize;
            let nd = &self.nodes[i];
            if slab(nd, o, inv, tmax).is_none() {
                continue;
            }
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    if isect(&self.tri[k as usize], o, d).is_some_and(|t| t < tmax) {
                        out.push(self.prim[k as usize]);
                    }
                }
            } else {
                stack[sp] = nd.a;
                stack[sp + 1] = i as u32 + 1;
                sp += 2;
            }
        }
    }
}

fn build(nodes: &mut Vec<Node>, order: &mut [u32], first: u32, b: &[(Vec3A, Vec3A, Vec3A)]) -> u32 {
    let mut lo = Vec3A::MAX;
    let mut hi = Vec3A::MIN;
    let mut clo = Vec3A::MAX;
    let mut chi = Vec3A::MIN;
    for &i in order.iter() {
        let (l, h, c) = b[i as usize];
        lo = lo.min(l);
        hi = hi.max(h);
        clo = clo.min(c);
        chi = chi.max(c);
    }
    let me = nodes.len() as u32;
    nodes.push(Node { lo, hi, a: first, n: order.len() as u32 });
    if order.len() <= 4 {
        return me;
    }
    let ext = chi - clo;
    let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
    let mut mid = order.len() / 2;
    if ext[axis] > 1e-12 {
        const B: usize = 16;
        let k = B as f32 * 0.9999 / ext[axis];
        let bin = |i: u32| ((b[i as usize].2[axis] - clo[axis]) * k) as usize;
        let mut cnt = [0u32; B];
        let mut bl = [Vec3A::MAX; B];
        let mut bh = [Vec3A::MIN; B];
        for &i in order.iter() {
            let j = bin(i);
            cnt[j] += 1;
            bl[j] = bl[j].min(b[i as usize].0);
            bh[j] = bh[j].max(b[i as usize].1);
        }
        let area = |l: Vec3A, h: Vec3A| {
            let e = (h - l).max(Vec3A::ZERO);
            e.x * e.y + e.y * e.z + e.z * e.x
        };
        let mut right = [0f32; B];
        let (mut l, mut h, mut c) = (Vec3A::MAX, Vec3A::MIN, 0);
        for j in (1..B).rev() {
            l = l.min(bl[j]);
            h = h.max(bh[j]);
            c += cnt[j];
            right[j] = if c > 0 { area(l, h) * c as f32 } else { 0.0 };
        }
        let (mut l, mut h, mut c) = (Vec3A::MAX, Vec3A::MIN, 0);
        let mut best = (f32::MAX, 0);
        for j in 0..B - 1 {
            l = l.min(bl[j]);
            h = h.max(bh[j]);
            c += cnt[j];
            if c == 0 || c as usize == order.len() {
                continue;
            }
            let cost = area(l, h) * c as f32 + right[j + 1];
            if cost < best.0 {
                best = (cost, j);
            }
        }
        if best.0 < f32::MAX {
            let mut i = 0;
            for j in 0..order.len() {
                if bin(order[j]) <= best.1 {
                    order.swap(i, j);
                    i += 1;
                }
            }
            mid = i;
        }
    }
    let (l, r) = order.split_at_mut(mid);
    build(nodes, l, first, b);
    let right = build(nodes, r, first + mid as u32, b);
    nodes[me as usize].a = right;
    nodes[me as usize].n = 0;
    me
}

#[inline]
fn slab(n: &Node, o: Vec3A, inv: Vec3A, tmax: f32) -> Option<f32> {
    let a = (n.lo - o) * inv;
    let b = (n.hi - o) * inv;
    let t0 = a.min(b).max_element().max(0.0);
    let t1 = a.max(b).min_element().min(tmax);
    (t0 <= t1).then_some(t0)
}

#[inline]
fn isect(t: &[Vec3A; 3], o: Vec3A, d: Vec3A) -> Option<f32> {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-7).then_some(t)
}

#[inline]
fn box_d2(n: &Node, p: Vec3A) -> f32 {
    (p.clamp(n.lo, n.hi) - p).length_squared()
}

/// Closest point on a triangle (Ericson, Real-Time Collision Detection 5.1.5).
fn closest(p: Vec3A, a: Vec3A, b: Vec3A, c: Vec3A) -> Vec3A {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let den = 1.0 / (va + vb + vc);
    a + ab * (vb * den) + ac * (vc * den)
}
