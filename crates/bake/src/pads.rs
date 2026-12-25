//! Pieces of fat, gristle and fibre that the source lacks and that fill the room others leave: the pads of fat
//! in cheek, eye socket, armpit, back of the knee and so on, the sheet of fibres within the fat of the belly,
//! the cartilage of the ear, and the bursa over the elbow.
use crate::steady::HashMap;
use crate::{
    Part, SYS, Skin,
    bvh::Bvh,
    classify::{mat, sys},
    cover::Cover,
    fascia::{Sheet, least, step},
    geom, rig,
};
use glam::{Vec2, Vec3, Vec3A};
use rayon::prelude::*;

/// What `f` makes negative and that can be reached from `seed`, as a closed surface in steps of `h`
fn fill(lo: Vec3, hi: Vec3, h: f32, seed: Vec3, f: impl Fn(Vec3) -> f32 + Sync) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let n = ((hi - lo) / h).to_array().map(|e| e.ceil() as usize + 3);
    let lo = lo - Vec3::splat(h);
    let place = |c: [usize; 3]| lo + Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) * h;
    let ix = |c: [usize; 3]| (c[1] * n[2] + c[2]) * n[0] + c[0];
    let un = |i: usize| [i % n[0], i / n[0] / n[2], i / n[0] % n[2]];
    let edge = |c: [usize; 3]| (0..3).any(|a| c[a] == 0 || c[a] + 1 == n[a]);
    let v: Vec<f32> = (0..n[0] * n[1] * n[2]).into_par_iter().map(|i| if edge(un(i)) { h } else { f(place(un(i))) }).collect();
    let first = (0..v.len()).filter(|&i| v[i] < 0.0).min_by(|&a, &b| place(un(a)).distance_squared(seed).total_cmp(&place(un(b)).distance_squared(seed))).expect("no room at the seed");
    let mut full = vec![false; v.len()];
    full[first] = true;
    let mut st = vec![first];
    while let Some(i) = st.pop() {
        let c = un(i);
        for a in 0..3 {
            for d in [-1isize, 1] {
                let mut e = c;
                e[a] = (e[a] as isize + d) as usize;
                let j = ix(e);
                if !full[j] && v[j] < 0.0 {
                    full[j] = true;
                    st.push(j);
                }
            }
        }
    }
    let by = |c: [usize; 3], x: usize| [c[0] + (x & 1), c[1] + (x >> 1 & 1), c[2] + (x >> 2)];
    let (mut of, mut pos): (HashMap<usize, u32>, Vec<Vec3>) = Default::default();
    for i in 0..v.len() {
        let c = un(i);
        if (0..3).any(|a| c[a] + 1 == n[a]) {
            continue;
        }
        let s: u32 = (0..8).map(|k| (full[ix(by(c, k))] as u32) << k).sum();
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
        of.insert(i, pos.len() as u32);
        pos.push(sum / cnt);
    }
    let mut tri = vec![];
    for i in 0..v.len() {
        let c = un(i);
        for a in 0..3 {
            let (b, d) = ([2, 0, 1][a], [1, 2, 0][a]);
            if c[a] + 1 >= n[a] || c[b] == 0 || c[d] == 0 {
                continue;
            }
            let mut e = c;
            e[a] += 1;
            if full[i] == full[ix(e)] {
                continue;
            }
            let cell = |ub: usize, ud: usize| {
                let mut q = c;
                q[b] -= ub;
                q[d] -= ud;
                of[&ix(q)]
            };
            let mut q = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
            if full[i] {
                q.reverse();
            }
            tri.push([q[0], q[1], q[2]]);
            tri.push([q[0], q[2], q[3]]);
        }
    }
    // The outer skin of it only
    let (id, k) = geom::components(&geom::Adj::new(pos.len(), &tri));
    let mut size = vec![0f32; k];
    tri.iter().for_each(|t| size[id[t[0] as usize] as usize] += (pos[t[1] as usize] - pos[t[0] as usize]).cross(pos[t[2] as usize] - pos[t[0] as usize]).length());
    let big = (0..k).max_by(|&a, &b| size[a].total_cmp(&size[b])).unwrap() as u32;
    tri.retain(|t| id[t[0] as usize] == big);
    let adj = geom::Adj::new(pos.len(), &tri);
    for _ in 0..6 {
        for k in [0.5, -0.52] {
            let old = pos.clone();
            pos.par_iter_mut().enumerate().for_each(|(i, p)| {
                let nb = adj.of(i);
                if !nb.is_empty() {
                    *p += (nb.iter().map(|&j| old[j as usize]).sum::<Vec3>() / nb.len() as f32 - *p) * k;
                }
            });
        }
    }
    // Fewer faces where it is flat
    let flat: Vec<u32> = tri.iter().flatten().copied().collect();
    let arr: Vec<[f32; 3]> = pos.iter().map(|p| p.to_array()).collect();
    let out = meshopt::simplify_decoder(&flat, &arr, flat.len() / 5, 0.00012, meshopt::SimplifyOptions::ErrorAbsolute, None);
    let mut to: HashMap<u32, u32> = HashMap::default();
    let mut kept = vec![];
    let tri = out.chunks(3).map(|t| [t[0], t[1], t[2]].map(|i| *to.entry(i).or_insert_with(|| (kept.push(pos[i as usize]), kept.len() as u32 - 1).1))).collect();
    (kept, tri)
}

