//! Mesh utilities: normals, components, smoothing, and the harmonic fibre field.
use crate::steady::HashMap;
use glam::{Vec2, Vec3};

pub fn normals(pos: &[Vec3], tri: &[[u32; 3]]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; pos.len()];
    for t in tri {
        let p = t.map(|i| pos[i as usize]);
        let f = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        for k in 0..3 {
            let a = (p[(k + 1) % 3] - p[k]).normalize_or_zero();
            let b = (p[(k + 2) % 3] - p[k]).normalize_or_zero();
            n[t[k] as usize] += f * a.dot(b).clamp(-1.0, 1.0).acos();
        }
    }
    n.iter().map(|v| v.normalize_or(Vec3::Y)).collect()
}

pub struct Adj {
    pub off: Vec<u32>,
    pub nb: Vec<u32>,
}

impl Adj {
    pub fn new(nv: usize, tri: &[[u32; 3]]) -> Adj {
        let mut e: Vec<(u32, u32)> = tri
            .iter()
            .flat_map(|t| (0..3).flat_map(move |k| [(t[k], t[(k + 1) % 3]), (t[(k + 1) % 3], t[k])]))
            .collect();
        e.sort_unstable();
        e.dedup();
        let mut off = vec![0u32; nv + 1];
        for &(a, _) in &e {
            off[a as usize + 1] += 1;
        }
        for i in 0..nv {
            off[i + 1] += off[i];
        }
        Adj { off, nb: e.into_iter().map(|x| x.1).collect() }
    }
    pub fn of(&self, i: usize) -> &[u32] {
        &self.nb[self.off[i] as usize..self.off[i + 1] as usize]
    }
}

/// Connected component id per vertex.
pub fn components(adj: &Adj) -> (Vec<u32>, usize) {
    let n = adj.off.len() - 1;
    let mut id = vec![u32::MAX; n];
    let mut c = 0;
    let mut st = vec![];
    for s in 0..n {
        if id[s] != u32::MAX {
            continue;
        }
        id[s] = c;
        st.push(s as u32);
        while let Some(i) = st.pop() {
            for &j in adj.of(i as usize) {
                if id[j as usize] == u32::MAX {
                    id[j as usize] = c;
                    st.push(j);
                }
            }
        }
        c += 1;
    }
    (id, c as usize)
}

/// Flip closed components whose winding points inward.
pub fn orient(pos: &[Vec3], tri: &mut [[u32; 3]], comp: &[u32], nc: usize) {
    let mut vol = vec![0f64; nc];
    let mut c0 = vec![Vec3::ZERO; nc];
    let mut cn = vec![0f32; nc];
    for (i, &c) in comp.iter().enumerate() {
        c0[c as usize] += pos[i];
        cn[c as usize] += 1.0;
    }
    for t in tri.iter() {
        let c = comp[t[0] as usize] as usize;
        let o = c0[c] / cn[c];
        let p = t.map(|i| pos[i as usize] - o);
        vol[c] += p[0].dot(p[1].cross(p[2])) as f64;
    }
    for t in tri.iter_mut() {
        if vol[comp[t[0] as usize] as usize] < 0.0 {
            t.swap(1, 2);
        }
    }
}

/// Signed volume means little for an open shell. There, the side that sees more sky is the outside.
pub fn face_out(pos: &[Vec3], tri: &mut [[u32; 3]], comp: &[u32], nc: usize) {
    let mut edges: crate::steady::HashMap<(u32, u32), u32> = Default::default();
    for t in tri.iter() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut open = vec![0u32; nc];
    for (e, n) in &edges {
        open[comp[e.0 as usize] as usize] += (*n == 1) as u32;
    }
    if open.iter().all(|&n| n < 3) {
        return;
    }
    let bvh = crate::bvh::Bvh::new(tri.iter().map(|t| t.map(|i| pos[i as usize].into())).collect());
    let mut by: Vec<Vec<usize>> = vec![vec![]; nc];
    for (i, t) in tri.iter().enumerate() {
        by[comp[t[0] as usize] as usize].push(i);
    }
    for c in (0..nc).filter(|&c| open[c] >= 3) {
        let (mut front, mut back) = (0, 0);
        for &i in by[c].iter().step_by((by[c].len() / 80).max(1)) {
            let [a, b, d] = tri[i].map(|k| pos[k as usize]);
            let n = (b - a).cross(d - a).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let (u, w) = n.any_orthonormal_pair();
            for r in 0..10 {
                let h = crate::hemi(r, 10);
                for (s, out) in [(1.0, &mut front), (-1.0, &mut back)] {
                    let o = (a + b + d) / 3.0 + n * s * 0.0006;
                    *out += !bvh.occluded(o.into(), (u * h.x + w * h.y + n * h.z * s).into(), 0.4) as i32;
                }
            }
        }
        if back as f32 > front as f32 * 1.08 + 4.0 {
            for &i in &by[c] {
                tri[i].swap(1, 2);
            }
        }
    }
}

