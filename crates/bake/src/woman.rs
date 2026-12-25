//! The woman's body. What she shares with the man is carried from its place in him to its place in her by
//! two smooth fields, one for all that lies inside and one for the skin. What only she has is stored as it
//! lies in her. `pipeline/female` works out both.
use crate::steady::{HashMap, HashSet};
use crate::{Part, Skin, classify::{mat, sys}, even, fat::Fat, flow, rig::Rig, top4, weights};
use crate::bvh::Bvh;
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

#[path = "../../engine/src/grid.rs"]
mod grid;

/// Steps in which the fields are stored
const STEP: f32 = 2e-5;
/// Whose a part is, if it is not in both bodies
pub const HERS: u8 = 1;
pub const HIS: u8 = 2;

#[derive(Deserialize)]
struct Grid {
    n: [usize; 3],
    lo: [f32; 3],
    hi: [f32; 3],
    step: f32,
}

#[derive(Deserialize)]
struct Item {
    n: String,
    d: String,
    s: String,
    m: u8,
    x: bool,
    z: String,
    p: Vec<String>,
    v: [usize; 2],
    t: [usize; 2],
    l: [usize; 2],
    ls: Vec<usize>,
}

#[derive(Deserialize)]
struct File {
    parts: Vec<Item>,
    own: Vec<String>,
    male: Vec<String>,
    grid: Grid,
}

pub type Key = [u32; 3];
pub fn key(p: Vec3) -> Key {
    p.to_array().map(|x| (x + 0.0).to_bits())
}

/// How far each place moves from the man's body to hers, on a grid over the left half
pub struct Field {
    n: [usize; 3],
    lo: Vec3,
    hi: Vec3,
    step: f32,
    /// inside, then skin: whole steps along each axis
    q: [Vec<[i32; 3]>; 2],
}

impl Field {
    fn cell(&self, p: Vec3) -> ([usize; 3], Vec3) {
        let top = Vec3::new(self.n[0] as f32, self.n[1] as f32, self.n[2] as f32) - 1.0;
        let g = ((Vec3::new(p.x.abs(), p.y, p.z) - self.lo) / (self.hi - self.lo) * top).clamp(Vec3::ZERO, top - 1e-3);
        let i = g.floor();
        ([i.x as usize, i.y as usize, i.z as usize], g - i)
    }

    fn at(&self, i: [usize; 3]) -> usize {
        (i[0] * self.n[1] + i[1]) * self.n[2] + i[2]
    }

    pub fn shift(&self, p: Vec3, skin: bool) -> Vec3 {
        let (i, f) = self.cell(p);
        let q = &self.q[skin as usize];
        let mut s = Vec3::ZERO;
        for k in 0..8usize {
            let o = [k >> 2, (k >> 1) & 1, k & 1];
            let w = (0..3).map(|a| if o[a] == 1 { f[a] } else { 1.0 - f[a] }).product::<f32>();
            s += Vec3::from(q[self.at([i[0] + o[0], i[1] + o[1], i[2] + o[2]])].map(|x| x as f32)) * w;
        }
        s * self.step * Vec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0)
    }

    fn mixed(&self, p: Vec3, skin: f32) -> Vec3 {
        if skin == 0.0 || skin == 1.0 { self.shift(p, skin == 1.0) } else { self.shift(p, false).lerp(self.shift(p, true), skin) }
    }

    /// Both fields as the app gets them: an even stretch along the axes, and what is left in whole steps, each
    /// as the difference from what its neighbours lead to expect. Where nothing lies, that will do; `used` says
    /// how much a place counts: 0 nothing, 1 what lies there gets its light, 2 what lies there gets its place.
    fn pack(&self, used: &[Vec<u8>; 2]) -> (Vec<u8>, Vec<[[f32; 2]; 3]>) {
        const SLACK: [i32; 3] = [50, 2, 0];
        let [nx, ny, nz] = self.n;
        let cell = (self.hi - self.lo) / Vec3::new(nx as f32 - 1.0, ny as f32 - 1.0, nz as f32 - 1.0);
        let place = |i: usize| self.lo + cell * Vec3::new((i / (ny * nz)) as f32, (i / nz % ny) as f32, (i % nz) as f32);
        let (mut low, mut high, mut even) = (vec![], vec![], vec![]);
        for f in 0..2 {
            // the even stretch that leaves least
            let mut sum = [[0f64; 5]; 3];
            for i in (0..used[f].len()).filter(|&i| used[f][i] > 1) {
                for k in 0..3 {
                    let (c, d) = (place(i)[k] as f64, self.q[f][i][k] as f64 * self.step as f64);
                    for (s, v) in sum[k].iter_mut().zip([1.0, c, d, c * c, c * d]) {
                        *s += v;
                    }
                }
            }
            let line: [[f32; 2]; 3] = std::array::from_fn(|k| {
                let [n, c, d, cc, cd] = sum[k];
                // the middle stays the middle
                let a = if k == 0 { cd / cc } else { (n * cd - c * d) / (n * cc - c * c) };
                [a as f32, if k == 0 { 0.0 } else { ((d - a * c) / n) as f32 }]
            });
            for k in 0..3 {
                grid::walk(self.n, &mut vec![0; nx * ny * nz], |i, guess| {
                    let want = ((self.q[f][i][k] as f32 * self.step - line[k][0] * place(i)[k] - line[k][1]) / STEP).round() as i32;
                    let d = if (want - guess).abs() <= SLACK[used[f][i] as usize] { 0 } else { want - guess };
                    let u = ((d << 1) ^ (d >> 31)) as u32;
                    assert!(u < 65536);
                    low.push(u as u8);
                    high.push((u >> 8) as u8);
                    guess + d
                });
            }
            even.push(line);
        }
        low.extend(high);
        (low, even)
    }
}