fn whole(name: &str, path: &[&str], s: &str, m: u8, (pos, tri): (Vec<Vec3>, Vec<[u32; 3]>), side: &str, mirrored: bool, skin: impl Fn(Vec3) -> Skin) -> Part {
    let nrm = geom::normals(&pos, &tri);
    let n = pos.len();
    Part {
        name: name.into(),
        side: side.into(),
        path: path.iter().map(|p| p.to_string()).collect(),
        sys: sys(s),
        mat: m,
        mirrored,
        mask: vec![0.0; n],
        skin: pos.iter().map(|p| skin(*p)).collect(),
        nrm,
        pos,
        tri,
        ..Default::default()
    }
}

/// Something that no pad may touch, folded onto the left side or as it lies
fn walls(parts: &[Part], flip: bool, f: impl Fn(&Part) -> bool) -> Bvh {
    let mut t = vec![];
    for p in parts.iter().filter(|p| !p.tri.is_empty() && f(p)) {
        for c in &p.tri {
            let q = c.map(|i| p.pos[i as usize]);
            if !p.mirrored || !flip {
                t.push(q.map(Vec3A::from));
            }
            if p.mirrored || flip && p.side != "l" {
                t.push(q.map(|v| Vec3A::new(-v.x, v.y, v.z)));
            }
        }
    }
    Bvh::new(t)
}

fn rigid(rg: &rig::Rig, j: &str) -> Skin {
    Skin { j: [rg.idx[j] as u8, 0, 0, 0], w: [1.0, 0.0, 0.0, 0.0] }
}

