//! The woman's body. What she shares with the man is carried from its place in him to its place in her by
//! two smooth fields, one for all that lies inside and one for the skin. What only she has is stored as it
//! lies in her. `pipeline/female` works out both.
use crate::{Part, Skin, classify::{SYS, mat, sys}, even, flow, rig::Rig, top4, weights};
use crate::bvh::Bvh;
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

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

type Key = [u32; 3];
fn key(p: Vec3) -> Key {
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

    /// Both fields as the app gets them: an even stretch along the axes, and what is left in whole steps, each
    /// as the difference from what its neighbours lead to expect. Where nothing lies, that will do.
    fn pack(&self, used: &[Vec<bool>; 2]) -> (Vec<u8>, Vec<[[f32; 2]; 3]>) {
        const SLACK: i32 = 50;
        let [nx, ny, nz] = self.n;
        let cell = (self.hi - self.lo) / Vec3::new(nx as f32 - 1.0, ny as f32 - 1.0, nz as f32 - 1.0);
        let place = |i: usize| self.lo + cell * Vec3::new((i / (ny * nz)) as f32, (i / nz % ny) as f32, (i % nz) as f32);
        let (mut low, mut high, mut even) = (vec![], vec![], vec![]);
        for f in 0..2 {
            // the even stretch that leaves least
            let mut sum = [[0f64; 5]; 3];
            for i in (0..used[f].len()).filter(|&i| used[f][i]) {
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
                    let d = if (want - guess).abs() <= if used[f][i] { 0 } else { SLACK } { 0 } else { want - guess };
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

pub struct Woman {
    pub field: Field,
    /// Places along the edge of the skin that is another in her: these stay at every level of detail
    pub edge: HashSet<Key>,
}

/// Regions of the skin are weighted one by one. Where they meet, they have to move alike.
pub fn share_weights(parts: &mut [Part], s: usize) {
    let mut m: HashMap<Key, Vec<(usize, usize)>> = HashMap::new();
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.sys == s && !p.skin.is_empty()) {
        for (k, v) in p.pos.iter().enumerate() {
            m.entry(key(*v)).or_default().push((i, k));
        }
    }
    let mut worst = 0f32;
    for at in m.values().filter(|a| a.len() > 1) {
        let mut sum: Vec<(usize, f32)> = vec![];
        for &(i, k) in at {
            let s = parts[i].skin[k];
            for (j, w) in s.j.iter().zip(s.w).filter(|x| x.1 > 0.0) {
                match sum.iter_mut().find(|x| x.0 == *j as usize) {
                    Some(x) => x.1 += w,
                    None => sum.push((*j as usize, w)),
                }
            }
        }
        let n = at.len() as f32;
        for &(i, k) in at {
            let s = parts[i].skin[k];
            worst = worst.max(sum.iter().map(|(j, w)| (w / n - s.j.iter().zip(s.w).filter(|x| *x.0 as usize == *j).map(|x| x.1).sum::<f32>()).abs()).fold(0.0, f32::max));
        }
        let one = top4(sum);
        for &(i, k) in at {
            parts[i].skin[k] = one;
        }
    }
    println!("  {}: weights along the seams differed by up to {worst:.2}", SYS[s]);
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

/// Marks what a woman does not have and adds what only she does, at the end of the list
pub fn join(parts: &mut Vec<Part>, dir: &str, rg: &Rig, jb: &[Bvh]) -> Option<Woman> {
    let file: File = serde_json::from_slice(&std::fs::read(format!("{dir}/woman.json")).ok()?).unwrap();
    let (v, t, l) = (crate::read_f32(&format!("{dir}/woman_v.f32")), crate::read_u32(&format!("{dir}/woman_t.u32")), crate::read_f32(&format!("{dir}/woman_l.f32")));
    let raw: Vec<i32> = std::fs::read(format!("{dir}/woman_field.i32")).unwrap().chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
    let n = file.grid.n.iter().product::<usize>();
    let q = [0, 1].map(|f| raw[f * n * 3..(f + 1) * n * 3].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>());
    let field = Field { n: file.grid.n, lo: file.grid.lo.into(), hi: file.grid.hi.into(), step: file.grid.step, q };

    let his: HashSet<&str> = file.own.iter().chain(&file.male).map(|s| s.as_str()).collect();
    for n in &his {
        assert!(parts.iter().any(|p| p.name == *n), "no {n}");
    }
    for p in parts.iter_mut().filter(|p| his.contains(p.name.as_str())) {
        p.sex = HIS;
    }
    let cover: Vec<(Vec3, Skin)> = parts.iter().filter(|p| p.mat == mat::SKIN && !p.skin.is_empty() && !p.name.contains("Hairs") && !p.name.contains("lashes")).flat_map(|p| p.pos.iter().copied().zip(p.skin.iter().copied())).collect();
    let mut edge = HashSet::new();
    for it in file.parts {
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
            p.home = Some((std::mem::take(&mut p.pos), col(6)));
        }
        p.pos = col(3);
        for (l, h) in p.lines.iter_mut().zip(hers) {
            l.iter_mut().zip(h).for_each(|(q, h)| q.p = h);
        }
        parts.push(p);
    }
    println!("  hers alone: {} parts, his alone: {}", parts.iter().filter(|p| p.sex == HERS).count(), parts.iter().filter(|p| p.sex == HIS).count());
    Some(Woman { field, edge })
}

impl Woman {
    pub fn on_edge(&self, p: Vec3) -> bool {
        self.edge.contains(&key(p))
    }

    /// How far a corner of this part is from where it lies in her
    pub fn shift(&self, p: &Part, v: Vec3) -> Vec3 {
        if p.sex > 0 { Vec3::ZERO } else { self.field.shift(v, p.mat == mat::SKIN) }
    }

    /// Where a corner of this part lies in her
    pub fn place(&self, p: &Part, v: Vec3) -> Vec3 {
        v + self.shift(p, v)
    }

    /// The fields as a file, with what is needed to read it
    pub fn pack(&self, parts: &[Part]) -> (Vec<u8>, Value) {
        let f = &self.field;
        let mut used = [vec![false; f.q[0].len()], vec![false; f.q[1].len()]];
        for p in parts.iter().filter(|p| p.sex != HIS) {
            let u = &mut used[(p.mat == mat::SKIN) as usize];
            for q in p.pos.iter().chain(p.lines.iter().flatten().map(|q| &q.p)) {
                // normals are carried along two short ways across the surface
                for d in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
                    let (i, _) = f.cell(*q + d * 0.002);
                    for k in 0..8usize {
                        u[f.at([i[0] + (k >> 2), i[1] + ((k >> 1) & 1), i[2] + (k & 1)])] = true;
                    }
                }
            }
        }
        let (bytes, even) = f.pack(&used);
        println!("  fields: {:.0} % and {:.0} % of the grid in use", used[0].iter().filter(|x| **x).count() as f32 * 100.0 / used[0].len() as f32, used[1].iter().filter(|x| **x).count() as f32 * 100.0 / used[1].len() as f32);
        (bytes, json!({ "n": f.n, "lo": f.lo.to_array(), "hi": f.hi.to_array(), "step": STEP, "even": even }))
    }
}
