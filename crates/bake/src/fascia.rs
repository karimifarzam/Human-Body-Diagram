//! The sheet between skin and muscle.
//!
//! The source has fasciae as loose pieces with muscle poking through, and none for the face, the back or
//! the foot. Here one surface is laid over everything at once, the way a ball rolling over the muscles
//! would feel it: it keeps their relief, spans the grooves between them and roofs the hollows of armpit,
//! groin and knee. It is then cut into the fasciae it consists of.
use crate::steady::HashMap;
use crate::{
    Part, Skin,
    bvh::Bvh,
    classify::{mat, sys},
    geom, rig,
};
use glam::{Vec2, Vec3, Vec3A};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// Pieces of the source that this surface replaces
pub const REPLACED: [&str; 13] = [
    "Fascia lata", "Investing abdominal fascia", "Crural fascia", "Antebrachial fascia", "Superficial investing cervical fascia", "Brachial fascia", "Deltoid fascia",
    "Pectoral fascia", "Dorsal fascia of hand", "Popliteal fascia", "Superficial layer of temporal fascia", "Masseteric fascia", "Palmar aponeurosis",
];

/// How each fascia is called, where its group is found, and how dense it is: from a film that muscle
/// shines through to a white tendinous sheet
const SHEETS: [(&str, &str, f32); 39] = [
    ("Epicranial aponeurosis", "Fasciae of head", 0.80),
    ("Superficial layer of temporal fascia", "Fasciae of head", 0.85),
    ("Parotid fascia", "Fasciae of head", 0.55),
    ("Masseteric fascia", "Fasciae of head", 0.40),
    ("Superficial musculoaponeurotic system", "Fasciae of head", 0.30),
    ("Orbital septum", "Fasciae of head", 0.45),
    ("Superficial investing cervical fascia", "Cervical fasciae", 0.30),
    ("Fascia of trapezius muscle", "Fasciae of back", 0.22),
    ("Fascia of latissimus dorsi muscle", "Fasciae of back", 0.24),
    ("Posterior layer of thoracolumbar fascia", "Fasciae of back", 1.00),
    ("Infraspinatus fascia", "Fasciae of upper limb", 0.62),
    ("Pectoral fascia", "Fasciae of thorax", 0.18),
    ("Fascia of serratus anterior muscle", "Fasciae of thorax", 0.26),
    ("Axillary fascia", "Fasciae of upper limb", 0.42),
    ("Investing abdominal fascia", "Fasciae of abdomen", 0.32),
    ("Perineal fascia", "Pelvic fasciae", 0.45),
    ("Deltoid fascia", "Fasciae of upper limb", 0.20),
    ("Brachial fascia", "Fasciae of upper limb", 0.34),
    ("Antebrachial fascia", "Fasciae of upper limb", 0.46),
    ("Extensor retinaculum of wrist", "Fasciae of upper limb", 0.95),
    ("Flexor retinaculum of wrist", "Fasciae of upper limb", 0.95),
    ("Dorsal fascia of hand", "Fasciae of upper limb", 0.42),
    ("Palmar aponeurosis", "Fasciae of upper limb", 0.95),
    ("Thenar fascia", "Fasciae of upper limb", 0.30),
    ("Hypothenar fascia", "Fasciae of upper limb", 0.30),
    ("Digital fascia of hand", "Fasciae of upper limb", 0.55),
    ("Gluteal aponeurosis", "Fasciae of lower limb", 0.90),
    ("Gluteal fascia", "Fasciae of lower limb", 0.18),
    ("Fascia lata", "Fasciae of lower limb", 0.50),
    ("Iliotibial tract", "Fasciae of lower limb", 1.00),
    ("Popliteal fascia", "Fasciae of lower limb", 0.55),
    ("Crural fascia", "Fasciae of lower limb", 0.55),
    ("Superior extensor retinaculum of ankle", "Fasciae of lower limb", 0.95),
    ("Inferior extensor retinaculum of ankle", "Fasciae of lower limb", 0.95),
    ("Flexor retinaculum of ankle", "Fasciae of lower limb", 0.90),
    ("Dorsal fascia of foot", "Fasciae of lower limb", 0.45),
    ("Plantar aponeurosis", "Fasciae of lower limb", 1.00),
    ("Medial and lateral plantar fascia", "Fasciae of lower limb", 0.50),
    ("Digital fascia of foot", "Fasciae of lower limb", 0.55),
];

fn sheet(n: &str) -> usize {
    SHEETS.iter().position(|s| s.0 == n).unwrap_or_else(|| panic!("no sheet {n}"))
}

/// Zones of the bones that can move a sheet, see `classify::zone`. Arm and hand hang beside the trunk and
/// the hip, often closer to them than the bones below.
fn reach(name: &str) -> &'static [std::ops::RangeInclusive<i32>] {
    match name {
        "Deltoid fascia" => &[1..=2],
        "Axillary fascia" => &[0..=2],
        "Brachial fascia" => &[2..=3],
        "Antebrachial fascia" | "Extensor retinaculum of wrist" | "Flexor retinaculum of wrist" => &[2..=5],
        "Dorsal fascia of hand" | "Palmar aponeurosis" | "Thenar fascia" | "Hypothenar fascia" | "Digital fascia of hand" => &[3..=8],
        "Gluteal aponeurosis" | "Gluteal fascia" => &[10..=11],
        "Fascia lata" | "Iliotibial tract" | "Popliteal fascia" => &[10..=12],
        "Crural fascia" | "Superior extensor retinaculum of ankle" | "Inferior extensor retinaculum of ankle" | "Flexor retinaculum of ankle" => &[11..=13],
        "Dorsal fascia of foot" | "Plantar aponeurosis" | "Medial and lateral plantar fascia" | "Digital fascia of foot" => &[12..=15],
        "Perineal fascia" => &[10..=10],
        _ => &[0..=1, 10..=10],
    }
}

/// 1 around the shoulder and the hip, 0 a good way off
pub fn near_big_joint(p: Vec3, rg: &rig::Rig) -> f32 {
    let p = Vec3::new(p.x.abs(), p.y, p.z);
    [("humerus.l", 0.17), ("femur.l", 0.20)].iter().map(|(j, r)| step(*r, r * 0.55, p.distance(rg.joints[rg.idx[*j]].pivot.into()))).fold(0.0, f32::max)
}

/// The joint on the other side of the body
pub fn opposite(j: usize, rg: &rig::Rig) -> usize {
    let n = &rg.joints[j].name;
    let other = n.strip_suffix(".l").map(|b| format!("{b}.r")).or(n.strip_suffix(".r").map(|b| format!("{b}.l")));
    other.map_or(j, |n| rg.idx[&n])
}

/// On the midline both halves of the body meet: no limb may pull it to its side
pub fn centred(p: Vec3, w: Vec<(usize, f32)>, rg: &rig::Rig) -> Vec<(usize, f32)> {
    if p.x.abs() > 1e-6 {
        return w;
    }
    let mut m: BTreeMap<usize, f32> = BTreeMap::new();
    for (j, x) in w {
        if matches!(crate::classify::zone(&rg.joints[j].name).1, 0 | 1 | 10) {
            *m.entry(j).or_default() += x * 0.5;
            *m.entry(opposite(j, rg)).or_default() += x * 0.5;
        }
    }
    let sum: f32 = m.values().sum();
    if sum < 1e-3 { vec![(rg.idx["pelvis"], 1.0)] } else { m.into_iter().map(|(j, x)| (j, x / sum)).collect() }
}