/// Name, the lumps it is made of as middle and half the size, step, how far it keeps from its neighbours and from
/// the fascia over it, the bone that carries it if only one does
type Pad = (&'static str, &'static [([f32; 3], [f32; 3])], f32, f32, f32, &'static str);
const PADS: [Pad; 6] = [
    // The body on the cheek muscle, and the tail that goes up under the cheekbone
    ("Buccal fat pad", &[([0.040, 1.540, 0.051], [0.014, 0.019, 0.017]), ([0.047, 1.560, 0.039], [0.010, 0.026, 0.011])], 0.0008, 0.0008, 0.0007, ""),
    ("Fat body of orbit", &[([0.0255, 1.5935, 0.047], [0.025, 0.024, 0.029])], 0.0008, 0.0008, 0.0007, "skull"),
    ("Fat of armpit", &[([0.140, 1.335, -0.018], [0.036, 0.050, 0.034]), ([0.115, 1.372, -0.012], [0.028, 0.030, 0.022])], 0.0013, 0.0013, 0.0050, ""),
    ("Fat body of ischio-anal fossa", &[([0.036, 0.829, -0.055], [0.036, 0.038, 0.044])], 0.0011, 0.0011, 0.0010, "pelvis"),
    ("Popliteal fat", &[([0.079, 0.455, -0.040], [0.036, 0.088, 0.032])], 0.0012, 0.0012, 0.0012, ""),
    ("Pre-Achilles fat pad", &[([0.083, 0.120, -0.058], [0.018, 0.078, 0.028])], 0.0009, 0.0009, 0.0007, ""),
];

/// Folds of the lining of the belly: thin sheets that hold fat, and how thick it is in millimetres
const FOLDS: [(&str, f32); 4] = [("Greater omentum", 2.4), ("Lesser omentum", 1.0), ("Mesocolon", 1.7), ("Meso-appendix", 1.7)];

/// The largest of the folds hangs over the bowel like an apron. In the source some loops come through it, so it is
/// laid over them, behind the muscles of the wall.
pub fn folds(parts: &mut [Part]) {
    let made = |f: &dyn Fn(&Part) -> bool| {
        let side = |p: &Part, k: Vec3| {
            // The small bowel is a line with a width
            let round = p.lines.iter().filter(|_| p.mat == mat::GUT).flat_map(|l| crate::flow::hull(l, 12));
            p.tri.iter().map(|t| t.map(|i| p.pos[i as usize])).chain(round).map(|t| t.map(|q| Vec3A::from(q * k))).collect::<Vec<_>>()
        };
        Bvh::new(parts.iter().filter(|p| f(p)).flat_map(|p| [side(p, Vec3::ONE), if p.mirrored { side(p, Vec3::new(-1.0, 1.0, 1.0)) } else { vec![] }].concat()).collect())
    };
    let bowel = made(&|p| p.mat == mat::GUT && ["Jejunum", "Ileum", "Caecum", "colon", "taenia"].iter().any(|w| p.name.contains(w)) && !FOLDS.iter().any(|f| f.0 == p.name));
    let wall = made(&|p| p.sys == sys("muscle"));
    for (name, thick) in FOLDS {
        for p in parts.iter_mut().filter(|p| p.name == name && !p.tri.is_empty()) {
            p.mat = mat::FAT;
            p.uv = vec![Vec2::new(0.0, thick); p.pos.len()];
            p.dense = vec![0.12; p.pos.len()];
            p.mask.fill(0.0);
            if name != "Greater omentum" {
                continue;
            }
            let far = 0.022;
            let need: Vec<f32> = p.pos.par_iter().map(|q| bowel.nearest((*q + Vec3::Z * far).into(), -Vec3A::Z, far + 0.0014).map_or(0.0, |h| far - h.t + 0.0014)).collect();
            let room: Vec<f32> = p.pos.par_iter().map(|q| wall.nearest((*q).into(), Vec3A::Z, 0.03).map_or(0.03, |h| (h.t - 0.0010).max(0.0))).collect();
            let adj = geom::Adj::new(p.pos.len(), &p.tri);
            let mut by = need.clone();
            for _ in 0..80 {
                by = (0..by.len()).into_par_iter().map(|i| { let l = adj.of(i); (l.iter().map(|&j| by[j as usize]).sum::<f32>() / l.len().max(1) as f32).max(need[i]).min(room[i]) }).collect();
            }
            for (q, d) in p.pos.iter_mut().zip(&by) {
                q.z += d;
            }
            p.nrm = geom::normals(&p.pos, &p.tri);
            println!("  {name}: laid over the bowel, up to {:.1} mm forward, {} of {} corners were behind it", by.iter().fold(0f32, |a, b| a.max(*b)) * 1000.0, need.iter().filter(|d| **d > 0.0014).count(), need.len());
        }
    }
}

/// The lining of the chest lies on the lungs like a film. In the source the two cross over and over, so it is led
/// along just outside of them.
pub fn lining(parts: &mut [Part]) {
    const OFF: f32 = 0.0008;
    const FAR: f32 = 0.004;
    let lungs: Vec<usize> = (0..parts.len()).filter(|&i| parts[i].mat == mat::LUNG && !parts[i].tri.is_empty()).collect();
    let lung = Bvh::new(lungs.iter().flat_map(|&i| parts[i].tri.iter().map(|t| t.map(|v| parts[i].pos[v as usize].into())).collect::<Vec<_>>()).collect());
    // Where one lobe faces the next, the film passes over the gap
    let spots: Vec<(Vec3, Vec3)> = lungs.iter().flat_map(|&i| parts[i].pos.iter().copied().zip(parts[i].nrm.iter().copied())).filter(|(q, n)| !lung.occluded((*q + *n * 0.0004).into(), (*n).into(), 0.012)).collect();
    let Some(p) = parts.iter_mut().find(|p| p.name == "Pleura") else { return };
    let adj = geom::Adj::new(p.pos.len(), &p.tri);
    let old = p.pos.clone();
    for round in 0..6 {
        // How far each corner has to go: past the lung along its own line, and past each corner of the lung near it
        let mut need: Vec<f32> = p.pos.par_iter().zip(&p.nrm).map(|(q, n)| lung.nearest((*q + *n * FAR).into(), (-*n).into(), FAR + OFF).map_or(0.0, |h| FAR - h.t + OFF)).collect();
        let film = Bvh::new(p.tri.iter().map(|t| t.map(|v| p.pos[v as usize].into())).collect());
        let more: Vec<(u32, f32)> = spots.par_iter().filter_map(|(q, n)| film.nearest((*q + *n * OFF).into(), (-*n).into(), 0.003).map(|h| (h.tri, h.t))).collect();
        for (t, by) in more {
            for v in p.tri[t as usize] {
                need[v as usize] = need[v as usize].max(by);
            }
        }
        let worst = need.iter().fold(0f32, |a, b| a.max(*b));
        if round == 0 || round == 5 {
            println!("  Pleura: {} of {} corners not clear of the lungs, by up to {:.1} mm", need.iter().filter(|x| **x > 0.0001).count(), need.len(), worst * 1000.0);
        }
        let mut by = need.clone();
        for _ in 0..12 {
            by = (0..by.len()).into_par_iter().map(|i| (adj.of(i).iter().map(|&j| by[j as usize]).sum::<f32>() / adj.of(i).len().max(1) as f32).max(need[i])).collect();
        }
        for ((q, n), d) in p.pos.iter_mut().zip(&p.nrm).zip(&by) {
            *q += *n * *d;
        }
        p.nrm = geom::normals(&p.pos, &p.tri);
    }
    let mut by: Vec<f32> = old.iter().zip(&p.pos).map(|(a, b)| a.distance(*b) * 1000.0).collect();
    by.sort_by(f32::total_cmp);
    println!("  Pleura: moved by {:.1} mm, at most {:.1}", by[by.len() / 2], by[by.len() - 1]);
}

pub fn build(parts: &mut Vec<Part>, cover: &Cover, sheet: &Sheet, rg: &rig::Rig) {
    let mut made: Vec<Part> = vec![];
    // ---- Pads of fat between muscles and bones ----
    let firm = walls(parts, true, |p| match SYS[p.sys] {
        "muscle" | "bone" => true,
        "joint" => p.mat != mat::BURSA && p.name != "Infrapatellar fat pad",
        "brain" => p.name == "Sclera",
        "organ" => ["Parotid gland", "Submandibular gland", "Rectum", "Anal canal", "Prostate", "Urinary bladder"].iter().any(|n| p.name.contains(n)),
        _ => false,
    });
    let carry = |p: Vec3| sheet.carry(p, Vec3::ZERO, rg).unwrap_or_else(|| rigid(rg, "pelvis"));
    let eye = {
        let (l, h) = parts.iter().find(|p| p.name == "Sclera" && p.side == "l").unwrap().pos.iter().fold((Vec3::MAX, Vec3::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
        (l + h) * 0.5
    };
    for (name, lumps, h, gap, under, bone) in PADS {
        let (lo, hi) = lumps.iter().fold((Vec3::MAX, Vec3::MIN), |a, l| (a.0.min(Vec3::from(l.0) - Vec3::from(l.1)), a.1.max(Vec3::from(l.0) + Vec3::from(l.1))));
        let shape = |p: Vec3| {
            // Between a ball and a box, which fills a fossa better than a ball
            let one = |l: &([f32; 3], [f32; 3])| {
                let q = ((p - Vec3::from(l.0)) / Vec3::from(l.1)).abs();
                ((q.x.powf(2.6) + q.y.powf(2.6) + q.z.powf(2.6)).powf(1.0 / 2.6) - 1.0) * Vec3::from(l.1).min_element()
            };
            let mut d = lumps[1..].iter().fold(one(&lumps[0]), |a, l| least(a, one(l), 0.006));
            if bone == "skull" {
                d = d.max(p.z - (eye.z + 0.0005));
            }
            d.max(0.0006 - p.x)
        };
        let field = |p: Vec3| {
            let d = shape(p);
            if d > 2.5 * h {
                return d;
            }
            d.max(gap - firm.distance(p.into(), gap * 4.0 + 0.002)).max(sheet.over(p) + under)
        };
        let mesh = fill(lo, hi, h, lumps[0].0.into(), field);
        println!("  {name}: {} triangles", mesh.1.len());
        let skin = |p: Vec3| if bone.is_empty() { carry(p) } else { rigid(rg, bone) };
        made.push(whole(name, &["Deep fat", "Regions of human body"], "fat", mat::FAT, mesh, "l", true, skin));
    }
    // ---- The fat around the kidneys, each as it lies ----
    let near = walls(parts, false, |p| matches!(SYS[p.sys], "muscle" | "bone" | "organ") && p.name != "Kidney" && p.name != "Peritoneum" || p.name == "Spleen");
    for side in ["l", "r"] {
        let own: Vec<&Part> = parts.iter().filter(|p| p.name == "Kidney" && p.side == side).collect();
        let kidney = Bvh::new(own.iter().flat_map(|p| p.tri.iter().map(|t| t.map(|i| p.pos[i as usize].into()))).collect());
        let (l, h) = own.iter().flat_map(|p| &p.pos).fold((Vec3::MAX, Vec3::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
        let c = (l + h) * 0.5;
        // Thicker behind, below and toward the spine
        let room = |p: Vec3| {
            let q = (p - c) / ((h - l) * 0.5);
            0.0065 + 0.005 * step(0.0, 1.0, -q.z) + 0.005 * step(0.2, 1.3, -q.y)
        };
        let field = |p: Vec3| {
            let d = kidney.distance(p.into(), 0.03);
            let out = d - room(p);
            // Where the organs lie close a layer of it is left all the same
            if out > 0.004 { out } else { out.max(0.0009 - near.distance(p.into(), 0.006)).min(d - 0.0024) }
        };
        let mesh = fill(l - Vec3::splat(0.020), h + Vec3::splat(0.020), 0.0011, c - Vec3::new(0.0, 0.0, (h.z - l.z) * 0.5 + 0.004), field);
        println!("  Perirenal fat {side}: {} triangles", mesh.1.len());
        let at = own[0].pos.len() / 2;
        let k = own[0].skin[at];
        made.push(whole("Perirenal fat capsule", &["Deep fat", "Regions of human body"], "fat", mat::FAT, mesh, side, false, |_| k));
    }
    for p in &mut made {
        // Deep inside: it goes with what is around it, is thick all through and soft
        p.uv = vec![Vec2::new(0.0, 40.0); p.pos.len()];
        p.dense = vec![0.05; p.pos.len()];
        p.flat = vec![false; p.pos.len()];
    }

    // ---- The cartilage of the ear: the ear without its skin and its lobule ----
    {
        const RIM: [&str; 4] = ["Lobule of auricle", "Auricular region", "Mastoid region", "Parotideomasseteric region"];
        let is = |n: &str| crate::fascia::EAR.iter().any(|w| n.contains(w));
        let (mut tri, mut name, mut nrm) = (vec![], vec![], vec![]);
        for (t, &f) in cover.tri.iter().zip(&cover.from) {
            let n = parts[cover.of[f as usize].0].name.as_str();
            let q = t.map(|i| cover.pos[i as usize]);
            if q[0].distance(Vec3::new(0.073, 1.578, -0.008)) < 0.06 {
                tri.push(q.map(Vec3A::from));
                name.push(is(n) && !RIM.contains(&n));
                nrm.push((q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero());
            }
        }
        let ear: Vec<Vec3> = tri.iter().zip(&name).filter(|x| *x.1).flat_map(|x| x.0.map(Vec3::from)).collect();
        let (l, h) = ear.iter().fold((Vec3::MAX, Vec3::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
        let all = Bvh::new(tri.clone());
        let off = Bvh::new(tri.iter().zip(&name).filter(|x| !*x.1).map(|x| *x.0).collect());
        let field = |p: Vec3| {
            let Some((d, at, t)) = all.closest(p.into(), 0.02) else { return 0.02 };
            let into = (Vec3::from(at) - p).dot(nrm[t as usize]);
            if into < 0.0 || !name[t as usize] { d.max(0.0005) } else { (0.00075 - d).max(0.0016 - off.distance(p.into(), 0.01)) }
        };
        let mesh = fill(l, h, 0.0005, (l + h) * 0.5, field);
        println!("  Auricular cartilage: {} triangles of {} in the skin there", mesh.1.len(), tri.len());
        made.push(whole("Auricular cartilage", &["Cartilages of face", "Skeletal system"], "deep", mat::CARTILAGE, mesh, "l", true, |_| rigid(rg, "skull")));
    }
    // ---- The bursa between the skin and the point of the elbow ----
    {
        let ulna = parts.iter().find(|p| p.name == "Ulna" && p.side == "l").unwrap();
        let top = ulna.pos.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let tip = ulna.pos.iter().zip(&ulna.nrm).filter(|x| x.0.y > top - 0.022 && x.1.z < -0.5).min_by(|a, b| a.0.z.total_cmp(&b.0.z)).unwrap().0;
        // It lies on the fascia right behind that
        let tip = sheet.fine.near(*tip - Vec3::Z * 0.004, 0.05).unwrap().at;
        let skin = Bvh::new(cover.tri.iter().map(|t| t.map(|i| cover.pos[i as usize].into())).collect());
        let field = |p: Vec3| {
            let q = (p - tip) * Vec3::new(1.0 / 0.010, 1.0 / 0.016, 0.0);
            let side = (q.length() - 1.0) * 0.010;
            let (b, s) = (sheet.over(p), skin.distance(p.into(), 0.02));
            // Thickest in its middle
            let thick = 0.0032 * (1.0 - q.length_squared()).max(0.0).sqrt();
            side.max(0.0002 - b).max(b - 0.0002 - thick).max(0.0008 - s)
        };
        println!("  Subcutaneous olecranon bursa: at {tip}, {:.1} mm under the skin", skin.distance(tip.into(), 0.05) * 1e3);
        let mesh = fill(tip - Vec3::new(0.012, 0.018, 0.010), tip + Vec3::new(0.012, 0.018, 0.010), 0.0004, tip - Vec3::Z * 0.0008, field);
        made.push(whole("Subcutaneous olecranon bursa", &["Bursae of upper limb", "Muscular system"], "deep", mat::BURSA, mesh, "l", true, |_| rigid(rg, "ulna.l")));
    }
    parts.extend(made);
}