pub fn smooth(v: &mut [f32], adj: &Adj, iters: usize) {
    for _ in 0..iters {
        let old = v.to_vec();
        for i in 0..v.len() {
            let nb = adj.of(i);
            if !nb.is_empty() {
                let m = nb.iter().map(|&j| old[j as usize]).sum::<f32>() / nb.len() as f32;
                v[i] = 0.5 * old[i] + 0.5 * m;
            }
        }
    }
}

/// Graph geodesic distances from a set of sources.
pub fn dijkstra(pos: &[Vec3], adj: &Adj, src: &[u32]) -> Vec<f32> {
    use std::{cmp::Reverse, collections::BinaryHeap};
    let mut d = vec![f32::MAX; pos.len()];
    let mut h = BinaryHeap::new();
    for &s in src {
        d[s as usize] = 0.0;
        h.push((Reverse(0u32), s));
    }
    while let Some((Reverse(k), i)) = h.pop() {
        let di = f32::from_bits(k);
        if di > d[i as usize] {
            continue;
        }
        for &j in adj.of(i as usize) {
            let n = di + pos[i as usize].distance(pos[j as usize]);
            if n < d[j as usize] {
                d[j as usize] = n;
                h.push((Reverse(n.to_bits()), j));
            }
        }
    }
    d
}

pub struct Fibre {
    /// 0 at the origin, 1 at the insertion
    pub t: Vec<f32>,
    /// Per-corner texture coordinate (across, along) in repeats; `None` where undefined
    pub corner: Vec<[Vec2; 3]>,
    pub length: f32,
}

/// Fibre architecture as a Laplacian field (Choi & Blemker 2013): `t` is harmonic
/// between the attachment sites, so its gradient follows the fascicles. The
/// conjugate one-form `*dt` is closed wherever `t` is harmonic, so integrating it
/// face to face gives a coordinate *across* the fibres that converges into the
/// tendons exactly as fascicles do.
pub fn fibre(pos: &[Vec3], tri: &[[u32; 3]], adj: &Adj, s0: &[u32], s1: &[u32], rep: Vec2) -> Fibre {
    let nv = pos.len();
    let w = Cot::new(pos, tri, adj, None);
    let mut fixed = vec![f32::NAN; nv];
    for &i in s0 {
        fixed[i as usize] = 0.0;
    }
    for &i in s1 {
        fixed[i as usize] = 1.0;
    }
    // Geodesic blend is an excellent initial guess and keeps CG iterations low.
    let (d0, d1) = (dijkstra(pos, adj, s0), dijkstra(pos, adj, s1));
    let mut x: Vec<f32> = (0..nv)
        .map(|i| if fixed[i].is_nan() { d0[i] / (d0[i] + d1[i]).max(1e-9) } else { fixed[i] })
        .map(|v| if v.is_finite() { v } else { 0.5 })
        .collect();
    w.solve(adj, &fixed, &vec![0.0; nv], &mut x, 900);
    let t: Vec<f32> = x.iter().map(|v| v.clamp(0.0, 1.0)).collect();
    let phi = w.conjugate(tri, &x);
    // Flux through a level set is the period of phi around the muscle.
    let flux: f32 = s0
        .iter()
        .flat_map(|&i| adj.of(i as usize).iter().map(move |&j| (i, j)))
        .filter(|&(_, j)| fixed[j as usize] != 0.0)
        .map(|(i, j)| w.edge(i, j) * (x[j as usize] - x[i as usize]))
        .sum::<f32>()
        .abs()
        .max(1e-6);

    let area: f32 = tri.iter().map(|t| 0.5 * (pos[t[1] as usize] - pos[t[0] as usize]).cross(pos[t[2] as usize] - pos[t[0] as usize]).length()).sum();
    let length = {
        // geodesic length between the attachment sites, area-robust via the median of d0 + d1
        let mut s: Vec<f32> = (0..nv).map(|i| d0[i] + d1[i]).filter(|v| v.is_finite() && *v < 1e3).collect();
        s.sort_by(f32::total_cmp);
        if s.is_empty() { 0.1 } else { s[s.len() / 3] }.max(0.004)
    };
    let circ = area / length;
    let m = (circ / rep.x).round().max(1.0);
    let ku = m / flux;
    let kv = length / rep.y;
    let corner = tri.iter().zip(&phi).map(|(tr, u)| std::array::from_fn(|k| Vec2::new(u[k] * ku, t[tr[k] as usize] * kv))).collect();
    Fibre { t, corner, length }
}