/// How much a corner goes by the field for the skin: 1 in the skin, 0 inside, and anything in the fat between
fn by_skin(p: &Part, i: usize) -> f32 {
    match p.mat {
        mat::SKIN => 1.0,
        mat::FAT => p.uv[i].x,
        _ => 0.0,
    }
}

pub struct Woman {
    pub field: Field,
    /// Places along the edge of the skin that is another in her, and of the fat below: these stay at every level of detail
    pub edge: HashSet<Key>,
}

/// Weights of the skin nearby, so that what lies under it goes along
fn borrow(at: &[Vec3], from: &[(Vec3, Skin)]) -> Vec<Vec<(usize, f32)>> {
    at.par_iter()
        .map(|p| {
            let mut near = [(f32::MAX, 0usize); 6];
            for (i, q) in from.iter().enumerate() {
                let d = q.0.distance_squared(*p);
                if d < near[5].0 {
                    let k = near.partition_point(|x| x.0 <= d);
                    near[k..].rotate_right(1);
                    near[k] = (d, i);
                }
            }
            if near[0].0 < 1e-12 {
                near[1..].fill((f32::MAX, 0));
            }
            let mut w: Vec<(usize, f32)> = vec![];
            let mut sum = 0.0;
            for (d, i) in near.into_iter().filter(|x| x.0 < f32::MAX) {
                let f = 1.0 / (d + 1e-6);
                sum += f;
                let s = from[i].1;
                for (j, x) in s.j.iter().zip(s.w).filter(|x| x.1 > 0.0) {
                    match w.iter_mut().find(|y| y.0 == *j as usize) {
                        Some(y) => y.1 += x * f,
                        None => w.push((*j as usize, x * f)),
                    }
                }
            }
            w.iter_mut().for_each(|x| x.1 /= sum);
            w
        })
        .collect()
}

/// How far her breast reaches over the chest, as an outline round its middle, seen straight on in the man's measures
pub struct Outline {
    mid: Vec2,
    r: Vec<f32>,
}

/// Across the breast, up, and out of the chest
const ACROSS: Vec3 = Vec3::new(0.906308, 0.0, -0.422618);
const OUT: Vec3 = Vec3::new(0.422618, 0.0, 0.906308);

/// What pipeline/female hands over: the fields that turn his body into hers, and the parts only she has
pub struct Source {
    file: File,
    v: Vec<f32>,
    t: Vec<u32>,
    l: Vec<f32>,
    field: Field,
}