/// Spread the hold of the bones over the surface, `rate` of the way to the mean of the neighbours each time
pub fn spread(adj: &geom::Adj, w: Vec<Vec<(usize, f32)>>, rate: &[f32], times: usize) -> Vec<Vec<(usize, f32)>> {
    let at: Vec<usize> = (0..w.len()).filter(|&i| rate[i] > 0.0).collect();
    let mut js: Vec<usize> = at.iter().flat_map(|&i| w[i].iter().chain(adj.of(i).iter().flat_map(|&k| &w[k as usize]))).map(|x| x.0).collect();
    js.sort_unstable();
    js.dedup();
    let n = js.len();
    let mut m = vec![0f32; w.len() * n];
    for (i, w) in w.iter().enumerate() {
        for (j, x) in w {
            if let Ok(c) = js.binary_search(j) {
                m[i * n + c] += x;
            }
        }
    }
    let mut next = vec![0f32; at.len() * n];
    for _ in 0..times {
        next.par_chunks_mut(n).zip(&at).for_each(|(o, &i)| {
            let nb = adj.of(i);
            let (own, k) = (&m[i * n..(i + 1) * n], rate[i] / nb.len().max(1) as f32);
            o.iter_mut().zip(own).for_each(|(o, x)| *o = x * (1.0 - rate[i]));
            for &b in nb {
                o.iter_mut().zip(&m[b as usize * n..]).for_each(|(o, x)| *o += x * k);
            }
        });
        next.chunks(n).zip(&at).for_each(|(o, &i)| m[i * n..(i + 1) * n].copy_from_slice(o));
    }
    let mut w = w;
    for &i in &at {
        w[i] = js.iter().zip(&m[i * n..]).filter(|x| *x.1 > 1e-4).map(|(j, x)| (*j, *x)).collect();
    }
    w
}

pub const EAR: [&str; 16] = [
    "auricle", "Antihelix", "Antitragus", "Auricular tubercle", "antihelix", "Eminentia", "Fossa antihelica", "Helix", "Intertragic", "Scapha", "Tragus", "Triangular fossa", "conchae", "concha",
    "Lobule", "auricular groove",
];
const FACE: [&str; 13] = [
    "Orbital region", "Nasal region", "Oral region", "Philtrum", "Angle of mouth", "Labial", "Tubercle of upper lip", "Mentolabial", "Nasolabial", "Infra-orbital", "Buccal", "Mental region", "Zygomatic",
];
const HAND: [&str; 14] = [
    "Palm", "Dorsum of", "region of wrist", "Radial foveola", "Sole", "Metatarsal region", "Hallucial", "arch of foot", "border of foot", "Heel", "region of ankle", "malleol", "Anterior region of ankle", "Posterior region of wrist",
];

/// A surface to look things up on
pub struct Shell {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub tri: Vec<[u32; 3]>,
    /// sum of the normals on both sides of an edge
    edge: HashMap<(u32, u32), Vec3>,
    bvh: Bvh,
}

/// The closest place on a surface: how far, on which triangle, and the shares of its corners
pub struct Near {
    pub d: f32,
    pub at: Vec3,
    pub tri: usize,
    pub w: [f32; 3],
}

/// The finished surface, for what runs on it
pub struct Sheet {
    /// in steps of 4 mm, with the bones that move it and the fascia each place belongs to
    pub coarse: Shell,
    pub bones: Vec<Vec<(usize, f32)>>,
    pub of: Vec<&'static str>,
    pub fine: Shell,
}