/// Coordinates for a surface whose lines run from sources to sinks: `b` says how many repeats of the
/// texture spring from each vertex and must sum to zero. As every loop around a source counts a whole
/// number of them, the texture closes without a seam. Across and along come out equally scaled.
pub fn stream(pos: &[Vec3], tri: &[[u32; 3]], adj: &Adj, b: &[f32]) -> Vec<[Vec2; 3]> {
    let w = Cot::new(pos, tri, adj, None);
    let mut x = vec![0.0; pos.len()];
    w.solve(adj, &vec![f32::NAN; pos.len()], b, &mut x, 6000);
    let low = x.iter().copied().fold(f32::MAX, f32::min);
    let phi = w.conjugate(tri, &x);
    tri.iter().zip(&phi).map(|(t, u)| std::array::from_fn(|k| Vec2::new(u[k], x[t[k] as usize] - low))).collect()
}

/// Rain falls evenly on a surface and runs off through the places that are `fixed`: how high it stands
/// everywhere (`NAN` marks what is not fixed). `ease` says how readily each triangle lets it pass.
pub fn drain(pos: &[Vec3], tri: &[[u32; 3]], adj: &Adj, ease: &[f32], fixed: &[f32]) -> Vec<f32> {
    let w = Cot::new(pos, tri, adj, Some(ease));
    let mut rain = vec![0.0; pos.len()];
    for t in tri {
        let [a, b, c] = t.map(|i| pos[i as usize]);
        // in square centimetres, so that the numbers stay near one
        let s = (b - a).cross(c - a).length() * 0.5e4 / 3.0;
        t.iter().for_each(|&i| rain[i as usize] += s);
    }
    let mut x: Vec<f32> = fixed.iter().map(|f| if f.is_nan() { 0.0 } else { *f }).collect();
    rain.iter_mut().zip(fixed).filter(|(_, f)| !f.is_nan()).for_each(|(r, _)| *r = 0.0);
    w.solve(adj, fixed, &rain, &mut x, 9000);
    x
}

/// Cotangent weights of a mesh
struct Cot {
    w: HashMap<(u32, u32), f32>,
    /// the same, in the order of the neighbour lists
    row: Vec<f32>,
    diag: Vec<f32>,
}

impl Cot {
    fn new(pos: &[Vec3], tri: &[[u32; 3]], adj: &Adj, ease: Option<&[f32]>) -> Cot {
        let nv = pos.len();
        let mut w: HashMap<(u32, u32), f32> = HashMap::with_capacity_and_hasher(tri.len() * 2, Default::default());
        for (f, t) in tri.iter().enumerate() {
            let ease = ease.map_or(1.0, |e| e[f]);
            for k in 0..3 {
                let (i, j, o) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                let a = pos[i as usize] - pos[o as usize];
                let b = pos[j as usize] - pos[o as usize];
                let cot = (a.dot(b) / a.cross(b).length().max(1e-12)).clamp(0.03, 12.0);
                *w.entry((i.min(j), i.max(j))).or_default() += 0.5 * cot * ease;
            }
        }
        let row: Vec<f32> = (0..nv).flat_map(|i| adj.of(i).iter().map(move |&j| (i as u32, j))).map(|(i, j)| w[&(i.min(j), i.max(j))]).collect();
        let diag = (0..nv).map(|i| row[adj.off[i] as usize..adj.off[i + 1] as usize].iter().sum::<f32>().max(1e-9)).collect();
        Cot { w, row, diag }
    }