impl Source {
    pub fn read(dir: &str) -> Option<Source> {
        let file: File = serde_json::from_slice(&std::fs::read(format!("{dir}/woman.json")).ok()?).unwrap();
        let raw: Vec<i32> = std::fs::read(format!("{dir}/woman_field.i32")).unwrap().chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
        let n = file.grid.n.iter().product::<usize>();
        let q = [0, 1].map(|f| raw[f * n * 3..(f + 1) * n * 3].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>());
        let field = Field { n: file.grid.n, lo: file.grid.lo.into(), hi: file.grid.hi.into(), step: file.grid.step, q };
        Some(Source { v: crate::read_f32(&format!("{dir}/woman_v.f32")), t: crate::read_u32(&format!("{dir}/woman_t.u32")), l: crate::read_f32(&format!("{dir}/woman_l.f32")), file, field })
    }

    /// How far apart the two fields take a place
    pub fn apart(&self, p: Vec3) -> f32 {
        self.field.shift(p, false).distance(self.field.shift(p, true))
    }

    pub fn outline(&self) -> Outline {
        let all: Vec<Vec2> = self
            .file
            .parts
            .iter()
            .filter(|it| it.n.starts_with("Glandular tissue of breast") || it.n.starts_with("Suspensory ligaments of breast"))
            .flat_map(|it| (it.v[0]..it.v[0] + it.v[1]).map(|k| flat(Vec3::from_slice(&self.v[k * 16..]))))
            .collect();
        let (lo, hi) = all.iter().fold((Vec2::MAX, Vec2::MIN), |b, q| (b.0.min(*q), b.1.max(*q)));
        let mid = (lo + hi) * 0.5;
        const N: usize = 96;
        let turn = |q: Vec2| (q.y.atan2(q.x) / std::f32::consts::TAU).rem_euclid(1.0) * N as f32;
        let mut r = vec![0f32; N];
        for q in &all {
            let k = turn(*q - mid) as usize % N;
            r[k] = r[k].max(q.distance(mid));
        }
        // Lobes stick out here and there: a calm line around them
        let round = |r: &[f32], f: &dyn Fn(&[f32]) -> f32, w: usize| (0..N).map(|k| f(&(0..=2 * w).map(|j| r[(k + N + j - w) % N]).collect::<Vec<_>>())).collect::<Vec<f32>>();
        r = round(&r, &|x| x.iter().fold(0.0, |a, b| a.max(*b)), 5);
        for _ in 0..4 {
            r = round(&r, &|x| x.iter().sum::<f32>() / x.len() as f32, 3);
        }
        r.iter_mut().for_each(|x| *x += 0.003);
        Outline { mid, r }
    }
}

impl Outline {
    /// The place on the outline in the direction of this one, and how far this one is beyond it
    pub fn edge(&self, p: Vec3) -> (Vec3, f32) {
        let q = flat(p) - self.mid;
        let k = (q.y.atan2(q.x) / std::f32::consts::TAU).rem_euclid(1.0) * self.r.len() as f32;
        let (i, f) = (k as usize, k.fract());
        let r = self.r[i % self.r.len()] * (1.0 - f) + self.r[(i + 1) % self.r.len()] * f;
        let d = q.normalize_or(Vec2::X) * (r - q.length());
        (p + ACROSS * d.x + Vec3::Y * d.y, q.length() - r)
    }

    /// Whether this lies on the front of the chest at all
    pub fn faces(p: Vec3, n: Vec3) -> bool {
        (1.15..1.42).contains(&p.y) && p.x > 0.0 && n.dot(OUT) > 0.05
    }

    pub const OUT: Vec3 = OUT;
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.dot(ACROSS), p.y)
}