impl Shell {
    pub fn new(pos: Vec<Vec3>, tri: Vec<[u32; 3]>) -> Shell {
        let nrm = flat(&pos, geom::normals(&pos, &tri));
        let bvh = Bvh::new(tri.iter().map(|t| t.map(|i| pos[i as usize].into())).collect());
        let mut edge: HashMap<(u32, u32), Vec3> = HashMap::with_capacity_and_hasher(tri.len() * 3 / 2, Default::default());
        for t in &tri {
            let [a, b, c] = t.map(|i| pos[i as usize]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            for k in 0..3 {
                let (i, j) = (t[k], t[(k + 1) % 3]);
                *edge.entry((i.min(j), i.max(j))).or_default() += n;
            }
        }
        Shell { pos, nrm, tri, edge, bvh }
    }

    pub fn near(&self, p: Vec3, limit: f32) -> Option<Near> {
        let (d, at, k) = self.bvh.closest(p.into(), limit)?;
        let (at, tri) = (Vec3::from(at), k as usize);
        let [a, b, c] = self.tri[tri].map(|i| self.pos[i as usize]);
        let n = (b - a).cross(c - a);
        let k = n.length_squared().max(1e-20);
        let v = (c - b).cross(at - b).dot(n) / k;
        let w = (a - c).cross(at - c).dot(n) / k;
        Some(Near { d, at, tri, w: [v, w, 1.0 - v - w] })
    }

    /// Distance to the surface, negative on its inner side. In a sharp fold the nearest place is an edge or
    /// a corner, where only the normals of all faces around it tell the sides apart.
    fn signed(&self, p: Vec3) -> f32 {
        let q = self.near(p, 9.0).unwrap();
        let t = self.tri[q.tri];
        let on: Vec<usize> = (0..3).filter(|&k| q.w[k] > 1e-3).collect();
        let n = match on[..] {
            [k] => self.nrm[t[k] as usize],
            [a, b] => self.edge[&(t[a].min(t[b]), t[a].max(t[b]))],
            _ => {
                let [a, b, c] = t.map(|i| self.pos[i as usize]);
                (b - a).cross(c - a)
            }
        };
        if (p - q.at).dot(n) < 0.0 { -q.d } else { q.d }
    }
}

/// On the midline the two halves meet, so nothing there leans to one side
fn flat(pos: &[Vec3], nrm: Vec<Vec3>) -> Vec<Vec3> {
    pos.iter().zip(nrm).map(|(p, n)| if p.x == 0.0 { Vec3::new(0.0, n.y, n.z).normalize_or(Vec3::Z) } else { n }).collect()
}

/// Everything that passes `f`, folded onto the left half of the body, and the part each triangle came from
pub fn fold(parts: &[Part], f: impl Fn(&Part) -> bool) -> (Vec<[Vec3A; 3]>, Vec<(u32, u32)>) {
    let (mut tri, mut own) = (vec![], vec![]);
    for (i, p) in parts.iter().enumerate().filter(|x| f(x.1)) {
        for (k, t) in p.tri.iter().enumerate() {
            let q = t.map(|k| p.pos[k as usize]);
            for s in [1.0, -1.0] {
                if q.iter().any(|v| v.x * s > 0.0) {
                    tri.push(q.map(|v| Vec3A::new(v.x * s, v.y, v.z)));
                    own.push((i as u32, k as u32));
                }
            }
        }
    }
    (tri, own)
}

/// Where `f` changes sign over the left half of the body, as a mesh. `f` is positive outside and grows no
/// faster than `slope` times the way. Pockets that cannot be reached from outside are closed.
fn surface(h: f32, slope: f32, f: impl Fn(Vec3) -> f32 + Sync) -> Shell {
    const B: usize = 8;
    // The midline runs half way between the first two columns, so the halves meet exactly
    let lo = Vec3::new(-0.5 * h, -0.02, -0.17);
    let nb = [0.39, 1.80, 0.38].map(|e: f32| (e / h / B as f32).ceil() as usize);
    let n = nb.map(|b| b * B);
    let place = |c: [usize; 3]| lo + Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) * h;
    let ix = |c: [usize; 3]| (((c[1] / B * nb[2] + c[2] / B) * nb[0] + c[0] / B) << 9) | ((c[1] % B) << 6) | ((c[2] % B) << 3) | (c[0] % B);
    let un = |i: usize| {
        let b = i >> 9;
        [b % nb[0] * B + (i & 7), b / nb[0] / nb[2] * B + ((i >> 6) & 7), b / nb[0] % nb[2] * B + ((i >> 3) & 7)]
    };
    let mut v = vec![0f32; nb[0] * nb[1] * nb[2] << 9];
    let at = |c: [usize; 3]| f(place(c) * Vec3::new(if c[0] == 0 { -1.0 } else { 1.0 }, 1.0, 1.0));
    v.par_chunks_mut(512).enumerate().for_each(|(b, v)| {
        let o = un(b << 9);
        let mut st = vec![([0usize; 3], B)];
        while let Some((c, s)) = st.pop() {
            let half = (s - 1) as f32 * 0.5;
            let g = [o[0] + c[0], o[1] + c[1], o[2] + c[2]];
            let m = f(place(g) + Vec3::splat(half * h));
            let far = m.abs() > slope * h * (half * 1.7321 + 1.0);
            for x in (0..s * s * s).filter(|_| far || s == 2) {
                let d = [x % s, x / s / s, x / s % s];
                let k = ((c[1] + d[1]) << 6) | ((c[2] + d[2]) << 3) | (c[0] + d[0]);
                v[k] = if far { m } else { at([g[0] + d[0], g[1] + d[1], g[2] + d[2]]) };
            }
            if !far && s > 2 {
                let e = s / 2;
                st.extend((0..8).map(|x| ([c[0] + (x & 1) * e, c[1] + (x >> 1 & 1) * e, c[2] + (x >> 2) * e], e)));
            }
        }
    });
    let mut open = vec![false; v.len()];
    let first = ix([n[0] - 1, n[1] - 1, n[2] - 1]);
    open[first] = true;
    let mut st = vec![first as u32];
    while let Some(i) = st.pop() {
        let c = un(i as usize);
        for a in 0..3 {
            for (d, ok) in [(1isize, c[a] + 1 < n[a]), (-1, c[a] > 0)] {
                if ok {
                    let mut e = c;
                    e[a] = (e[a] as isize + d) as usize;
                    let j = ix(e);
                    if !open[j] && v[j] > 0.0 {
                        open[j] = true;
                        st.push(j as u32);
                    }
                }
            }
        }
    }
    let inside = |c: [usize; 3]| !open[ix(c)];
    let by = |c: [usize; 3], x: usize| [c[0] + (x & 1), c[1] + (x >> 1 & 1), c[2] + (x >> 2)];
    // One vertex in every cell that the surface passes through
    let found: Vec<(u64, Vec3)> = (0..n[1] - 1)
        .into_par_iter()
        .flat_map_iter(|y| {
            let mut out = vec![];
            for z in 0..n[2] - 1 {
                for x in 0..n[0] - 1 {
                    let c = [x, y, z];
                    let s: u32 = (0..8).map(|k| (inside(by(c, k)) as u32) << k).sum();
                    if s == 0 || s == 255 {
                        continue;
                    }
                    let (mut sum, mut cnt) = (Vec3::ZERO, 0.0);
                    for a in 0..8usize {
                        for e in [1, 2, 4] {
                            let b = a | e;
                            if a & e == 0 && (s >> a & 1) != (s >> b & 1) {
                                let (va, vb) = (v[ix(by(c, a))], v[ix(by(c, b))]);
                                let t = if va * vb < 0.0 { va / (va - vb) } else { 0.5 };
                                sum += place(by(c, a)).lerp(place(by(c, b)), t);
                                cnt += 1.0;
                            }
                        }
                    }
                    let mut p = sum / cnt;
                    if x == 0 {
                        p.x = 0.0;
                    }
                    out.push((((y * n[2] + z) * n[0] + x) as u64, p));
                }
            }
            out
        })
        .collect();
    let of: HashMap<u64, u32> = found.iter().enumerate().map(|(i, c)| (c.0, i as u32)).collect();
    let mut pos: Vec<Vec3> = found.iter().map(|c| c.1).collect();
    let mut tri = vec![];
    for &(key, _) in &found {
        let k = key as usize;
        let c = [k % n[0], k / n[0] / n[2], k / n[0] % n[2]];
        for a in 0..3 {
            let (b, d) = ([2, 0, 1][a], [1, 2, 0][a]);
            let mut e = c;
            e[a] += 1;
            if c[b] == 0 || c[d] == 0 || inside(c) == inside(e) {
                continue;
            }
            let cell = |ub: usize, ud: usize| {
                let mut q = c;
                q[b] -= ub;
                q[d] -= ud;
                of[&(((q[1] * n[2] + q[2]) * n[0] + q[0]) as u64)]
            };
            let mut q = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
            if inside(c) {
                q.reverse();
            }
            let l = |i: usize, j: usize| pos[q[i] as usize].distance_squared(pos[q[j] as usize]);
            let r = (l(1, 3) < l(0, 2)) as usize;
            tri.push([q[r], q[r + 1], q[(r + 2) % 4]]);
            tri.push([q[r], q[(r + 2) % 4], q[(r + 3) % 4]]);
        }
    }
    // Crumbs beside the main sheet go
    let (id, k) = geom::components(&geom::Adj::new(pos.len(), &tri));
    let mut size = vec![0u32; k];
    id.iter().for_each(|&c| size[c as usize] += 1);
    let big = (0..k).max_by_key(|&c| size[c]).unwrap() as u32;
    tri.retain(|t| id[t[0] as usize] == big);
    pack(&mut pos, &mut tri);
    Shell::new(pos, tri)
}

/// Drop vertices that no triangle uses
fn pack(pos: &mut Vec<Vec3>, tri: &mut [[u32; 3]]) {
    let mut to = vec![u32::MAX; pos.len()];
    let mut out = vec![];
    for t in tri.iter_mut() {
        for i in t {
            let k = *i as usize;
            if to[k] == u32::MAX {
                to[k] = out.len() as u32;
                out.push(pos[k]);
            }
            *i = to[k];
        }
    }
    *pos = out;
}