    fn edge(&self, i: u32, j: u32) -> f32 {
        self.w[&(i.min(j), i.max(j))]
    }

    /// Conjugate gradients on `L x = b` for every vertex that is not `fixed`
    fn solve(&self, adj: &Adj, fixed: &[f32], b: &[f32], x: &mut [f32], rounds: usize) {
        let (nv, cw, diag) = (x.len(), &self.row, &self.diag);
        let mul = |x: &[f32], free_only: bool| -> Vec<f32> {
            (0..nv)
                .map(|i| {
                    if !fixed[i].is_nan() {
                        return 0.0;
                    }
                    let r = adj.off[i] as usize..adj.off[i + 1] as usize;
                    let mut s = diag[i] * x[i];
                    for (k, &j) in r.clone().zip(&adj.nb[r]) {
                        if !free_only || fixed[j as usize].is_nan() {
                            s -= cw[k] * x[j as usize];
                        }
                    }
                    s
                })
                .collect()
        };
        let mut r: Vec<f32> = mul(x, false).iter().zip(b).map(|(v, b)| b - v).collect();
        let mut z: Vec<f32> = r.iter().zip(diag).map(|(a, d)| a / d).collect();
        let mut p = z.clone();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (*x as f64) * (*y as f64)).sum::<f64>();
        let mut rz = dot(&r, &z);
        let rz0 = rz;
        for _ in 0..rounds {
            if rz <= rz0 * 1e-9 || rz < 1e-16 {
                break;
            }
            let ap = mul(&p, true);
            let a = (rz / dot(&p, &ap).max(1e-30)) as f32;
            for i in 0..nv {
                x[i] += a * p[i];
                r[i] -= a * ap[i];
            }
            for i in 0..nv {
                z[i] = r[i] / diag[i];
            }
            let rz1 = dot(&r, &z);
            let b = (rz1 / rz) as f32;
            rz = rz1;
            for i in 0..nv {
                p[i] = z[i] + b * p[i];
            }
        }
    }

    /// The other half of a harmonic field: integrated from face to face, it counts the lines crossed.
    /// One value for every corner of every triangle, as it need not close around a loop.
    fn conjugate(&self, tri: &[[u32; 3]], x: &[f32]) -> Vec<[f32; 3]> {
        let mut ef: HashMap<(u32, u32), [u32; 2]> = HashMap::with_capacity_and_hasher(tri.len() * 2, Default::default());
        for (f, tr) in tri.iter().enumerate() {
            for k in 0..3 {
                let (i, j) = (tr[k], tr[(k + 1) % 3]);
                let e = ef.entry((i.min(j), i.max(j))).or_insert([u32::MAX; 2]);
                if e[0] == u32::MAX {
                    e[0] = f as u32
                } else {
                    e[1] = f as u32
                }
            }
        }
        let across = |f: u32, k: usize| -> Option<(u32, f32)> {
            let tr = tri[f as usize];
            let (i, j) = (tr[k], tr[(k + 1) % 3]);
            let e = ef[&(i.min(j), i.max(j))];
            let g = if e[0] == f { e[1] } else { e[0] };
            (g != u32::MAX && g != f).then(|| (g, self.edge(i, j) * (x[j as usize] - x[i as usize])))
        };
        let nf = tri.len();
        let mut phi = vec![f32::NAN; nf];
        let mut q = std::collections::VecDeque::new();
        for s in 0..nf {
            if !phi[s].is_nan() {
                continue;
            }
            phi[s] = 0.0;
            q.push_back(s as u32);
            while let Some(f) = q.pop_front() {
                for k in 0..3 {
                    if let Some((g, d)) = across(f, k) {
                        if phi[g as usize].is_nan() {
                            phi[g as usize] = phi[f as usize] + d;
                            q.push_back(g);
                        }
                    }
                }
            }
        }
        // Average over the fan of faces around a vertex, expressed relative to each face's branch.
        let nv = x.len();
        let mut vf: Vec<Vec<u32>> = vec![vec![]; nv];
        for (f, tr) in tri.iter().enumerate() {
            for &i in tr {
                vf[i as usize].push(f as u32);
            }
        }
        let mut corner = vec![[0f32; 3]; nf];
        let mut rel: HashMap<u32, f32> = HashMap::default();
        for v in 0..nv as u32 {
            let fan = &vf[v as usize];
            if fan.is_empty() {
                continue;
            }
            rel.clear();
            rel.insert(fan[0], 0.0);
            let mut st = vec![fan[0]];
            while let Some(f) = st.pop() {
                for k in 0..3 {
                    let tr = tri[f as usize];
                    if tr[k] != v && tr[(k + 1) % 3] != v {
                        continue;
                    }
                    if let Some((g, d)) = across(f, k) {
                        if !rel.contains_key(&g) {
                            rel.insert(g, rel[&f] + d);
                            st.push(g);
                        }
                    }
                }
            }
            let mean = rel.values().sum::<f32>() / rel.len() as f32;
            for &f in fan {
                let k = tri[f as usize].iter().position(|&i| i == v).unwrap();
                corner[f as usize][k] = phi[f as usize] + mean - rel.get(&f).copied().unwrap_or(mean);
            }
        }
        corner
    }
}