/// Marks what a woman does not have and adds what only she does, at the end of the list
pub fn join(parts: &mut Vec<Part>, source: Source, fat: &Fat, rg: &Rig, jb: &[Bvh]) -> Woman {
    let Source { file, v, t, l, field } = source;
    let his: HashSet<&str> = file.own.iter().chain(&file.male).map(|s| s.as_str()).collect();
    for n in &his {
        assert!(parts.iter().any(|p| p.name == *n), "no {n}");
    }
    for p in parts.iter_mut().filter(|p| his.contains(p.name.as_str())) {
        p.sex = HIS;
    }
    let cover: Vec<(Vec3, Skin)> = parts.iter().filter(|p| p.mat == mat::SKIN && !p.skin.is_empty() && !p.name.contains("Hairs") && !p.name.contains("lashes")).flat_map(|p| p.pos.iter().copied().zip(p.skin.iter().copied())).collect();
    let mut edge = HashSet::default();
    // The fat of her breast is that between her skin and her fascia, as everywhere
    for it in file.parts.into_iter().filter(|it| it.n != "Adipose tissue of breast") {
        let at = |k: usize| &v[(it.v[0] + k) * 16..(it.v[0] + k + 1) * 16];
        let col = |o: usize| (0..it.v[1]).map(|k| Vec3::from_slice(&at(k)[o..])).collect::<Vec<_>>();
        let mut p = Part {
            name: it.n,
            side: it.d,
            path: it.p,
            sys: sys(&it.s),
            mat: it.m,
            mirrored: it.x,
            piece: it.z,
            sex: HERS,
            // for now, where the man's joints are
            pos: col(0),
            nrm: col(9),
            mask: (0..it.v[1]).map(|k| at(k)[12]).collect(),
            uv: (0..it.v[1]).map(|k| Vec2::new(at(k)[13], at(k)[14])).collect(),
            tri: t[it.t[0] * 3..(it.t[0] + it.t[1]) * 3].chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
            ..Default::default()
        };
        let flag = |b: u8| (0..it.v[1]).map(|k| at(k)[15] as u8 & b > 0).collect::<Vec<_>>();
        (p.seam, p.flat) = (flag(1), flag(2));
        let mut from = it.l[0];
        let mut hers: Vec<Vec<Vec3>> = vec![];
        for n in it.ls {
            let row = |k: usize| &l[(from + k) * 7..(from + k + 1) * 7];
            // thinned by its shape in her
            let all: Vec<flow::Pt> = (0..n).map(|k| flow::Pt { p: Vec3::from_slice(&row(k)[4..]), r: row(k)[3], up: k as i32, ..Default::default() }).collect();
            let few = flow::thin(&all, 0.00014);
            hers.push(few.iter().map(|q| q.p).collect());
            p.lines.push(few.iter().map(|q| flow::Pt { p: Vec3::from_slice(row(q.up as usize)), r: q.r, up: -1, ..Default::default() }).collect());
            from += n;
        }
        let breast = p.path.iter().any(|x| x == "Breast") || p.name.contains("breast") || p.name.contains("ammary");
        if breast || p.mat == mat::SKIN {
            let (lo, hi) = p.pos.iter().chain(p.lines.iter().flatten().map(|q| &q.p)).fold((Vec3::MAX, Vec3::MIN), |b, q| (b.0.min(*q), b.1.max(*q)));
            let near: Vec<(Vec3, Skin)> = cover.iter().filter(|c| c.0.cmpge(lo - 0.02).all() && c.0.cmple(hi + 0.02).all()).copied().collect();
            let w = borrow(&p.pos, &near);
            p.skin = if p.mat == mat::SKIN { w.into_iter().map(top4).collect() } else { even(&p.pos, &p.tri, &w, 3).into_iter().map(top4).collect() };
            for l in &mut p.lines {
                let w = borrow(&l.iter().map(|q| q.p).collect::<Vec<_>>(), &near);
                l.iter_mut().zip(w).for_each(|(q, w)| q.skin = top4(w));
            }
        } else {
            weights(&mut p, &[], rg, jb);
        }
        if p.mat == mat::SKIN {
            edge.extend(p.pos.iter().zip(&p.seam).filter(|x| *x.1).map(|x| key(*x.0)));
            parts.push(mound(&p, &col(6), fat, &field));
            edge.extend(fat.rim.values().map(|r| key(r.0)));
            p.home = Some((std::mem::take(&mut p.pos), col(6)));
        }
        p.pos = col(3);
        for (l, h) in p.lines.iter_mut().zip(hers) {
            l.iter_mut().zip(h).for_each(|(q, h)| q.p = h);
        }
        parts.push(p);
    }
    println!("  hers alone: {} parts, his alone: {}", parts.iter().filter(|p| p.sex == HERS).count(), parts.iter().filter(|p| p.sex == HIS).count());
    Woman { field, edge }
}