/// Minimum and maximum without a crease
pub fn least(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
fn most(a: f32, b: f32, k: f32) -> f32 {
    -least(-a, -b, k)
}

pub fn step(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Values that change slowly over the body, kept on a coarse grid
struct Slow<const K: usize> {
    v: Vec<[f32; K]>,
}

impl<const K: usize> Slow<K> {
    const H: f32 = 0.008;
    const N: [usize; 3] = [50, 230, 50];
    const LO: Vec3 = Vec3::new(-0.008, -0.03, -0.18);

    fn new(f: impl Fn(Vec3) -> [f32; K] + Sync) -> Self {
        let n = Self::N;
        Slow { v: (0..n[0] * n[1] * n[2]).into_par_iter().map(|i| f(Self::LO + Vec3::new((i % n[0]) as f32, (i / n[0] / n[2]) as f32, (i / n[0] % n[2]) as f32) * Self::H)).collect() }
    }

    fn at(&self, p: Vec3) -> [f32; K] {
        let n = Self::N;
        let q = (p - Self::LO) / Self::H;
        let c: [usize; 3] = std::array::from_fn(|a| (q[a].max(0.0) as usize).min(n[a] - 2));
        let f: [f32; 3] = std::array::from_fn(|a| (q[a] - c[a] as f32).clamp(0.0, 1.0));
        let mut out = [0f32; K];
        for x in 0..8 {
            let b = [x & 1, x >> 1 & 1, x >> 2];
            let w: f32 = (0..3).map(|a| if b[a] == 1 { f[a] } else { 1.0 - f[a] }).product();
            let s = &self.v[((c[1] + b[1]) * n[2] + c[2] + b[2]) * n[0] + c[0] + b[0]];
            (0..K).for_each(|k| out[k] += s[k] * w);
        }
        out
    }
}

pub fn build(parts: &mut Vec<Part>, rg: &rig::Rig, jb: &[Bvh]) -> Sheet {
    let has = |n: &str, l: &[&str]| l.iter().any(|w| n.contains(w));
    // ---- What the sheet lies on, and the skin it lies under ----
    let firm = |p: &Part| {
        !p.tri.is_empty()
            && match crate::SYS[p.sys] {
                "muscle" | "bone" => true,
                "joint" => p.mat != mat::BURSA,
                "deep" => p.name == "Palmar aponeurosis",
                "organ" => has(&p.name, &["Parotid gland", "Submandibular gland"]),
                "brain" => p.name == "Sclera" || p.name == "Cornea",
                _ => false,
            }
    };
    let (tri, own) = fold(parts, firm);
    let under = Bvh::new(tri);
    let flesh = Bvh::new(fold(parts, |p| firm(p) && crate::SYS[p.sys] != "brain").0);
    // The white of the eye and the clear cap in front of it, as two balls
    let eye = {
        let span = |n: &str| parts.iter().find(|p| p.name == n && p.side == "l").unwrap().pos.iter().fold((Vec3::MAX, Vec3::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
        let ((l, h), (cl, ch)) = (span("Sclera"), span("Cornea"));
        let c = (cl + ch) * 0.5;
        [((l + h) * 0.5, (h.x - l.x).max(h.y - l.y) * 0.5), (Vec3::new(c.x, c.y, ch.z - 0.0078), 0.0078)]
    };
    let lid = |p: Vec3| eye.iter().map(|e| p.distance(e.0) - e.1).fold(f32::MAX, f32::min);
    let mut region = vec![];
    let skin = {
        let (mut pos, mut tri) = (vec![], vec![]);
        for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.sys == sys("skin") && !has(&p.name, &EAR) && !has(&p.name, &["Hairs", "lashes", "Urogenital", "Nail plate"])) {
            tri.extend(p.tri.iter().map(|t| t.map(|k| k + pos.len() as u32)));
            pos.extend(&p.pos);
            region.resize(tri.len(), i);
        }
        // Regions meet in the same places; there the surface has to be one
        let mut of: HashMap<[i32; 3], u32> = HashMap::default();
        let id: Vec<u32> = pos.iter().enumerate().map(|(i, p): (usize, &Vec3)| *of.entry(p.to_array().map(|x| (x * 1e5).round() as i32)).or_insert(i as u32)).collect();
        tri.iter_mut().flatten().for_each(|i| *i = id[*i as usize]);
        Shell::new(pos, tri)
    };
    let some = |f: &dyn Fn(&str) -> bool| Bvh::new(fold(parts, |p| p.sys == sys("skin") && f(&p.name)).0);
    // Below the armpit the skin of the arm lies on that of the chest. The sheets do not join there: this is
    // positive in the gap between them, widened by `gap` on both sides
    let sides = [true, false].map(|arm| {
        let near = |t: &usize| {
            let p = skin.pos[skin.tri[*t][0] as usize];
            p.x > 0.10 && (1.08..1.38).contains(&p.y) && has(&parts[region[*t]].name, &["Anterior region of arm", "Posterior region of arm", "Medial bicipital groove"]) == arm
        };
        let c: Vec<[Vec3A; 3]> = (0..skin.tri.len()).filter(near).map(|t| skin.tri[t].map(|i| skin.pos[i as usize].into())).collect();
        let n: Vec<Vec3A> = c.iter().map(|c| (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero()).collect();
        (Bvh::new(c), n)
    });
    let parting = |p: Vec3, gap: f32| -> f32 {
        let p = Vec3A::from(p);
        let to = |(b, n): &(Bvh, Vec<Vec3A>)| b.closest(p, 0.014).map(|h| (h.0, (p - h.1).dot(n[h.2 as usize]), n[h.2 as usize]));
        match (to(&sides[0]), to(&sides[1])) {
            (Some(a), Some(b)) if a.2.dot(b.2) < -0.3 => {
                let between = a.1 > a.0 * 0.7 && b.1 > b.0 * 0.7;
                if between { gap + a.0.min(b.0) } else { gap - a.0.min(b.0) }
            }
            _ => -1.0,
        }
    };
    let digits = some(&|n| n.contains("digits of") || n.starts_with("Nail plate") || n.starts_with("Perionyx"));
    let face = some(&|n| has(n, &FACE));
    let hand = some(&|n| has(n, &HAND) || n.contains("digits of"));
    let ear = some(&|n| has(n, &EAR));
    let lips = some(&|n| has(n, &["Oral region", "Labial", "Tubercle of upper lip", "Angle of mouth"]));
    // Radius of the ball, how deep under the skin the sheet may lie at most, and where no roof is wanted
    let hide = {
        // The skin once more, closed over its openings and the crease of the armpit, where it folds onto itself
        let all = fold(parts, |p| p.sys == sys("skin") && !has(&p.name, &["Hairs", "lashes"]) || p.sys == sys("brain") && (p.name == "Sclera" || p.name == "Cornea")).0;
        let all = Bvh::new(all);
        surface(0.0025, 1.1, |p| all.distance(p.into(), 0.08) - HIDE)
    };
    assert!(hide.signed(Vec3::new(0.05, 1.1, 0.0)) < -0.03, "the skin has a hole");
    let tune = Slow::new(|p| {
        let d = |b: &Bvh, a: f32, z: f32| step(z, a, b.distance(p.into(), z));
        let (f, c, m) = (d(&digits, 0.004, 0.026), d(&face, 0.004, 0.040), d(&hand, 0.004, 0.060));
        // The thighs come close without being joined
        let apart = step(0.835, 0.800, p.y) * step(0.045, 0.015, p.x);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let (l, e) = (d(&lips, 0.003, 0.012), d(&ear, 0.010, 0.030));
        let r = mix(mix(mix(mix(mix(mix(0.0115, 0.0070, m), 0.0050, c), 0.0080, l), 0.0150, e), 0.0040, f), 0.0040, apart);
        let deep = mix(mix(mix(mix(0.060, 0.0075, m), 0.0032, c), 0.0021, l), 0.0019, f);
        [r, deep, apart]
    });
    const FINE: f32 = 0.0015;
    const SKIN: f32 = 0.0009;
    const HIDE: f32 = 0.0033;
    const LIFT: f32 = 0.0008;
    const SNUG: f32 = 0.0026;
    const TENT: f32 = 0.026;
    let ball = surface(0.0025, 1.4, |p| under.distance(p.into(), 0.08) - tune.at(p)[0]);
    let snug = surface(FINE, 1.1, |p| flesh.distance(p.into(), 0.08) - SNUG);
    let tent = surface(0.004, 1.1, |p| under.distance(p.into(), 0.10) - TENT);
    // How far outside the skin a place is. Near by its own faces tell, further off only the closed one is sure
    let depth = |p: Vec3| {
        let s = skin.signed(p);
        let pit = p.distance(Vec3::new(0.165, p.y.clamp(1.18, 1.31), -0.02)) < 0.06;
        if pit { hide.signed(p) + HIDE } else if s.abs() > 0.006 { s.abs().copysign(hide.signed(p) + HIDE) } else { s }
    };
    let sheet_at = |p: Vec3| {
        let [r, deep, apart] = tune.at(p);
        let s = depth(p);
        let a = (r - LIFT) + ball.signed(p);
        // The roof of a hollow hangs a little between the muscles that hold it
        let sacrum = step(0.075, 0.045, p.x) * step(0.845, 0.875, p.y) * step(1.05, 0.99, p.y) * step(-0.02, -0.05, p.z);
        let hull = (TENT - LIFT) + tent.signed(p);
        let b = most(hull + 0.0026 - 0.0020 * sacrum + apart * 0.05, s + 0.0070, 0.004);
        let v = least(least(a, b, 0.004), most(s + deep, hull - 0.0030, 0.002), 0.003);
        let v = most(v, s + SKIN, 0.0015);
        // However close to the skin a muscle comes, the sheet covers it
        let v = v.min((SNUG - LIFT * 0.6) + snug.signed(p));
        // The floor of the pelvis, from the pubis over the anal sphincter to the coccyx
        let floor = if p.z < -0.049 { 0.796 - (p.z + 0.049) * 1.7 } else { 0.796 + (p.z + 0.049) * 0.45 + (p.z - 0.045).max(0.0) * 2.5 };
        let edge = (p.x - 0.040).max(p.y - 0.862).max(p.z - 0.044).max(-0.079 - p.z);
        let v = least(v, most(floor - p.y, edge, 0.004), 0.010);
        // Lids close around the eyeball
        eye.iter().fold(v, |v, e| v.max(e.1 + 0.0005 - p.distance(e.0)))
    };
    let parted = |p: Vec3, gap: f32| if p.x > 0.09 && p.y > 1.08 { sheet_at(p).max(parting(p, gap)) } else { sheet_at(p) };
    let coarse = surface(0.004, 1.9, |p| parted(p, 0.0045));
    let mut fine = surface(FINE, 1.9, |p| parted(p, 0.0014));

    // ---- Smooth, and lift it off whatever would still show through ----
    let adj = geom::Adj::new(fine.pos.len(), &fine.tri);
    let rim = fine.pos.par_iter().map(|p| lid(*p) < 0.002).collect::<Vec<_>>();
    for _ in 0..6 {
        for k in [0.55, -0.57, 0.55, -0.57] {
            let old = fine.pos.clone();
            fine.pos.par_iter_mut().enumerate().for_each(|(i, p)| {
                let nb = adj.of(i);
                if !nb.is_empty() && !rim[i] {
                    let m = nb.iter().map(|&j| old[j as usize]).sum::<Vec3>() / nb.len() as f32;
                    let d = (m - *p) * k;
                    *p += if old[i].x == 0.0 { Vec3::new(0.0, d.y, d.z) } else { d };
                }
            });
        }
        let nrm = flat(&fine.pos, geom::normals(&fine.pos, &fine.tri));
        fine.pos.par_iter_mut().zip(&nrm).for_each(|(p, n)| {
            let Some((d, c, _)) = flesh.closest((*p).into(), LIFT) else { return };
            let away = *p - Vec3::from(c);
            let side = away.dot(*n);
            let want = LIFT * 0.62;
            // Below the muscle or too close to it
            let q = if side < 0.0 { Vec3::from(c) + *n * want } else if d < want { *p + *n * (want - d) } else { *p };
            *p = if p.x == 0.0 { Vec3::new(0.0, q.y, q.z) } else { Vec3::new(q.x.max(1e-5), q.y, q.z) };
        });
    }
    fine.tri.retain(|t| lid(t.iter().map(|&i| fine.pos[i as usize]).sum::<Vec3>() / 3.0) > 0.0011);
    pack(&mut fine.pos, &mut fine.tri);
    let fine = Shell::new(std::mem::take(&mut fine.pos), std::mem::take(&mut fine.tri));

    // ---- Which fascia is where: from the source's own pieces, the muscle below and the skin above ----
    let pieces: Vec<(&str, Bvh)> = REPLACED
        .iter()
        .copied()
        .chain(["Iliotibial tract", "Posterior layer of thoracolumbar fascia", "Plantar aponeurosis", "Extensor retinaculum of wrist", "Flexor retinaculum of wrist"])
        .chain(["Superior extensor retinaculum of ankle", "Inferior extensor retinaculum of ankle", "Flexor retinaculum of ankle", "Parotid gland", "Masseter"])
        .map(|n| (n, Bvh::new(fold(parts, |p| if n == "Masseter" { p.name.contains("masseter") } else { p.name == n }).0)))
        .collect();
    let belly = Bvh::new(fold(parts, |p| p.mat == mat::MUSCLE && p.sys == sys("muscle")).0);
    let belly_of: Vec<u32> = fold(parts, |p| p.mat == mat::MUSCLE && p.sys == sys("muscle")).1.iter().map(|o| o.0).collect();
    let cadj = geom::Adj::new(coarse.pos.len(), &coarse.tri);
    let first: Vec<usize> = (0..coarse.pos.len())
        .into_par_iter()
        .map(|i| {
            let (p, n) = (coarse.pos[i], coarse.nrm[i]);
            let above = &parts[region[skin.near(p, 9.0).unwrap().tri]].name;
            let m = belly.closest(p.into(), 0.2).map_or("", |h| parts[belly_of[h.2 as usize] as usize].name.as_str());
            let d = |w: &str| pieces.iter().find(|x| x.0 == w).unwrap_or_else(|| panic!("no piece {w}")).1.distance(p.into(), 0.2);
            let roof = under.distance(p.into(), 0.05);
            sheet(name(above, m, p, n, roof, &d, eye[0].0))
        })
        .collect();
    let first = whole(first, &cadj);
    // Rounded borders: every vertex takes the average of its surroundings
    let k = SHEETS.len();
    let mut score = vec![0f32; first.len() * k];
    first.iter().enumerate().for_each(|(i, &l)| score[i * k + l] = 1.0);
    for _ in 0..7 {
        let old = score.clone();
        score.par_chunks_mut(k).enumerate().for_each(|(i, s)| {
            let nb = cadj.of(i);
            for c in 0..k {
                let m = nb.iter().map(|&j| old[j as usize * k + c]).sum::<f32>() / nb.len().max(1) as f32;
                s[c] = 0.4 * old[i * k + c] + 0.6 * m;
            }
        });
    }

    // ---- What moves it, and the course of its fibres ----
    let best = |m: &[f32]| (0..k).max_by(|&a, &b| m[a].total_cmp(&m[b])).unwrap();
    let of: Vec<&'static str> = score.chunks(k).map(|m| SHEETS[best(m)].0).collect();
    let bones: Vec<Vec<(usize, f32)>> = coarse.pos.par_iter().zip(&of).map(|(q, n)| crate::idw(&crate::auto(*q, reach(n), rg, jb), 3.0)).collect();
    let bones = crate::even(&coarse.pos, &coarse.tri, &bones, 6);
    let bones: Vec<_> = coarse.pos.iter().zip(bones).map(|(p, w)| centred(*p, w, rg)).collect();
    // Over the shoulder and the hip the change from trunk to limb takes a hand's breadth
    let rate: Vec<f32> = coarse.pos.iter().map(|p| if p.x == 0.0 { 0.0 } else { 0.8 * near_big_joint(*p, rg) }).collect();
    let bones = spread(&cadj, bones, &rate, 150);
    let course = geom::stream(&coarse.pos, &coarse.tri, &cadj, &springs(parts, &coarse));

    // ---- Carry it all over to the fine surface ----
    let nv = fine.pos.len();
    let on: Vec<Near> = fine.pos.par_iter().map(|p| coarse.near(*p, 9.0).unwrap()).collect();
    let corner = |i: usize| coarse.tri[on[i].tri].map(|v| v as usize);
    let marks: Vec<Vec<f32>> = (0..nv).into_par_iter().map(|i| (0..k).map(|c| (0..3).map(|a| score[corner(i)[a] * k + c] * on[i].w[a]).sum()).collect()).collect();
    let skins: Vec<Skin> = (0..nv)
        .into_par_iter()
        .map(|i| {
            let mut m: BTreeMap<usize, f32> = BTreeMap::new();
            for a in 0..3 {
                for &(j, w) in &bones[corner(i)[a]] {
                    *m.entry(j).or_default() += w * on[i].w[a];
                }
            }
            crate::few(m.into_iter().collect(), rg)
        })
        .collect();
    let uv: Vec<Vec2> = (0..nv).map(|i| (0..3).map(|a| course[on[i].tri][a] * on[i].w[a]).sum()).collect();
    // What shines through: flesh, unless tendon, bone or fat lies in between
    let adj = geom::Adj::new(nv, &fine.tri);
    let mut red: Vec<f32> = (0..nv)
        .into_par_iter()
        .map(|i| {
            let (p, n) = (fine.pos[i], fine.nrm[i]);
            let Some(h) = under.nearest((p + n * 0.0002).into(), (-n).into(), 0.012) else { return 0.0 };
            let (part, t) = own[h.tri as usize];
            let q = &parts[part as usize];
            if q.mat != mat::MUSCLE {
                return 0.0;
            }
            let flesh = 1.0 - q.tri[t as usize].iter().map(|&k| q.mask[k as usize]).sum::<f32>() / 3.0;
            flesh * step(0.0052, 0.0014, h.t)
        })
        .collect();
    geom::smooth(&mut red, &adj, 3);
    let mut dense: Vec<f32> = marks.par_iter().map(|m| m.iter().zip(&SHEETS).map(|(w, s)| w * s.2).sum::<f32>()).collect();
    geom::smooth(&mut dense, &adj, 2);

    // ---- Cut along the borders ----
    let mut out: Vec<Cut> = (0..k).map(|_| Cut::default()).collect();
    let label: Vec<usize> = marks.par_iter().map(|m| best(m)).collect();
    let src = Source { shell: &fine, uv: &uv, red: &red, dense: &dense, skins: &skins };
    for t in &fine.tri {
        let l = t.map(|i| label[i as usize]);
        // Across the texture's own seam its coordinate jumps by a whole number
        let u0 = uv[t[0] as usize].x;
        let turn: [i32; 3] = std::array::from_fn(|c| (u0 - uv[t[c] as usize].x).round() as i32);
        let at: [Mix; 3] = std::array::from_fn(|c| Mix::one(t[c], turn[c]));
        if l[0] == l[1] && l[1] == l[2] {
            out[l[0]].add(&src, &at);
            continue;
        }
        // Where two of them weigh the same along an edge
        let mid = |a: usize, b: usize| {
            let (a, b) = if t[a] < t[b] { (a, b) } else { (b, a) };
            let (ma, mb) = (&marks[t[a] as usize], &marks[t[b] as usize]);
            let (x, y) = (ma[l[a]] - ma[l[b]], ma[l[a]] - ma[l[b]] - mb[l[a]] + mb[l[b]]);
            let f = (x / y.max(1e-6)).clamp(0.04, 0.96);
            Mix::two(at[a], at[b], f)
        };
        if l[0] != l[1] && l[1] != l[2] && l[0] != l[2] {
            let (m01, m12, m20) = (mid(0, 1), mid(1, 2), mid(2, 0));
            let c = Mix::three(at);
            for (a, x, y) in [(0, m01, m20), (1, m12, m01), (2, m20, m12)] {
                out[l[a]].add(&src, &[at[a], x, c]);
                out[l[a]].add(&src, &[at[a], c, y]);
            }
            continue;
        }
        let a = if l[1] == l[2] { 0 } else if l[0] == l[2] { 1 } else { 2 };
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        let (x, y) = (mid(a, b), mid(c, a));
        out[l[a]].add(&src, &[at[a], x, y]);
        out[l[b]].add(&src, &[x, at[b], at[c]]);
        out[l[b]].add(&src, &[x, at[c], y]);
    }
    for (c, s) in out.into_iter().zip(&SHEETS) {
        assert!(!c.tri.is_empty(), "{} is nowhere", s.0);
        // The packed coordinate starts near zero. Whole steps keep the weave in phase with the neighbours
        let uv: Vec<Vec2> = c.uv.iter().map(|u| *u * Vec2::new(1.0, ALONG)).collect();
        let (low, high) = uv.iter().fold((Vec2::MAX, Vec2::MIN), |a, b| (a.0.min(*b), a.1.max(*b)));
        let low = low.floor();
        assert!((high - low).max_element() < 63.0, "{}: {}", s.0, high - low);
        parts.push(Part {
            name: s.0.into(),
            side: "l".into(),
            path: vec![s.1.into(), "Fasciae".into(), "Muscular system".into()],
            sys: sys("fascia"),
            mat: mat::FILM,
            mirrored: true,
            uv: uv.iter().map(|u| *u - low).collect(),
            pos: c.pos,
            tri: c.tri,
            nrm: c.nrm,
            mask: c.red,
            dense: c.dense,
            skin: c.skin,
            ..Default::default()
        });
    }
    Sheet { coarse, bones, of, fine }
}

impl Sheet {
    /// The joints that carry what lies on the sheet at this place, or over it on the side that `n` faces
    pub fn carry(&self, p: Vec3, n: Vec3, rg: &rig::Rig) -> Option<Skin> {
        let m = Vec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
        let (p, n) = (p * m, n * m);
        // Where two folds of skin lie on each other, the closest sheet can be that of the other fold
        let q = [0.0, 0.004, 0.009, 0.016]
            .iter()
            .filter_map(|d| self.coarse.near(p - n * *d, 0.08).map(|q| (d + q.d, q)))
            .filter(|(_, q)| (0..3).map(|a| self.coarse.nrm[self.coarse.tri[q.tri][a] as usize] * q.w[a]).sum::<Vec3>().dot(n) > 0.1 || n == Vec3::ZERO)
            .min_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        let mut w: BTreeMap<usize, f32> = BTreeMap::new();
        for a in 0..3 {
            for &(j, x) in &self.bones[self.coarse.tri[q.tri][a] as usize] {
                let j = if m.x < 0.0 { opposite(j, rg) } else { j };
                *w.entry(j).or_default() += x * q.w[a].max(0.0);
            }
        }
        Some(crate::few(w.into_iter().collect(), rg))
    }

    /// How far outside the sheet a place is
    pub fn over(&self, p: Vec3) -> f32 {
        self.fine.signed(Vec3::new(p.x.abs(), p.y, p.z))
    }
}

/// The way along the fibres is counted in fours, or a leg would not fit the packed range
const ALONG: f32 = 0.25;

/// A place on the fine surface as shares of up to three vertices, each with its turn of the texture
#[derive(Clone, Copy)]
struct Mix {
    v: [u32; 3],
    w: [f32; 3],
    turn: [i32; 3],
}

impl Mix {
    fn one(v: u32, turn: i32) -> Mix {
        Mix { v: [v; 3], w: [1.0, 0.0, 0.0], turn: [turn; 3] }
    }
    fn two(a: Mix, b: Mix, f: f32) -> Mix {
        Mix { v: [a.v[0], b.v[0], b.v[0]], w: [1.0 - f, f, 0.0], turn: [a.turn[0], b.turn[0], b.turn[0]] }
    }
    fn three(a: [Mix; 3]) -> Mix {
        Mix { v: a.map(|m| m.v[0]), w: [1.0 / 3.0; 3], turn: a.map(|m| m.turn[0]) }
    }
}

struct Source<'a> {
    shell: &'a Shell,
    uv: &'a [Vec2],
    red: &'a [f32],
    dense: &'a [f32],
    skins: &'a [Skin],
}

/// One fascia, cut out of the surface
#[derive(Default)]
struct Cut {
    pos: Vec<Vec3>,
    nrm: Vec<Vec3>,
    uv: Vec<Vec2>,
    red: Vec<f32>,
    dense: Vec<f32>,
    skin: Vec<Skin>,
    tri: Vec<[u32; 3]>,
    ids: HashMap<([u32; 3], i32), u32>,
}

impl Cut {
    fn add(&mut self, s: &Source, t: &[Mix; 3]) {
        let t = t.map(|m| {
            // The same place reached from another triangle must become the same vertex
            let mut key = m.v;
            key.sort_unstable();
            let u: Vec2 = (0..3).map(|k| (s.uv[m.v[k] as usize] + Vec2::new(m.turn[k] as f32, 0.0)) * m.w[k]).sum();
            *self.ids.entry((key, (u.x * 4.0).round() as i32)).or_insert_with(|| {
                let sum = |v: &[f32]| (0..3).map(|k| v[m.v[k] as usize] * m.w[k]).sum::<f32>();
                self.pos.push((0..3).map(|k| s.shell.pos[m.v[k] as usize] * m.w[k]).sum());
                self.nrm.push((0..3).map(|k| s.shell.nrm[m.v[k] as usize] * m.w[k]).sum::<Vec3>().normalize_or(Vec3::Y));
                self.uv.push(u);
                self.red.push(sum(s.red));
                self.dense.push(sum(s.dense));
                let mut w: BTreeMap<usize, f32> = BTreeMap::new();
                for k in 0..3 {
                    let q = &s.skins[m.v[k] as usize];
                    (0..4).for_each(|c| *w.entry(q.j[c] as usize).or_default() += q.w[c] * m.w[k]);
                }
                self.skin.push(if m.w[0] == 1.0 { s.skins[m.v[0] as usize] } else { crate::top4(w.into_iter().collect()) });
                self.pos.len() as u32 - 1
            })
        });
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            self.tri.push(t);
        }
    }
}

/// Every fascia is one piece: stray patches go to whatever surrounds them
fn whole(mut of: Vec<usize>, adj: &geom::Adj) -> Vec<usize> {
    let mut id = vec![usize::MAX; of.len()];
    let mut piece: Vec<Vec<usize>> = vec![];
    for i in 0..of.len() {
        if id[i] == usize::MAX {
            let mut all = vec![i];
            id[i] = piece.len();
            let mut k = 0;
            while k < all.len() {
                for &j in adj.of(all[k]) {
                    if id[j as usize] == usize::MAX && of[j as usize] == of[i] {
                        id[j as usize] = piece.len();
                        all.push(j as usize);
                    }
                }
                k += 1;
            }
            piece.push(all);
        }
    }
    let mut best = vec![0; SHEETS.len()];
    piece.iter().for_each(|p| best[of[p[0]]] = best[of[p[0]]].max(p.len()));
    // Only fingers and toes come one by one
    let least = |l: usize| if SHEETS[l].0.starts_with("Digital") { best[l] / 9 } else { best[l] };
    let mut stray: Vec<usize> = piece.iter().filter(|p| p.len() < least(of[p[0]])).flatten().copied().collect();
    let mut loose = vec![false; of.len()];
    stray.iter().for_each(|&i| loose[i] = true);
    while !stray.is_empty() {
        let next: Vec<(usize, usize)> = stray.iter().filter_map(|&i| adj.of(i).iter().find(|&&j| !loose[j as usize]).map(|&j| (i, of[j as usize]))).collect();
        if next.is_empty() {
            break;
        }
        for (i, l) in next {
            of[i] = l;
            loose[i] = false;
        }
        stray.retain(|&i| loose[i]);
    }
    of
}

/// Fibres run from the tips of the toes up the leg and trunk, out along the arms to the fingertips and over
/// the top of the head. How many repeats of the texture spring from or end at each vertex.
fn springs(parts: &[Part], s: &Shell) -> Vec<f32> {
    let mut b = vec![0f32; s.pos.len()];
    let middle = |n: &str| {
        let p = parts.iter().find(|p| p.name == n && p.side != "r").unwrap_or_else(|| panic!("no {n}"));
        p.pos.iter().sum::<Vec3>() / p.pos.len() as f32
    };
    let mut sum = 0.0;
    for (limb, from, share) in [("hand", "Capitate bone", [4.0, 3.0, 3.0, 3.0, 3.0]), ("foot", "Talus", [-5.0, -4.0, -4.0, -4.0, -4.0])] {
        let c = middle(from);
        for (k, w) in ["first", "second", "third", "fourth", "fifth"].iter().zip(share) {
            let p = parts.iter().find(|p| p.name == format!("Distal phalanx of {k} finger of {limb}") && p.side == "l").unwrap();
            let tip = p.pos.iter().copied().max_by(|x, y| x.distance(c).total_cmp(&y.distance(c))).unwrap();
            let tip = tip + (tip - c).normalize() * 0.02;
            let i = (0..s.pos.len()).min_by(|&x, &y| s.pos[x].distance(tip).total_cmp(&s.pos[y].distance(tip))).unwrap();
            b[i] += w;
            sum += w;
        }
    }
    // The cap of the shoulder and the heel would lie in dead water without springs of their own
    for (n, far, w) in [("Scapula", Vec3::new(1.0, 0.35, 0.1), -7.0), ("Calcaneus", Vec3::new(0.0, -0.35, -1.0), -4.0)] {
        let p = parts.iter().find(|p| p.name == n && p.side != "r").unwrap();
        let tip = p.pos.iter().copied().max_by(|x, y| x.dot(far).total_cmp(&y.dot(far))).unwrap();
        let i = (0..s.pos.len()).min_by(|&x, &y| s.pos[x].distance(tip).total_cmp(&s.pos[y].distance(tip))).unwrap();
        b[i] += w;
        sum += w;
    }
    // Over the scalp they cross the midline, and as many as are missing enter along the trunk's
    let line = |lo: f32, hi: f32| (0..s.pos.len()).filter(|&i| s.pos[i].x == 0.0 && (lo..hi).contains(&s.pos[i].y)).collect::<Vec<_>>();
    let crown = line(1.63, 2.0);
    let trunk = line(0.87, 1.36);
    let over = 9.0;
    crown.iter().for_each(|&i| b[i] += over / crown.len() as f32);
    trunk.iter().for_each(|&i| b[i] -= (sum + over) / trunk.len() as f32);
    b
}

/// The fascia at a place, from the skin region above, the muscle below and the source's pieces around it
fn name(skin: &str, m: &str, p: Vec3, n: Vec3, roof: f32, d: &dyn Fn(&str) -> f32, eye: Vec3) -> &'static str {
    let on = |l: &[&str]| l.iter().any(|w| skin.contains(w));
    let is = |l: &[&str]| l.iter().any(|w| m.contains(w));
    let nearest = |l: &[&'static str]| l.iter().copied().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap();
    if on(&["digits of hand"]) || on(&["Nail plate", "Perionyx"]) && p.y > 0.5 {
        return "Digital fascia of hand";
    }
    if on(&["digits of foot", "Nail plate", "Perionyx"]) {
        return "Digital fascia of foot";
    }
    if on(&["region of wrist", "Radial foveola", "Palm", "Dorsum of hand"]) {
        if d("Extensor retinaculum of wrist") < 0.0028 {
            return "Extensor retinaculum of wrist";
        }
        if d("Flexor retinaculum of wrist") < 0.0028 {
            return "Flexor retinaculum of wrist";
        }
        if on(&["Palm"]) {
            return if is(&["pollicis"]) { "Thenar fascia" } else if is(&["digiti minimi", "Palmaris brevis"]) { "Hypothenar fascia" } else { "Palmar aponeurosis" };
        }
        return if on(&["Dorsum"]) { "Dorsal fascia of hand" } else { "Antebrachial fascia" };
    }
    if on(&["Sole", "Heel", "arch of foot", "Hallucial", "Metatarsal region", "border of foot", "Dorsum of foot"]) {
        if n.y > 0.1 || on(&["Dorsum"]) && n.y > -0.4 {
            return if d("Inferior extensor retinaculum of ankle") < 0.0028 { "Inferior extensor retinaculum of ankle" } else { "Dorsal fascia of foot" };
        }
        return if d("Plantar aponeurosis") < 0.0035 { "Plantar aponeurosis" } else { "Medial and lateral plantar fascia" };
    }
    if on(&["ankle", "malleol"]) {
        for r in ["Superior extensor retinaculum of ankle", "Inferior extensor retinaculum of ankle", "Flexor retinaculum of ankle"] {
            if d(r) < 0.0028 {
                return r;
            }
        }
        return if p.y < 0.075 && p.z > -0.02 { "Dorsal fascia of foot" } else { "Crural fascia" };
    }
    if on(&["region of leg"]) {
        return if d("Superior extensor retinaculum of ankle") < 0.0028 { "Superior extensor retinaculum of ankle" } else { nearest(&["Crural fascia", "Popliteal fascia"]) };
    }
    if on(&["knee", "Popliteal"]) {
        return if d("Iliotibial tract") < 0.003 && p.x > 0.10 { "Iliotibial tract" } else { nearest(&["Fascia lata", "Crural fascia", "Popliteal fascia"]) };
    }
    if on(&["forearm"]) {
        return "Antebrachial fascia";
    }
    if on(&["elbow", "Cubital"]) {
        return nearest(&["Brachial fascia", "Antebrachial fascia"]);
    }
    if on(&["Temporal region", "Frontal", "Parietal", "Occipital", "Mastoid", "yebrow", "Auricular region"]) {
        if d("Parotid gland") < 0.003 {
            return "Parotid fascia";
        }
        if d("Superficial layer of temporal fascia") < 0.007 && !is(&["frontal", "Frontal"]) {
            return "Superficial layer of temporal fascia";
        }
        return if p.y < 1.585 && p.z < 0.0 { "Superficial investing cervical fascia" } else { "Epicranial aponeurosis" };
    }
    if on(&FACE) || on(&["Parotideo", "lashes"]) {
        if d("Parotid gland") < 0.0028 {
            return "Parotid fascia";
        }
        if d("Masseter") < 0.0035 {
            return "Masseteric fascia";
        }
        if d("Superficial layer of temporal fascia") < 0.004 {
            return "Superficial layer of temporal fascia";
        }
        return if p.distance(eye) < 0.022 { "Orbital septum" } else { "Superficial musculoaponeurotic system" };
    }
    if on(&["neck", "triangle", "Sternocleido", "supraclavicular"]) && !on(&["Femoral", "Deltopectoral", "auscultation"]) {
        return "Superficial investing cervical fascia";
    }
    if p.y < 1.0 && on(&["thigh", "Femoral", "Gluteal fold", "Gluteal region", "Hip", "Inguinal", "Hypogastric", "Anal", "Urogenital", "Sacral", "Lateral region of abdomen", "Lumbar"]) {
        if d("Iliotibial tract") < 0.003 && p.x > 0.08 {
            return "Iliotibial tract";
        }
        if is(&["perineal", "spongiosus", "cavernosus", "anal sphincter", "ani", "coccygeus"]) && n.y < 0.2 {
            return "Perineal fascia";
        }
        if is(&["Gluteus maximus"]) {
            return "Gluteal fascia";
        }
        if is(&["Gluteus medius"]) {
            return "Gluteal aponeurosis";
        }
        if n.z < 0.0 && p.x < 0.10 && p.y > 0.89 {
            return "Posterior layer of thoracolumbar fascia";
        }
        return nearest(&["Fascia lata", "Investing abdominal fascia"]);
    }
    if roof > 0.004 && p.x > 0.10 && (1.24..1.40).contains(&p.y) && n.y < 0.1 && is(&["pectoralis", "Latissimus", "Teres", "Serratus anterior", "Subscapularis", "Coracobrachialis", "biceps", "triceps"]) {
        return "Axillary fascia";
    }
    if is(&["deltoid"]) {
        return "Deltoid fascia";
    }
    if on(&["region of arm", "bicipital groove", "Deltoid region"]) {
        return if on(&["Deltoid region"]) { "Deltoid fascia" } else if is(&["pectoralis"]) { "Pectoral fascia" } else if is(&["Teres", "Infraspinatus"]) { "Infraspinatus fascia" } else if is(&["Latissimus"]) { "Fascia of latissimus dorsi muscle" } else { "Brachial fascia" };
    }
    // A lozenge that begins at the last ribs and is broadest above the hip bones
    if n.z < 0.0 && p.x < 0.074 * step(1.215, 1.065, p.y) {
        return "Posterior layer of thoracolumbar fascia";
    }
    match () {
        _ if is(&["trapezius", "Rhomboid"]) => "Fascia of trapezius muscle",
        _ if is(&["Latissimus"]) => "Fascia of latissimus dorsi muscle",
        _ if is(&["Infraspinatus", "Teres", "Supraspinatus"]) => "Infraspinatus fascia",
        _ if is(&["Serratus anterior"]) => "Fascia of serratus anterior muscle",
        _ if is(&["pectoralis", "Pectoralis", "Subclavius", "sterno", "Sterno"]) => "Pectoral fascia",
        _ if is(&["Gluteus maximus"]) => "Gluteal fascia",
        _ if is(&["Gluteus medius"]) => "Gluteal aponeurosis",
        _ if p.z < -0.02 && p.x < 0.07 => "Posterior layer of thoracolumbar fascia",
        _ if p.y > 1.27 && p.z > 0.0 => "Pectoral fascia",
        _ => "Investing abdominal fascia",
    }
}