/// Algebraic sphere fit.
pub fn fit_sphere(p: &[Vec3]) -> (Vec3, f32) {
    let c = p.iter().sum::<Vec3>() / p.len() as f32;
    let mut a = [[0f64; 5]; 4];
    for q in p {
        let q = (*q - c) * 1000.0;
        let r = [q.x as f64, q.y as f64, q.z as f64, 1.0];
        let b = q.length_squared() as f64;
        for i in 0..4 {
            for j in 0..4 {
                a[i][j] += r[i] * r[j];
            }
            a[i][4] += r[i] * b;
        }
    }
    let s = solve(a);
    let o = Vec3::new(s[0] as f32, s[1] as f32, s[2] as f32) * 0.5;
    let r = ((s[3] + (o.length_squared()) as f64).max(0.0)).sqrt() as f32;
    (c + o / 1000.0, r / 1000.0)
}

fn solve<const N: usize, const M: usize>(mut a: [[f64; M]; N]) -> [f64; N] {
    for i in 0..N {
        let p = (i..N).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs())).unwrap();
        a.swap(i, p);
        let d = if a[i][i].abs() < 1e-12 { 1e-12 } else { a[i][i] };
        for j in 0..M {
            a[i][j] /= d;
        }
        for k in 0..N {
            if k != i {
                let f = a[k][i];
                for j in 0..M {
                    a[k][j] -= f * a[i][j];
                }
            }
        }
    }
    std::array::from_fn(|i| a[i][M - 1])
}

/// Axis a set of surface normals is most perpendicular to, plus a point on it: a cylinder fit
/// for hinge joints. Returns (centre, unit axis, radius).
pub fn fit_hinge(p: &[Vec3], n: &[Vec3]) -> (Vec3, Vec3, f32) {
    let mut m = glam::Mat3::ZERO;
    for v in n {
        m += glam::Mat3::from_cols(*v * v.x, *v * v.y, *v * v.z);
    }
    // smallest eigenvector by inverse iteration
    let inv = (m * (1.0 / n.len() as f32) + glam::Mat3::IDENTITY * 1e-4).inverse();
    let mut a = Vec3::new(1.0, 0.1, 0.05);
    for _ in 0..60 {
        a = (inv * a).normalize();
    }
    if a.x < 0.0 {
        a = -a;
    }
    let (u, v) = a.any_orthonormal_pair();
    let c = p.iter().sum::<Vec3>() / p.len() as f32;
    let mut s = [[0f64; 4]; 3];
    for q in p {
        let q = (*q - c) * 1000.0;
        let r = [q.dot(u) as f64, q.dot(v) as f64, 1.0];
        let b = r[0] * r[0] + r[1] * r[1];
        for i in 0..3 {
            for j in 0..3 {
                s[i][j] += r[i] * r[j];
            }
            s[i][3] += r[i] * b;
        }
    }
    let s = solve(s);
    let (x, y) = (s[0] * 0.5, s[1] * 0.5);
    let r = (s[2] + x * x + y * y).max(0.0).sqrt();
    (c + (u * x as f32 + v * y as f32) / 1000.0, a, r as f32 / 1000.0)
}