/// How far around her own piece of skin the light evens out, in metres
const CALM: [f32; 2] = [0.035, 0.055];

/// The skin's normals as they are in her. The field turns them only as finely as its grid, which shows on skin, so
/// each corner has its own. Around the piece that only she has the field leaves ripples too low to see but for
/// their light, and there the normals are evened out.
pub fn light(parts: &mut [Part], w: &Woman) {
    let own = |p: &Part| p.mat == mat::SKIN && !p.tri.is_empty();
    for p in parts.iter_mut().filter(|p| own(p) && p.sex == HIS) {
        p.hers = p.nrm.clone();
    }
    // Corners that share a place count as one, unless a sharp fold runs through there
    let mut ids: Vec<usize> = (0..parts.len()).filter(|&i| own(&parts[i]) && parts[i].sex != HIS).collect();
    ids.sort_by_key(|&i| parts[i].sex);
    let mut at: HashMap<Key, Vec<(usize, Vec3)>> = HashMap::default();
    let (mut sum, mut place, mut calm): (Vec<Vec3>, Vec<Vec3>, Vec<bool>) = Default::default();
    let one: Vec<Vec<usize>> = ids
        .iter()
        .map(|&i| {
            let p = &parts[i];
            let home = p.home.as_ref().map_or(&p.pos, |h| &h.0);
            (0..p.pos.len())
                .map(|k| {
                    let here = at.entry(key(home[k])).or_default();
                    if let Some(c) = here.iter().find(|c| p.sex == HERS || c.1.dot(p.nrm[k]) > 0.7) {
                        return c.0;
                    }
                    here.push((sum.len(), p.nrm[k]));
                    sum.push(Vec3::ZERO);
                    place.push(w.place(p, k as u32));
                    calm.push(p.sex == HERS);
                    sum.len() - 1
                })
                .collect()
        })
        .collect();
    let mut ways: Vec<Vec<usize>> = vec![vec![]; sum.len()];
    for (&i, one) in ids.iter().zip(&one) {
        for t in &parts[i].tri {
            let c = t.map(|v| one[v as usize]);
            let n = (place[c[1]] - place[c[0]]).cross(place[c[2]] - place[c[0]]);
            for k in 0..3 {
                sum[c[k]] += n;
                ways[c[k]].extend([c[(k + 1) % 3], c[(k + 2) % 3]]);
            }
        }
    }
    let middle: Vec<bool> = place.iter().map(|p| p.x.abs() < 1e-6).collect();
    let set = |n: Vec3, k: usize| if middle[k] { Vec3::new(0.0, n.y, n.z) } else { n }.normalize_or(Vec3::Z);
    let mut n: Vec<Vec3> = sum.iter().enumerate().map(|(k, s)| set(*s, k)).collect();
    let rim: Vec<Vec3> = (0..n.len()).filter(|&k| calm[k]).map(|k| place[k]).collect();
    let much: Vec<f32> = place.par_iter().zip(&calm).map(|(p, own)| if *own { 1.0 } else { rim.iter().map(|q| q.distance(*p)).fold(9.0, f32::min) }).map(|d| if d == 1.0 { 1.0 } else { 1.0 - ((d - CALM[0]) / (CALM[1] - CALM[0])).clamp(0.0, 1.0) }).collect();
    for _ in 0..6 {
        n = (0..n.len())
            .into_par_iter()
            .map(|k| {
                if much[k] == 0.0 || ways[k].is_empty() {
                    return n[k];
                }
                let mean = ways[k].iter().map(|&j| if middle[k] { Vec3::new(0.0, n[j].y, n[j].z) } else { n[j] }).sum::<Vec3>().normalize_or(n[k]);
                set(n[k].lerp(mean, 0.6 * much[k]), k)
            })
            .collect();
    }
    for (&i, one) in ids.iter().zip(&one) {
        parts[i].hers = one.iter().map(|&k| n[k]).collect();
        if parts[i].sex == HERS {
            parts[i].nrm = parts[i].hers.clone();
        }
    }
    println!("  light on her skin: {} corners, {} of them evened out", n.len(), much.iter().filter(|m| **m > 0.0).count());
}

/// The fat below her own skin between the legs, which goes on from the fat around it: that of the mound in front
/// and of the folds on both sides
fn mound(skin: &Part, nrm: &[Vec3], fat: &Fat, field: &Field) -> Part {
    let at: Vec<(Vec3, f32)> = skin.pos.iter().zip(nrm).zip(&skin.seam).map(|((p, n), &s)| if s { *fat.rim.get(&key(*p)).expect("no fat at the edge of her skin") } else { (*p - *n * 0.0014, 1.0) }).collect();
    let pos: Vec<Vec3> = at.iter().map(|a| a.0).collect();
    Part {
        name: "Subcutaneous fat of mons pubis and labia majora".into(),
        side: skin.side.clone(),
        path: vec!["Subcutaneous tissue".into(), "Regions of human body".into()],
        sys: sys("fat"),
        mat: mat::FAT,
        mirrored: skin.mirrored,
        sex: HERS,
        pos: at.iter().map(|a| a.0 + field.mixed(a.0, a.1)).collect(),
        home: Some((pos, nrm.to_vec())),
        nrm: skin.nrm.clone(),
        mask: vec![0.0; at.len()],
        uv: at.iter().map(|a| Vec2::new(a.1, 14.0)).collect(),
        dense: vec![0.12; at.len()],
        tri: skin.tri.clone(),
        skin: skin.skin.clone(),
        seam: skin.seam.clone(),
        flat: vec![false; at.len()],
        ..Default::default()
    }
}

impl Woman {
    pub fn on_edge(&self, p: Vec3) -> bool {
        self.edge.contains(&key(p))
    }

    /// How far a corner of this part is from where it lies in her
    pub fn shift(&self, p: &Part, i: u32) -> Vec3 {
        if p.sex > 0 { Vec3::ZERO } else { self.field.mixed(p.pos[i as usize], by_skin(p, i as usize)) }
    }

    /// Where a corner of this part lies in her
    pub fn place(&self, p: &Part, i: u32) -> Vec3 {
        p.pos[i as usize] + self.shift(p, i)
    }

    /// Where a point of a vessel or nerve lies in her
    pub fn thread(&self, p: &Part, q: &flow::Pt) -> Vec3 {
        if p.sex > 0 { q.p } else { q.p + self.field.mixed(q.p, q.cover) }
    }

    /// The fields as a file, with what is needed to read it
    pub fn pack(&self, parts: &[Part]) -> (Vec<u8>, Value) {
        let f = &self.field;
        let mut used = [vec![0u8; f.q[0].len()], vec![0u8; f.q[1].len()]];
        for p in parts.iter().filter(|p| p.sex != HIS) {
            for (q, skin) in p.pos.iter().enumerate().map(|(i, q)| (q, by_skin(p, i))).chain(p.lines.iter().flatten().map(|q| (&q.p, q.cover))) {
                // normals are carried along two short ways across the surface, as long as in `body.wgsl`
                let way = 0.003 + 0.005 * skin;
                for d in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
                    for (reach, much) in [(0.002, 2), (way, 1)] {
                        let (i, _) = f.cell(*q + d * reach);
                        for k in 0..8usize {
                            let at = f.at([i[0] + (k >> 2), i[1] + ((k >> 1) & 1), i[2] + (k & 1)]);
                            for (used, on) in used.iter_mut().zip([skin < 1.0, skin > 0.0]) {
                                used[at] = used[at].max(if on { much } else { 0 });
                            }
                        }
                    }
                }
            }
        }
        let (bytes, even) = f.pack(&used);
        println!("  fields: {:.0} % and {:.0} % of the grid in use", used[0].iter().filter(|x| **x > 0).count() as f32 * 100.0 / used[0].len() as f32, used[1].iter().filter(|x| **x > 0).count() as f32 * 100.0 / used[1].len() as f32);
        (bytes, json!({ "n": f.n, "lo": f.lo.to_array(), "hi": f.hi.to_array(), "step": STEP, "even": even }))
    }
}
