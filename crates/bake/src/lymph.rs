//! Lymph vessels.
//!
//! The source atlas has the lymph nodes and nothing that joins them. The vessels are laid here along
//! their textbook course. Under the skin they are found the way lymph finds them: rain falls evenly on
//! the fascia and runs off to the nodes of groin, armpit and neck, and the vessels are its runnels,
//! gathered by the large veins of the skin. Deep down they keep to the arteries and veins and thread the
//! nodes beside them. Trunks and ducts follow landmarks up to where the veins of head and arm meet.
use crate::steady::HashMap;
use crate::{
    Part, Skin,
    bvh::Bvh,
    classify::{mat, sys},
    fascia::{Sheet, fold},
    flow::{Pt, smooth_path, thin},
    geom,
    woman::{HERS, HIS, Woman},
};
use glam::{Quat, Vec3, Vec3A};
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const fn mm(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x * 0.001, y * 0.001, z * 0.001)
}

/// A vessel on its way into the body: its course, how wide it is, and what moves it if that is known
struct Run {
    p: Vec<Vec3>,
    r: Vec<f32>,
    skin: Vec<Skin>,
}

/// Vessels that go by one name
struct Set {
    name: &'static str,
    group: &'static str,
    side: &'static str,
    twin: bool,
    runs: Vec<Run>,
}

// ---- Nodes ----

/// One lymph node: the group it belongs to, its middle, and its corners in the part
struct Bead {
    part: usize,
    v: Vec<u32>,
    c: Vec3,
}

/// Half the length and half the thickness of a healthy node, in millimetres
fn girth(name: &str) -> (f32, f32) {
    let has = |l: &[&str]| l.iter().any(|w| name.contains(w));
    match () {
        _ if has(&["Jugulodigastric"]) => (6.5, 3.6),
        _ if has(&["superficial inguinal"]) => (6.0, 3.2),
        _ if has(&["deep inguinal", "lacunar", "external iliac", "common iliac", "tracheobronchial"]) => (5.0, 2.8),
        _ if has(&["axillary", "aortic", "caval", "lumbar", "jugular", "deep lateral cervical", "Submandibular", "Coeliac", "Supraclavicular", "popliteal"]) => (4.2, 2.5),
        _ if has(&["mesenteric", "colic", "gastr", "pancreat", "Splenic", "pylor", "Cystic", "Sigmoid", "caecal", "Appendic", "rectal"]) => (2.9, 1.9),
        _ if has(&["auricular", "parotid", "Mastoid", "Occipital", "Nasolabial", "Bucinator", "Mandibular", "Intercostal", "Parasternal", "tibial", "Fibular"]) => (2.6, 1.7),
        _ => (3.4, 2.1),
    }
}

/// The source marks every node with the same small ball. Give each the size and shape of a bean that lies
/// along the vessel beside it, with its hollow side toward that vessel.
fn swell(parts: &mut [Part], crowd: &Crowd, bone: &Bvh, face: &[Vec3], skin: &Bvh) {
    let all = beads(parts);
    let (mut long, mut n) = (0.0, 0);
    let flip = Vec3::new(-1.0, 1.0, 1.0);
    let next: Vec<f32> = (0..all.len())
        .map(|i| {
            let own = parts[all[i].part].mirrored.then(|| (all[i].c * flip).distance(all[i].c)).unwrap_or(1.0);
            (0..all.len()).filter(|&j| j != i).map(|j| all[j].c.distance(all[i].c)).fold(own, f32::min)
        })
        .collect();
    for (b, next) in all.iter().zip(next) {
        let (l, t) = girth(&parts[b.part].name);
        let vary = 1.0 + 0.2 * noise(b.c / 0.0031).x;
        let room = (next * 0.47).min(skin.distance(b.c.into(), 0.02) * 1.6);
        let (l, t) = (l * vary * 0.001, t * vary * 0.001);
        let k = (room / l).min(1.0);
        let (l, t) = (l * k, t * k.max(0.6 * room / t).min(1.0));
        let (way, mut hollow) = crowd.along(b.c, 0.016).unwrap_or((Vec3::Y, Vec3::ZERO));
        // Never quite in line
        let way = (way + noise(b.c / 0.0043) * 0.35).normalize();
        hollow = (hollow - way * hollow.dot(way)).normalize_or(way.any_orthonormal_vector());
        let side = way.cross(hollow);
        // Beside vessels and bones, not in them
        let mut c = b.c;
        for _ in 0..6 {
            c += crowd.out(c, t * 0.8) * 0.7;
            if let Some((d, at, k)) = bone.closest(c.into(), 0.008) {
                let n = face[k as usize];
                if (c - Vec3::from(at)).dot(n) < 0.0 {
                    c += n * (d + t * 0.8) * 0.7;
                } else if d < t * 0.8 {
                    c += n * (t * 0.8 - d) * 0.7;
                }
            }
            c = b.c + (c - b.c).clamp_length_max(0.0045);
        }
        let p = &mut parts[b.part];
        for &i in &b.v {
            let d = (p.pos[i as usize] - b.c).normalize_or(Vec3::Y);
            let (x, y, z) = (d.dot(way), d.dot(hollow), d.dot(side));
            let dent = 0.42 * (-(x / 0.42).powi(2)).exp() * y.max(0.0);
            p.pos[i as usize] = c + way * x * l + hollow * (y * (1.0 - dent) + 0.42 * x * x - 0.14) * t + side * z * t * 0.92;
        }
        (long, n) = (long + l * 2000.0, n + 1);
    }
    // The tonsil is an almond standing in the side wall of the throat
    let mut own: Vec<usize> = all.iter().map(|b| b.part).collect();
    for (i, p) in parts.iter_mut().enumerate().filter(|(_, p)| p.name == "Palatine tonsil") {
        let c = p.pos.iter().sum::<Vec3>() / p.pos.len() as f32;
        for q in &mut p.pos {
            let d = (*q - c).normalize_or(Vec3::Y);
            *q = c + d * mm(4.6, 9.6, 6.4) * (1.0 - 0.18 * d.y.abs().powi(3)) + noise(*q / 0.0022) * 0.0005;
        }
        own.push(i);
    }
    own.sort_unstable();
    own.dedup();
    for i in own {
        parts[i].nrm = geom::normals(&parts[i].pos, &parts[i].tri);
    }
    println!("  lymph nodes: {:.1} mm long on average", long / n as f32);
}

/// Single nodes, the highest first
fn beads(parts: &[Part]) -> Vec<Bead> {
    let mut out = vec![];
    for (part, p) in parts.iter().enumerate().filter(|(_, p)| p.sys == sys("lymph") && p.name.contains("ode") && !p.tri.is_empty()) {
        let (id, n) = geom::components(&geom::Adj::new(p.pos.len(), &p.tri));
        let mut v = vec![vec![]; n];
        id.iter().enumerate().for_each(|(i, &c)| v[c as usize].push(i as u32));
        for v in v.into_iter().filter(|v| v.len() > 3) {
            let (lo, hi) = v.iter().fold((Vec3::MAX, Vec3::MIN), |a, &i| (a.0.min(p.pos[i as usize]), a.1.max(p.pos[i as usize])));
            out.push(Bead { part, v, c: (lo + hi) * 0.5 });
        }
    }
    out.sort_by(|a, b| b.c.y.total_cmp(&a.c.y));
    out
}

/// Closed shapes, to tell what lies in them
pub struct Solid {
    pub bvh: Bvh,
    tri: Vec<[Vec3; 3]>,
}

impl Solid {
    pub fn new(tri: Vec<[Vec3; 3]>) -> Solid {
        Solid { bvh: Bvh::new(tri.iter().map(|t| t.map(Vec3A::from)).collect()), tri }
    }

    /// How far outside a place is, below zero for one inside
    pub fn out(&self, p: Vec3) -> f32 {
        self.bvh.closest(p.into(), 0.02).map_or(0.02, |(d, at, k)| {
            let [a, b, c] = self.tri[k as usize];
            d * (p - Vec3::from(at)).dot((b - a).cross(c - a)).signum()
        })
    }
}

/// These take the lymph away from the nodes. Where one touches a node it does not run through it
const AWAY: [&str; 5] = ["Thoracic duct", "Right lymphatic duct", "Cisterna chyli", "Lumbar lymphatic trunk", "Intestinal lymphatic trunk"];

/// For every part made of nodes, the points of the centrelines that lie in them, counted through all lines: first
/// those as they are stored, then those whose mirror image does
pub fn passed(parts: &[Part], her: Option<&Woman>) -> HashMap<usize, [Vec<u32>; 2]> {
    let mut out: HashMap<usize, [Vec<u32>; 2]> = HashMap::default();
    for w in std::iter::once(None).chain(her.map(Some)) {
        let here = |p: &Part| p.sys == sys("lymph") && p.sex != if w.is_some() { HIS } else { HERS };
        let mut from = 0;
        // Steps along the lines: the part, the number of the first point, and both ends
        let mut steps: Vec<(usize, u32, Vec3, Vec3)> = vec![];
        for (i, p) in parts.iter().enumerate() {
            for l in &p.lines {
                if here(p) && !AWAY.contains(&p.name.as_str()) {
                    let at: Vec<Vec3> = l.iter().map(|q| w.map_or(q.p, |w| w.thread(p, q))).collect();
                    steps.extend(at.windows(2).enumerate().map(|(k, v)| (i, (from + k) as u32, v[0], v[1])));
                }
                from += l.len();
            }
        }
        let nodes: Vec<Bead> = beads(parts).into_iter().filter(|b| here(&parts[b.part])).collect();
        let found: Vec<(usize, usize, u32)> = nodes
            .par_iter()
            .flat_map_iter(|b| {
                let p = &parts[b.part];
                let own: crate::steady::HashSet<u32> = b.v.iter().copied().collect();
                let tri: Vec<[Vec3; 3]> = p.tri.iter().filter(|t| own.contains(&t[0])).map(|t| t.map(|i| w.map_or(p.pos[i as usize], |w| w.place(p, i)))).collect();
                let (lo, hi) = tri.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
                let shell = Solid::new(tri);
                let mut hit = vec![];
                for (side, m) in [(0, Vec3::ONE), (1, Vec3::new(-1.0, 1.0, 1.0))] {
                    // What both have is settled in him
                    for &(_, k, x, y) in steps.iter().filter(|s| w.is_none() || p.sex == HERS || parts[s.0].sex == HERS) {
                        let (x, y) = (x * m, y * m);
                        if x.max(y).cmplt(lo - 0.0005).any() || x.min(y).cmpgt(hi + 0.0005).any() {
                            continue;
                        }
                        let d: Vec<f32> = (0..=4).map(|j| shell.out(x.lerp(y, j as f32 / 4.0))).collect();
                        if d.iter().any(|d| *d < 0.0004) {
                            hit.push((b.part, side, k + (d[4] < d[0]) as u32));
                        }
                    }
                }
                hit
            })
            .collect();
        for (part, side, k) in found {
            out.entry(part).or_default()[side].push(k);
        }
    }
    // Nodes that had to make room in her still belong to the vessel beside them
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.sex == HERS && p.sys == sys("lymph")) {
        let his = parts.iter().position(|q| q.sex == HIS && q.name == p.name && q.side == p.side && q.sys == p.sys);
        if let Some(v) = his.and_then(|k| out.get(&k)).filter(|_| !out.contains_key(&i)).cloned() {
            out.insert(i, v);
        }
    }
    for v in out.values_mut().flatten() {
        v.sort_unstable();
        v.dedup();
    }
    out
}

/// Where a vessel that climbs through the body passes height `y`, and how wide it is there
fn level(parts: &[Part], name: &str, side: &str, y: f32) -> (Vec3, f32) {
    let l = parts.iter().filter(|p| p.name == name && p.side == side).flat_map(|p| &p.lines).max_by_key(|l| l.len()).unwrap_or_else(|| panic!("no {name}"));
    let near = |q: &Pt| (q.p.y - y).abs();
    for w in l.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if (a.p.y - y) * (b.p.y - y) <= 0.0 {
            let t = ((y - a.p.y) / (b.p.y - a.p.y + 1e-9)).clamp(0.0, 1.0);
            return (a.p.lerp(b.p, t), a.r + (b.r - a.r) * t);
        }
    }
    let q = l.iter().min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
    (q.p, q.r)
}

/// Groups that the source mixes up or puts beside the wrong vessel
fn mend(parts: &mut [Part]) {
    // Under the chin the names are swapped: the submental nodes are the ones on the midline
    for p in parts.iter_mut().filter(|p| p.sys == sys("lymph")) {
        match p.name.as_str() {
            "Submental nodes" => p.name = "Submandibular nodes".into(),
            "Submandibular nodes" => p.name = "Submental nodes".into(),
            _ => {}
        }
    }
    let all = beads(parts);
    let mut to: Vec<(usize, Vec3)> = vec![];
    let of = |n: &str| -> Vec<usize> { (0..all.len()).filter(|&i| parts[all[i].part].name == n && parts[all[i].part].side != "r").collect() };
    // Beside the great vessels of the belly: all of them lay in front of the vena cava
    for (n, vessel, way) in [("Lateral aortic nodes", "Abdominal aorta", Vec3::X), ("Pre-aortic nodes", "Abdominal aorta", Vec3::Z), ("Lateral caval nodes", "Inferior vena cava (abdominal part)", -Vec3::X)] {
        for i in of(n) {
            let (c, r) = level(parts, vessel, "", all[i].c.y);
            to.push((i, c + way * (r + 0.0017)));
        }
    }
    // The armpit: behind along the thoracodorsal vessels, to the side and at the top along the axillary vein.
    for (n, vessel, y, off) in [
        ("Posterior axillary nodes", "Thoracodorsal artery", &[1.347, 1.336, 1.325, 1.313, 1.301, 1.289][..], mm(-2.4, 0.0, 1.6)),
        ("Lateral axillary nodes", "Axillary vein", &[1.351, 1.337][..], mm(4.6, 0.0, 2.6)),
        ("Central axillary nodes", "Axillary vein", &[1.352, 1.338][..], mm(-10.0, -6.0, -1.0)),
        ("Apical axillary nodes", "Axillary vein", &[1.392, 1.385][..], mm(-3.6, -3.6, -1.6)),
        // In the belly wall, not in front of the groin
        ("Inferior epigastric nodes", "Inferior epigastric artery", &[0.958, 0.936][..], mm(2.6, 0.0, -0.8)),
        ("Brachial nodes", "Brachial veins", &[1.288, 1.264, 1.238, 1.212, 1.186][..], mm(-3.2, 0.0, 3.2)),
    ] {
        for (i, y) in of(n).into_iter().zip(y) {
            to.push((i, level(parts, vessel, "l", *y).0 + off));
        }
    }
    // Along the artery of the last loop of the small bowel
    for (i, y) in of("Ileocolic nodes").into_iter().zip([1.050, 1.041]) {
        to.push((i, level(parts, "Ileocolic artery", "", y).0 + mm(1.8, 0.0, 2.2)));
    }
    // Around the bladder evenly on both sides
    for (n, at) in [
        ("Postvesical nodes", &[mm(26.0, 866.0, -36.0), mm(-26.0, 866.0, -36.0), mm(0.0, 861.0, -43.0), mm(23.0, 853.0, -41.0), mm(-23.0, 853.0, -41.0), mm(0.0, 839.0, -37.0)][..]),
        ("Prevesical nodes", &[mm(5.0, 850.0, 31.0), mm(-5.0, 850.0, 31.0), mm(0.0, 843.0, 24.0)][..]),
    ] {
        to.extend(of(n).into_iter().zip(at.iter().copied()));
    }
    println!("  lymph nodes: {} single ones, {} moved to the vessel they are named for", all.len(), to.len());
    for (i, c) in to {
        let d = c - all[i].c;
        all[i].v.iter().for_each(|&k| parts[all[i].part].pos[k as usize] += d);
    }
}

// ---- What is in the way ----

/// Blood vessels as a crowd of rounded rods, to look up which one a place lies in
struct Crowd {
    cell: HashMap<[i32; 3], Vec<u32>>,
    rod: Vec<(Vec3, Vec3, f32, f32)>,
}

impl Crowd {
    const H: f32 = 0.012;

    fn new(lines: impl Iterator<Item = Vec<Pt>>) -> Crowd {
        let mut c = Crowd { cell: HashMap::default(), rod: vec![] };
        for l in lines {
            for w in l.windows(2) {
                let n = (w[0].p.distance(w[1].p) / Self::H).ceil().max(1.0) as usize;
                for k in 0..n {
                    let at = |t: f32| (w[0].p.lerp(w[1].p, t), w[0].r + (w[1].r - w[0].r) * t);
                    let ((a, ra), (b, rb)) = (at(k as f32 / n as f32), at((k + 1) as f32 / n as f32));
                    let e = Vec3::splat(ra.max(rb) + 0.0035);
                    let (lo, hi) = (((a.min(b) - e) / Self::H).floor().as_ivec3(), ((a.max(b) + e) / Self::H).floor().as_ivec3());
                    for x in lo.x..=hi.x {
                        for y in lo.y..=hi.y {
                            for z in lo.z..=hi.z {
                                c.cell.entry([x, y, z]).or_default().push(c.rod.len() as u32);
                            }
                        }
                    }
                    c.rod.push((a, b, ra, rb));
                }
            }
        }
        c
    }

    /// Which way the nearest vessel runs, and which way it lies from `p`
    fn along(&self, p: Vec3, far: f32) -> Option<(Vec3, Vec3)> {
        let (o, k) = ((p / Self::H).floor().as_ivec3(), (far / Self::H).ceil() as i32);
        let mut best = (far, None);
        for x in -k..=k {
            for y in -k..=k {
                for z in -k..=k {
                    for &i in self.cell.get(&(o + glam::IVec3::new(x, y, z)).to_array()).into_iter().flatten() {
                        let (a, b, ra, rb) = self.rod[i as usize];
                        let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
                        let to = a.lerp(b, t) - p;
                        // The larger the vessel, the more it counts
                        let d = to.length() - (ra + (rb - ra) * t) * 1.5;
                        if d < best.0 {
                            best = (d, Some(((b - a).normalize_or(Vec3::Y), to.normalize_or(Vec3::Z))));
                        }
                    }
                }
            }
        }
        best.1
    }

    /// The step that takes a vessel of radius `r` at `p` out of the ones it lies in
    fn out(&self, p: Vec3, r: f32) -> Vec3 {
        let mut d = Vec3::ZERO;
        for &k in self.cell.get(&(p / Self::H).floor().as_ivec3().to_array()).into_iter().flatten() {
            let (a, b, ra, rb) = self.rod[k as usize];
            let t = ((p + d - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
            let (away, want) = (p + d - a.lerp(b, t), ra + (rb - ra) * t + r + 0.0003);
            let l = away.length();
            if l < want {
                d += away * ((want - l) / l.max(1e-5));
            }
        }
        d
    }
}

struct World<'a> {
    parts: &'a [Part],
    beads: Vec<Bead>,
    crowd: Crowd,
    bone: Bvh,
    face: Vec<Vec3>,
    sheet: &'a Sheet,
}

impl World<'_> {
    /// Single nodes of a group on the left (`l`), on the right (`r`) or on both sides, the highest first
    fn of(&self, name: &str, side: &str) -> Vec<Vec3> {
        let v: Vec<Vec3> = self.beads.iter().filter(|b| self.parts[b.part].name.trim_matches(['(', ')']) == name && self.parts[b.part].side != "r").map(|b| b.c).filter(|c| side != "l" || c.x > 0.0).collect();
        let v: Vec<Vec3> = if side == "r" {
            // Groups stored once stand for both sides
            let twin = self.parts.iter().any(|p| p.name.trim_matches(['(', ')']) == name && p.mirrored);
            v.into_iter().map(|c| if twin { c * Vec3::new(-1.0, 1.0, 1.0) } else { c }).filter(|c| c.x < 0.0).collect()
        } else {
            v
        };
        assert!(!v.is_empty(), "no nodes {name} {side}");
        v
    }

    /// Keep a course clear of vessels and bones, with gentle bends. Places marked in `keep` stay where they are
    fn clear(&self, p: &mut [Vec3], keep: &[bool], r: f32) {
        let mut d = vec![Vec3::ZERO; p.len()];
        for k in 0..14 {
            let old = d.clone();
            for i in 1..p.len().max(1) - 1 {
                if !keep[i] {
                    d[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.6);
                }
            }
            if k == 13 {
                break;
            }
            for i in 0..p.len() {
                if !keep[i] {
                    let q = p[i] + d[i];
                    d[i] += self.crowd.out(q, r) * 0.8;
                    let far = r + 0.0008;
                    if let Some((l, c, t)) = self.bone.closest(q.into(), 0.008) {
                        let n = self.face[t as usize];
                        if (q - Vec3::from(c)).dot(n) < 0.0 {
                            d[i] += n * (l + far) * 0.8;
                        } else if l < far {
                            d[i] += n * (far - l) * 0.8;
                        }
                    }
                }
            }
        }
        p.iter_mut().zip(d).for_each(|(p, d)| *p += d);
    }

    /// A vessel through the given places
    fn through(&self, at: &[Vec3], r: f32) -> Run {
        let mut p = smooth_path(at, 0.003);
        let mut keep = vec![false; p.len()];
        for a in at {
            let i = (0..p.len()).min_by(|&i, &j| p[i].distance_squared(*a).total_cmp(&p[j].distance_squared(*a))).unwrap();
            keep[i] = true;
        }
        let n = p.len();
        (keep[0], keep[n - 1]) = (true, true);
        sway(&mut p, &keep, 0.0011);
        self.clear(&mut p, &keep, r);
        Run { r: vec![r; n], p, skin: vec![] }
    }

    /// The same, but lying on the fascia wherever it does not pass through a node
    fn over(&self, at: &[Vec3], r: f32) -> Run {
        let s = &self.sheet.coarse;
        let lift = |p: Vec3| s.near(p, 0.2).map(|h| h.at + s.nrm[s.tri[h.tri][0] as usize] * 0.001).unwrap();
        let node = |p: &Vec3| self.beads.iter().any(|b| b.c.distance(*p) < 1e-4);
        let at: Vec<Vec3> = at.iter().map(|p| if node(p) { *p } else { lift(*p) }).collect();
        let mut p = smooth_path(&at, 0.003);
        let n = p.len();
        let near: Vec<f32> = p.iter().map(|q| at.iter().filter(|a| node(a)).map(|a| a.distance(*q)).fold(1.0, f32::min)).collect();
        for _ in 0..5 {
            let mut d: Vec<Vec3> = p.iter().zip(&near).map(|(q, f)| (lift(*q) - *q) * (f / 0.012).min(1.0).powi(2)).collect();
            for _ in 0..4 {
                let old = d.clone();
                (1..n - 1).for_each(|i| d[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.6));
            }
            p.iter_mut().zip(d).for_each(|(p, d)| *p += d);
        }
        Run { r: vec![r; n], p, skin: vec![] }
    }
}

/// Smooth random directions, each part between -1 and 1
fn noise(p: Vec3) -> Vec3 {
    let c = p.floor();
    let f = p - c;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let at = |x: i32, y: i32, z: i32| {
        let q = c.as_ivec3() + glam::IVec3::new(x, y, z);
        let mut h = (q.x as u32).wrapping_mul(0x8da6_b343) ^ (q.y as u32).wrapping_mul(0xd816_3841) ^ (q.z as u32).wrapping_mul(0xcb1a_b31f);
        let mut next = || {
            h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297a_2d39);
            h ^= h >> 15;
            h as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        Vec3::new(next(), next(), next())
    };
    let mut s = Vec3::ZERO;
    for x in 0..2 {
        for y in 0..2 {
            for z in 0..2 {
                let w = |t: i32, f: f32| if t == 1 { f } else { 1.0 - f };
                s += at(x, y, z) * w(x, f.x) * w(y, f.y) * w(z, f.z);
            }
        }
    }
    s
}

/// Vessels are never quite straight
fn sway(p: &mut [Vec3], keep: &[bool], by: f32) {
    let n = p.len();
    let mut far = vec![1.0f32; n];
    let mut run = |i: Vec<usize>| {
        let mut d = 1.0;
        for k in i {
            d = if keep[k] { 0.0 } else { d + 0.003 };
            far[k] = far[k].min(d);
        }
    };
    run((0..n).collect());
    run((0..n).rev().collect());
    for i in 0..n {
        p[i] += (noise(p[i] / 0.017) + 0.5 * noise(p[i] / 0.008)) * by * (far[i] / 0.012).min(1.0);
    }
}

// ---- Along arteries and veins ----

/// The centrelines of some vessels as one net
struct Roads {
    p: Vec<Vec3>,
    r: Vec<f32>,
    links: Vec<Vec<(u32, f32)>>,
}

impl Roads {
    fn new<'a>(lines: impl Iterator<Item = &'a Vec<Pt>>) -> Roads {
        let mut g = Roads { p: vec![], r: vec![], links: vec![] };
        let mut span = vec![];
        for l in lines.filter(|l| l.len() > 1) {
            let first = g.p.len();
            for w in l.windows(2) {
                let n = (w[0].p.distance(w[1].p) / 0.003).ceil().max(1.0) as usize;
                for k in 0..n {
                    let t = k as f32 / n as f32;
                    g.p.push(w[0].p.lerp(w[1].p, t));
                    g.r.push(w[0].r + (w[1].r - w[0].r) * t);
                }
            }
            g.p.push(l[l.len() - 1].p);
            g.r.push(l[l.len() - 1].r);
            span.push((first, g.p.len()));
        }
        g.links = vec![vec![]; g.p.len()];
        let mut join = |a: usize, b: usize, w: f32| {
            g.links[a].push((b as u32, w));
            g.links[b].push((a as u32, w));
        };
        for &(a, b) in &span {
            (a + 1..b).for_each(|i| join(i - 1, i, g.p[i].distance(g.p[i - 1])));
            for e in [a, b - 1] {
                let gap = |i: usize| (g.p[i].distance(g.p[e]) - g.r[i] * 0.9).max(0.0);
                if let Some(i) = (0..g.p.len()).filter(|i| *i < a || *i >= b).min_by(|&i, &j| gap(i).total_cmp(&gap(j))).filter(|&i| gap(i) < 0.016) {
                    join(e, i, g.p[i].distance(g.p[e]) * 2.0 + 0.002);
                }
            }
        }
        g
    }

    fn near(&self, p: Vec3) -> usize {
        (0..self.p.len()).min_by(|&i, &j| self.p[i].distance_squared(p).total_cmp(&self.p[j].distance_squared(p))).unwrap()
    }

    /// The next step of the shortest way to `root` from everywhere, and how far it is
    fn toward(&self, root: usize) -> (Vec<usize>, Vec<f32>) {
        let (mut next, mut far) = (vec![usize::MAX; self.p.len()], vec![f32::MAX; self.p.len()]);
        far[root] = 0.0;
        let mut h = BinaryHeap::from([(Reverse(0u64), root)]);
        while let Some((Reverse(d), i)) = h.pop() {
            if d > (far[i] * 1e7) as u64 {
                continue;
            }
            for &(j, w) in &self.links[i] {
                let j = j as usize;
                if far[i] + w < far[j] - 1e-7 {
                    far[j] = far[i] + w;
                    next[j] = i;
                    h.push((Reverse((far[j] * 1e7) as u64), j));
                }
            }
        }
        (next, far)
    }
}

/// Vessels that gather along a tree of arteries and leave together
struct Grove<'a> {
    /// arteries, veins or airways they keep to
    along: &'a [&'a str],
    side: &'a str,
    /// nodes that lie on their way
    nodes: &'a [&'a str],
    /// where they are bound
    into: Vec3,
    /// how far apart the farthest beginnings are
    apart: f32,
    /// side by side at most
    most: usize,
    r: f32,
}

struct Strand {
    at: Vec<usize>,
    turn: Vec<f32>,
    lead: Option<Vec3>,
    /// the strand it opens into, and where
    end: Option<(usize, usize)>,
}

/// From one place to another in a gentle arch, as through a mesentery
fn arch(a: Vec3, b: Vec3) -> Vec<Vec3> {
    let far = a.distance(b);
    smooth_path(&[a, a.lerp(b, 0.33) + noise(a / 0.013) * far * 0.11, a.lerp(b, 0.70) + noise(a / 0.021) * far * 0.09, b], 0.003)
}

fn grove(w: &World, g: &Grove) -> Vec<Run> {
    let pick = |p: &&Part| g.along.iter().any(|n| p.name == *n || n.ends_with('*') && p.name.contains(&n[..n.len() - 1])) && (p.side.is_empty() || p.side == g.side || p.mirrored && g.side.is_empty());
    let roads = Roads::new(w.parts.iter().filter(pick).flat_map(|p| &p.lines));
    assert!(!roads.p.is_empty(), "nothing along {:?}", g.along);
    let root = roads.near(g.into);
    let (next, far) = roads.toward(root);
    let n = roads.p.len();
    let mut order: Vec<usize> = (0..n).filter(|&i| far[i] < f32::MAX).collect();
    order.sort_by(|&a, &b| far[a].total_cmp(&far[b]));
    // A direction across the vessel that turns with it, the same on every branch
    let (mut t, mut u) = (vec![Vec3::Y; n], vec![Vec3::X; n]);
    let mut kids = vec![0; n];
    let ahead = |i: usize| (roads.p[next[i]] - roads.p[i]).normalize_or_zero();
    t[root] = order.get(1).map_or(Vec3::Y, |&i| ahead(i)).normalize_or(Vec3::Y);
    u[root] = (Vec3::Z - t[root] * t[root].z).normalize_or(Vec3::X);
    for &i in &order[1..] {
        let k = next[i];
        kids[k] += 1;
        t[i] = ahead(i).normalize_or(t[k]);
        let q = Quat::from_rotation_arc(t[k], t[i]) * u[k];
        u[i] = (q - t[i] * q.dot(t[i])).normalize_or(t[i].any_orthonormal_vector());
    }

    let mut on: Vec<Vec<(usize, usize)>> = vec![vec![]; n];
    let mut strands: Vec<Strand> = vec![];
    let lay = |from: usize, lead: Option<Vec3>, on: &mut Vec<Vec<(usize, usize)>>, strands: &mut Vec<Strand>| {
        let me = strands.len();
        let mut s = Strand { at: vec![], turn: vec![], lead, end: None };
        let mut a = me as f32 * 2.399_963;
        let mut i = from;
        loop {
            if !on[i].is_empty() {
                let apart = |a: f32, b: f32| { let d = (a - b).rem_euclid(std::f32::consts::TAU); d.min(std::f32::consts::TAU - d) };
                let r = roads.r[i];
                let most = (if r > 0.005 { 4 } else if r > 0.0022 { 3 } else if r > 0.0009 { 2 } else { 1 }).min(g.most);
                let there: Vec<f32> = on[i].iter().map(|&(s, k): &(usize, usize)| strands[s].turn[k]).collect();
                if there.len() >= most {
                    let k = (0..there.len()).min_by(|&x, &y| apart(there[x], a).total_cmp(&apart(there[y], a))).unwrap();
                    let (s2, k2) = on[i][k];
                    s.end = Some((s2, (k2 + 2).min(strands[s2].at.len() - 1)));
                    break;
                }
                let room = |a: f32| there.iter().map(|b| apart(*b, a)).fold(9.0, f32::min);
                if room(a) < 1.1 {
                    a = (0..12).map(|k| k as f32 * std::f32::consts::TAU / 12.0).max_by(|x, y| (room(*x) - 0.2 * apart(*x, a)).total_cmp(&(room(*y) - 0.2 * apart(*y, a)))).unwrap();
                }
            }
            s.at.push(i);
            s.turn.push(a);
            if i == root {
                break;
            }
            i = next[i];
        }
        if s.at.len() + s.lead.is_some() as usize * 2 < 2 {
            return;
        }
        s.at.iter().enumerate().for_each(|(k, &i)| on[i].push((me, k)));
        strands.push(s);
    };
    let mut first: Vec<usize> = vec![];
    for &i in order.iter().rev().filter(|&&i| kids[i] == 0) {
        if first.iter().all(|&k| roads.p[k].distance(roads.p[i]) > g.apart) {
            first.push(i);
            lay(i, None, &mut on, &mut strands);
        }
    }
    let place = |i: usize, a: f32| roads.p[i] + (u[i] * a.cos() + t[i].cross(u[i]) * a.sin()) * (roads.r[i] + g.r + 0.0006);

    // Nodes: on the nearest strand, or the beginning of one of their own
    let beads: Vec<Vec3> = g.nodes.iter().flat_map(|n| w.of(n, g.side)).collect();
    let mut late = vec![];
    for &b in &beads {
        let near = strands.iter().flat_map(|s| s.at.iter().zip(&s.turn)).map(|(&i, &a)| place(i, a).distance(b)).fold(f32::MAX, f32::min);
        if near > 0.020 {
            late.push(b);
        }
    }
    // Not straight across, but slanting toward the way out; the farther ones by way of the nearer
    let way = |b: Vec3, p: Vec3, far: f32| p.distance(b) + 0.35 * far;
    let door = |b: Vec3| (0..n).filter(|&i| far[i] < f32::MAX).map(|i| (way(b, roads.p[i], far[i]), i)).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
    late.sort_by(|a, b| door(*a).0.total_cmp(&door(*b).0));
    let mut hung: Vec<(Vec3, f32)> = vec![];
    let mut chain = vec![];
    for &b in &late {
        let (cost, i) = door(b);
        match hung.iter().min_by(|x, y| way(b, x.0, x.1).total_cmp(&way(b, y.0, y.1))) {
            Some(&(o, f)) if way(b, o, f) < cost => {
                chain.push((b, o));
                hung.push((b, f + b.distance(o)));
            }
            _ => {
                lay(i, Some(b), &mut on, &mut strands);
                hung.push((b, far[i] + b.distance(roads.p[i])));
            }
        }
    }
    let mut thread: Vec<Vec<(usize, Vec3)>> = vec![vec![]; strands.len()];
    let mut loops = vec![];
    for &b in beads.iter().filter(|b| !late.contains(b)) {
        let (mut m, mut at) = (f32::MAX, (0, 0));
        for (s, x) in strands.iter().enumerate() {
            for (k, (&i, &a)) in x.at.iter().zip(&x.turn).enumerate() {
                let taken = thread[s].iter().any(|o| o.0.abs_diff(k) < 4);
                let d = place(i, a).distance(b) + if taken { 0.006 } else { 0.0 };
                if d < m {
                    (m, at) = (d, (s, k));
                }
            }
        }
        if thread[at.0].iter().any(|o| o.0.abs_diff(at.1) < 4) {
            loops.push((at, b));
        } else {
            thread[at.0].push((at.1, b));
        }
    }

    let top = far.iter().copied().filter(|f| *f < f32::MAX).fold(0.0, f32::max);
    let mut out: Vec<Run> = vec![];
    let mut kept: Vec<Vec<Vec3>> = vec![];
    for (k, s) in strands.iter().enumerate() {
        let mut p: Vec<Vec3> = s.at.iter().zip(&s.turn).map(|(&i, &a)| place(i, a)).collect();
        let base: Vec<f32> = s.at.iter().map(|&i| far[i]).collect();
        for _ in 0..10 {
            let old = p.clone();
            (1..p.len().max(1) - 1).for_each(|i| p[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.6));
        }
        // Drawn over to the nodes on the way
        for (i, b) in &thread[k] {
            let reach = |o: &(usize, Vec3)| if o.0 == *i { f32::MAX } else { (base[o.0] - base[*i]).abs() };
            let wide = thread[k].iter().map(reach).fold((p[*i].distance(*b) * 1.8).max(0.013), f32::min);
            let d = *b - p[*i];
            for j in 0..p.len() {
                let x = ((base[j] - base[*i]).abs() / wide).min(1.0);
                p[j] += d * (1.0 - x * x * (3.0 - 2.0 * x));
            }
        }
        let mut keep = vec![false; p.len()];
        thread[k].iter().for_each(|(i, _)| keep[*i] = true);
        let mut width: Vec<f32> = base.iter().map(|f| g.r * (1.25 - 0.6 * f / top)).collect();
        if let (Some(b), true) = (s.lead, p.is_empty()) {
            // Straight into its neighbour
            (p, keep, width) = (vec![b], vec![true], vec![g.r]);
        } else if let Some(b) = s.lead {
            let run = arch(b, p[0]);
            let m = run.len() - 1;
            p.splice(0..1, run);
            keep.splice(0..0, (0..m).map(|i| i == 0));
            width.splice(0..0, vec![width[0]; m]);
        }
        let last = match s.end {
            Some((o, i)) => { let skip = strands[o].lead.map_or(0, |_| kept[o].len() - strands[o].at.len()); kept[o][(i + skip).min(kept[o].len() - 1)] }
            None => g.into,
        };
        let gap = p.last().unwrap().distance(last);
        let m = (gap / 0.003).ceil().max(1.0) as usize;
        let from = *p.last().unwrap();
        for i in 1..=m {
            p.push(from.lerp(last, i as f32 / m as f32));
            keep.push(i == m);
            width.push(*width.last().unwrap());
        }
        keep[0] = true;
        sway(&mut p, &keep, 0.0009);
        w.clear(&mut p, &keep, g.r);
        if s.end.is_none() {
            // kept for others to open into: without the way out
            kept.push(p[..p.len() - m].to_vec());
        } else {
            kept.push(p.clone());
        }
        out.push(Run { p, r: width, skin: vec![] });
    }
    for ((s, k), b) in loops {
        let p = &kept[s];
        let k = k + strands[s].lead.map_or(0, |_| p.len() - strands[s].at.len());
        let (a, z) = (p[k.saturating_sub(4)], p[(k + 4).min(p.len() - 1)]);
        out.push(w.through(&[a, b, z], g.r * 0.8));
    }
    for (a, b) in chain {
        let mut p = arch(a, b);
        let z = p.len() - 1;
        let keep: Vec<bool> = (0..=z).map(|i| i == 0 || i == z).collect();
        w.clear(&mut p, &keep, g.r);
        out.push(Run { r: vec![g.r * 0.85; z + 1], p, skin: vec![] });
    }
    out
}

// ---- Under the skin ----

/// Nodes that surface vessels run to, and the places on the fascia they lie under
struct Basin {
    nodes: &'static [&'static str],
    /// where the vessels dive, if not straight above the nodes
    gate: &'static [Vec3],
    /// a side pool draws only what is near; this is how full it stays compared to its surroundings
    pool: f32,
}

const BASINS: [Basin; 12] = [
    Basin { nodes: &["Superolateral superficial inguinal nodes", "Superomedial superficial inguinal nodes", "Inferior superficial inguinal nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Anterior axillary nodes", "Posterior axillary nodes", "Lateral axillary nodes"], gate: &[mm(146.0, 1290.0, 18.0), mm(150.0, 1300.0, 10.0), mm(156.0, 1306.0, 3.0), mm(160.0, 1300.0, -5.0), mm(162.0, 1288.0, -12.0)], pool: 0.0 },
    Basin { nodes: &["Superficial popliteal nodes"], gate: &[], pool: 0.93 },
    Basin { nodes: &["Supratrochlear nodes"], gate: &[], pool: 0.95 },
    Basin { nodes: &["Infraclavicular nodes"], gate: &[mm(110.0, 1391.0, 16.0)], pool: 0.80 },
    Basin { nodes: &["Superficial lateral cervical nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Superficial anterior cervical nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Occipital nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Mastoid nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Pre-auricular nodes", "Superficial parotid nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Submandibular nodes"], gate: &[], pool: 0.0 },
    Basin { nodes: &["Submental nodes"], gate: &[], pool: 0.0 },
];

/// Veins of the skin, which gather the lymph vessels around them
const SKIN_VEINS: [&str; 15] = [
    "Great saphenous vein", "Small saphenous vein", "Basilic vein", "Cephalic vein", "Median antebrachial vein", "Superficial epigastric vein", "Lateral thoracic vein", "Facial vein", "External jugular vein",
    "Superficial temporal veins", "Occipital vein", "Dorsal venous arch of foot", "Dorsal metatarsal veins", "Dorsal venous network of hand", "Superficial circumflex iliac vein",
];

/// How far apart surface vessels begin, by fascia
fn gap(of: &str) -> f32 {
    let has = |l: &[&str]| l.iter().any(|w| of.contains(w));
    if of.starts_with("Digital") {
        0.0075
    } else if has(&["of foot", "ankle", "plantar", "Plantar", "of hand", "wrist", "henar", "Palmar"]) {
        0.0095
    } else if has(&["Orbital", "Superficial musculo", "Parotid", "Masseteric"]) {
        0.0100
    } else if has(&["Epicranial", "temporal", "cervical"]) {
        0.0140
    } else if has(&["Antebrachial", "Crural"]) {
        0.0140
    } else if has(&["Brachial", "Popliteal", "Axillary", "Perineal"]) {
        0.0155
    } else if has(&["lata", "Iliotibial", "Deltoid"]) {
        0.0170
    } else {
        0.0180
    }
}

struct Trail {
    p: Vec<Vec3>,
    tri: Vec<(usize, [f32; 3])>,
    start: usize,
    end: End,
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    /// the trail it joins, and where
    Trail(usize, usize),
    /// the nodes of a basin
    Basin(usize),
}

/// Laid places, to find what is near
struct Laid {
    cell: HashMap<[i32; 3], Vec<(Vec3, u32, u32)>>,
}

impl Laid {
    const H: f32 = 0.011;

    fn add(&mut self, p: Vec3, a: usize, b: usize) {
        self.cell.entry((p / Self::H).floor().as_ivec3().to_array()).or_default().push((p, a as u32, b as u32));
    }

    fn near(&self, p: Vec3, reach: f32) -> Option<(f32, usize, usize)> {
        let (lo, hi) = (((p - reach) / Self::H).floor().as_ivec3(), ((p + reach) / Self::H).floor().as_ivec3());
        let mut best = (reach * reach, None);
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    for &(q, a, b) in self.cell.get(&[x, y, z]).into_iter().flatten() {
                        let d = q.distance_squared(p);
                        if d < best.0 {
                            best = (d, Some((a as usize, b as usize)));
                        }
                    }
                }
            }
        }
        best.1.map(|(a, b)| (best.0.sqrt(), a, b))
    }
}

/// Rain on the fascia: how it runs off, and the runnels it leaves
fn surface(w: &World, skin: &Bvh) -> Vec<Set> {
    let s = &w.sheet.coarse;
    let n = s.pos.len();
    let adj = geom::Adj::new(n, &s.tri);
    let veins: Vec<Vec3> = Roads::new(w.parts.iter().filter(|p| p.side != "r" && SKIN_VEINS.contains(&p.name.as_str())).flat_map(|p| &p.lines)).p;
    let mut near = Laid { cell: HashMap::default() };
    veins.iter().for_each(|p| near.add(*p, 0, 0));
    let ease: Vec<f32> = s
        .tri
        .par_iter()
        .map(|t| {
            let c = t.iter().map(|&i| s.pos[i as usize]).sum::<Vec3>() / 3.0;
            let of = w.sheet.of[t[0] as usize];
            // Palm and sole drain round their borders to the back of hand and foot
            let k = if ["Palmar", "henar", "lantar", "Flexor retinaculum of wrist"].iter().any(|x| of.contains(x)) { 0.22 } else { 1.0 };
            let d = near.near(c, 0.035).map_or(1.0, |h| h.0);
            // Hardly any vessel crosses the collar line, or goes round the shoulder instead of under it
            let on = |l: &[&str]| t.iter().filter(|&&i| l.iter().any(|x| w.sheet.of[i as usize].contains(x))).count();
            let (neck, arm, pit) = (on(&["cervical"]), on(&["Deltoid", "Brachial"]), on(&["Axillary"]));
            let shut = if c.y < 1.47 && neck % 3 > 0 || arm % 3 > 0 && pit == 0 && c.y > 1.20 && c.x < 0.20 { 0.0006 } else { 1.0 };
            // The front of the belly holds back, so that the waters part at the navel and not at the ribs
            let shut = shut * if of.contains("abdominal") && c.y < 1.03 && c.z > 0.03 { 0.13 } else { 1.0 };
            shut * k * (1.0 + 4.5 * (-(d / 0.014).powi(2)).exp())
        })
        .collect();
    // Under each gate the level is held
    let gates: Vec<Vec<(usize, Vec3)>> = BASINS
        .iter()
        .map(|b| {
            let at: Vec<Vec3> = if b.gate.is_empty() { b.nodes.iter().flat_map(|n| w.of(n, "l")).collect() } else { b.gate.to_vec() };
            at.iter().map(|p| s.near(*p, 0.1).map(|h| (s.tri[h.tri][0] as usize, h.at)).unwrap()).collect()
        })
        .collect();
    let mut fixed = vec![f32::NAN; n];
    let hold = |b: usize, level: f32, fixed: &mut Vec<f32>| {
        for &(v, at) in &gates[b] {
            fixed[v] = level;
            for i in 0..n {
                if s.pos[i].distance(at) < 0.0045 {
                    fixed[i] = level;
                }
            }
        }
    };
    (0..BASINS.len()).filter(|&b| BASINS[b].pool == 0.0).for_each(|b| hold(b, 0.0, &mut fixed));
    let first = geom::drain(&s.pos, &s.tri, &adj, &ease, &fixed);
    for b in (0..BASINS.len()).filter(|&b| BASINS[b].pool > 0.0) {
        let mean = gates[b].iter().map(|g| first[g.0]).sum::<f32>() / gates[b].len() as f32;
        hold(b, mean * BASINS[b].pool, &mut fixed);
    }
    let level = geom::drain(&s.pos, &s.tri, &adj, &ease, &fixed);
    let mut down = vec![Vec3::ZERO; n];
    for t in &s.tri {
        let [a, b, c] = t.map(|i| s.pos[i as usize]);
        let m = (b - a).cross(c - a);
        let l = t.map(|i| level[i as usize]);
        let g = m.cross(c - b) * l[0] + m.cross(a - c) * l[1] + m.cross(b - a) * l[2];
        // the gradient times twice the area
        t.iter().for_each(|&i| down[i as usize] -= g / m.length().max(1e-12));
    }
    for i in 0..n {
        let d = down[i] - s.nrm[i] * down[i].dot(s.nrm[i]);
        down[i] = (if s.pos[i].x == 0.0 { Vec3::new(0.0, d.y, d.z) } else { d }).normalize_or_zero();
    }

    let mut from: Vec<usize> = (0..n).filter(|&i| fixed[i].is_nan() && s.pos[i].x > 0.006 && !w.sheet.of[i].starts_with("Orbital")).collect();
    from.sort_by(|&a, &b| level[b].total_cmp(&level[a]));
    let mut laid = Laid { cell: HashMap::default() };
    let mut trails: Vec<Trail> = vec![];
    const STEP: f32 = 0.002;
    for start in from {
        let sep = gap(w.sheet.of[start]);
        if laid.near(s.pos[start], sep).is_some() {
            continue;
        }
        let me = trails.len();
        let mut t = Trail { p: vec![], tri: vec![], start, end: End::Basin(usize::MAX) };
        let mut p = s.pos[start];
        for k in 0..1200 {
            let Some(h) = s.near(p, 0.02) else { break };
            let c = s.tri[h.tri].map(|i| i as usize);
            let mix = |v: &[Vec3]| (0..3).map(|k| v[c[k]] * h.w[k]).sum::<Vec3>();
            p = Vec3::new(h.at.x.max(0.0016), h.at.y, h.at.z);
            t.p.push(p);
            t.tri.push((h.tri, h.w));
            if k > 3 {
                // They gather into a few before they reach the nodes
                let shore = gates.iter().flatten().map(|g| g.1.distance(p)).fold(1.0, f32::min);
                let join = (0.17 * gap(w.sheet.of[c[0]])).clamp(0.0013, 0.0027) * (1.0 + 0.9 * (-shore / 0.022).exp());
                if let Some((_, a, b)) = laid.near(p, join) {
                    t.p.truncate(t.p.len() - 2);
                    t.tri.truncate(t.p.len());
                    t.end = End::Trail(a, (b + 3).min(trails[a].p.len() - 1));
                    break;
                }
            }
            if let Some(b) = (0..BASINS.len()).find(|&b| gates[b].iter().any(|g| g.1.distance(p) < 0.0045)) {
                t.end = End::Basin(b);
                break;
            }
            let nrm = mix(&s.nrm).normalize_or(Vec3::Y);
            let d = mix(&down).normalize_or_zero();
            let turn = 0.42 * noise(p / 0.036).x + 0.30 * noise(p / 0.014).y;
            let d = (d * turn.cos() + nrm.cross(d) * turn.sin()).normalize_or_zero();
            p += d * STEP;
        }
        if t.end == End::Basin(usize::MAX) || t.p.len() < 5 {
            continue;
        }
        t.p.iter().enumerate().for_each(|(k, p)| laid.add(*p, me, k));
        trails.push(t);
    }

    // How much each carries: its own length and all that joins it
    let mut load: Vec<Vec<f32>> = trails.iter().map(|t| (0..t.p.len()).map(|k| k as f32 * STEP).collect()).collect();
    for k in (0..trails.len()).rev() {
        if let End::Trail(a, b) = trails[k].end {
            let all = *load[k].last().unwrap();
            load[a][b..].iter_mut().for_each(|x| *x += all);
        }
    }
    let basin = |k: usize| {
        let mut k = k;
        loop {
            match trails[k].end {
                End::Trail(a, _) => k = a,
                End::Basin(b) => return b,
            }
        }
    };
    let mut sets: Vec<Set> = [
        "Superficial lymphatic vessels of lower limb",
        "Posterior superficial lymphatic vessels of leg",
        "Superficial lymphatic vessels of lower trunk",
        "Superficial lymphatic vessels of upper trunk",
        "Superficial lymphatic vessels of upper limb",
        "Superficial lymphatic vessels of head and neck",
    ]
    .map(|name| Set { name, group: "Superficial lymphatic vessels", side: "l", twin: true, runs: vec![] })
    .into();
    let mut used: HashMap<usize, Vec<usize>> = HashMap::default();
    let mut done: Vec<Vec<Vec3>> = vec![];
    for (k, t) in trails.iter().enumerate() {
        let mut p = t.p.clone();
        let mut tri = t.tri.clone();
        match t.end {
            End::Trail(a, b) => {
                p.push(done[a][b.min(done[a].len() - 1)]);
                tri.push(*tri.last().unwrap());
            }
            // The last bit is part of the dive
            End::Basin(_) => {
                p.truncate((p.len() - p.len().min(12) / 2).max(4));
                tri.truncate(p.len());
            }
        }
        let m = p.len();
        for _ in 0..9 {
            let old = p.clone();
            for i in 1..m - 1 {
                p[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.6);
            }
        }
        // Out of the coarse surface onto the fine one, and a little above it, into the fat
        let r: Vec<f32> = (0..m).map(|i| load[k][i.min(load[k].len() - 1)]).enumerate().map(|(i, l)| (0.00030 + 0.00042 * (1.0 - (-l / 0.9).exp())) * (0.55 + 0.45 * (i as f32 * STEP / 0.03).min(1.0))).collect();
        let fixed_end = matches!(t.end, End::Trail(..));
        for i in 0..m - fixed_end as usize {
            let Some(h) = w.sheet.fine.near(p[i], 0.02) else { continue };
            let c = w.sheet.fine.tri[h.tri];
            let nrm = (0..3).map(|a| w.sheet.fine.nrm[c[a] as usize] * h.w[a]).sum::<Vec3>().normalize_or(Vec3::Y);
            let room = skin.distance((h.at + nrm * 0.0002).into(), 0.02);
            p[i] = h.at + nrm * (r[i] + (room * 0.35).min(0.0011));
        }
        for _ in 0..2 {
            let old = p.clone();
            (1..m - 1).for_each(|i| p[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.5));
        }
        let skins: Vec<Skin> = tri
            .iter()
            .map(|(f, share)| {
                let mut v: HashMap<usize, f32> = HashMap::default();
                for a in 0..3 {
                    for &(j, x) in &w.sheet.bones[s.tri[*f][a] as usize] {
                        *v.entry(j).or_default() += x * share[a];
                    }
                }
                let mut v: Vec<(usize, f32)> = v.into_iter().collect();
                v.sort_unstable_by_key(|x| x.0);
                crate::top4(v)
            })
            .collect();
        done.push(p.clone());
        let mut run = Run { p, r, skin: skins };
        if let End::Basin(b) = t.end {
            // Down to a node, each to its own where there are enough
            let beads: Vec<Vec3> = BASINS[b].nodes.iter().flat_map(|n| w.of(n, "l")).collect();
            let use_of = used.entry(b).or_insert_with(|| vec![0; beads.len()]);
            let e = run.p[m - 1];
            let i = (0..beads.len()).min_by(|&i, &j| (beads[i].distance(e) + 0.003 * use_of[i] as f32).total_cmp(&(beads[j].distance(e) + 0.003 * use_of[j] as f32))).unwrap();
            use_of[i] += 1;
            let ahead = (e - run.p[m.saturating_sub(5)]).normalize_or_zero();
            let far = e.distance(beads[i]);
            let mut dive: Vec<Vec3> = (0..=((far / 0.0025).ceil() as usize).max(3)).map(|k| k as f32 / (far / 0.0025).ceil().max(3.0)).map(|t| {
                let (a, b) = (e.lerp(e + ahead * far * 0.45, t), (e + ahead * far * 0.45).lerp(beads[i], t));
                a.lerp(b, t)
            }).collect();
            let mut keep = vec![false; dive.len()];
            let z = dive.len() - 1;
            (keep[0], keep[z]) = (true, true);
            w.clear(&mut dive, &keep, 0.0007);
            let (last, wide) = (*run.skin.last().unwrap(), *run.r.last().unwrap());
            for (i, q) in dive.into_iter().enumerate().skip(1) {
                run.p.push(q);
                run.r.push(wide);
                // Half way down it goes over from the fascia's movement to that of the node
                run.skin.push(if i * 2 < z { last } else { Skin::default() });
            }
        }
        let of = w.sheet.of[t.start];
        let has = |l: &[&str]| l.iter().any(|w| of.contains(w));
        let set = match basin(k) {
            2 => 1,
            // Some begin on the buttock and run over the loin
            0 if t.p.iter().all(|p| p.y < 0.925) && !has(&["Perineal"]) => 0,
            0 => 2,
            b if b >= 5 => 5,
            _ if has(&["Brachial", "Antebrachial", "wrist", "hand", "henar", "Palmar", "Deltoid"]) => 4,
            _ => 3,
        };
        sets[set].runs.push(run);
    }
    let long: f32 = trails.iter().map(|t| t.p.len() as f32 * STEP).sum();
    println!("  under the skin: {} lymph vessels, {:.1} m on one side", trails.len(), long);
    sets
}

// ---- Deep ones, trunks and ducts ----

fn deep(w: &World) -> Vec<Set> {
    let l = |n: &str| w.of(n, "l");
    let up = |mut v: Vec<Vec3>| -> Vec<Vec3> { v.reverse(); v };
    let near = |v: &[Vec3], p: Vec3| *v.iter().min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap();
    let cat = |v: &[&[Vec3]]| v.concat();
    let mut sets = vec![];
    let mut add = |name: &'static str, group: &'static str, side: &'static str, twin: bool, runs: Vec<Run>| sets.push(Set { name, group, side, twin, runs });
    let (deep, trunk) = ("Deep lymphatic vessels", "Great lymphatic vessels");

    // ---- Leg and pelvis ----
    let (cloquet, mid) = (l("Proximal deep inguinal node")[0], l("Intermediate deep inguinal node")[0]);
    let mut leg = grove(
        w,
        &Grove {
            along: &[
                "Femoral artery", "Popliteal artery", "Anterior tibial artery", "Posterior tibial artery", "Fibular artery", "Dorsalis pedis artery", "Medial plantar artery", "Lateral plantar artery", "Plantar arch", "Deep plantar artery",
                "Deep femoral artery", "Perforating femoral arteries", "Descending branch of lateral circumflex femoral artery",
            ],
            side: "l",
            nodes: &["Anterior tibial node", "Posterior tibial node", "Fibular node", "Deep popliteal nodes"],
            into: mid,
            apart: 0.034,
            most: 3,
            r: 0.00048,
        },
    );
    let pop = l("Deep popliteal nodes");
    l("Superficial popliteal nodes").iter().for_each(|p| leg.push(w.through(&[*p, near(&pop, *p)], 0.0005)));
    let low = up(l("Inferior superficial inguinal nodes"));
    let (side, inner) = (l("Superolateral superficial inguinal nodes"), l("Superomedial superficial inguinal nodes"));
    let lac = ["Medial lacunar node", "Intermediate lacunar node", "Lateral lacunar node"].map(|n| l(n)[0]);
    leg.push(w.through(&cat(&[&low, &[mid]]), 0.0006));
    leg.push(w.through(&cat(&[&side, &[lac[2]]]), 0.0006));
    leg.push(w.through(&[inner[1], inner[0], inner[2], mid], 0.0006));
    leg.push(w.through(&[side[2], cloquet], 0.0005));
    leg.push(w.through(&[mid, cloquet], 0.0007));
    leg.push(w.through(&[cloquet, lac[0]], 0.0006));
    leg.push(w.through(&[cloquet, lac[1]], 0.0006));
    add("Deep lymphatic vessels of lower limb", deep, "l", true, leg);

    let (inn, mdl) = (up(l("Medial external iliac nodes")), up(l("Intermediate external iliac nodes")));
    let common = up(l("Lateral common iliac nodes"));
    let mut hip = vec![w.through(&cat(&[&[lac[0]], &inn]), 0.0007), w.through(&cat(&[&[lac[1]], &mdl, &[common[0]]]), 0.0007)];
    let (a, r) = (mm(57.0, 899.0, 24.0), 0.0006);
    let outer: Vec<Vec3> = [0.905, 0.917, 0.931, 0.944, 0.958, 0.971].iter().map(|y| { let (c, r) = level(w.parts, "External iliac artery", "l", *y); c + Vec3::new(0.85, 0.2, 0.25).normalize() * (r + 0.0012) }).collect();
    hip.push(w.through(&cat(&[&[lac[2], a], &outer, &[common[0]]]), r));
    for (i, j) in [(1, 1), (3, 3), (5, 5)] {
        hip.push(w.through(&[inn[i], mdl[j]], 0.0004));
    }
    hip.extend(grove(w, &Grove { along: &["Inferior epigastric artery"], side: "l", nodes: &["Inferior epigastric nodes"], into: mdl[0], apart: 0.05, most: 2, r: 0.0004 }));
    hip.extend(grove(
        w,
        &Grove {
            along: &["Internal iliac artery", "Anterior division of internal iliac artery", "Posterior division of internal iliac artery", "Superior gluteal artery", "Inferior gluteal artery", "Obturator artery", "Internal pudendal artery", "Iliolumbar artery", "Lateral sacral*", "Superior vesical*", "Inferior vesical*"],
            side: "l",
            nodes: &["Obturator nodes", "Superior gluteal nodes", "Inferior gluteal nodes", "Lateral sacral nodes", "Lateral vesical nodes"],
            into: common[0],
            apart: 0.022,
            most: 3,
            r: 0.00045,
        },
    ));
    let post: Vec<Vec3> = w.of("Postvesical nodes", "").into_iter().filter(|p| p.x > -0.001).collect();
    let wall = l("Lateral vesical nodes");
    post.iter().for_each(|p| hip.push(w.through(&[*p, near(&wall, *p)], 0.0004)));
    let front: Vec<Vec3> = w.of("Prevesical nodes", "").into_iter().filter(|p| p.x > -0.001).collect();
    front.iter().for_each(|p| hip.push(w.through(&[*p, near(&wall, *p)], 0.0004)));
    add("Lymphatic vessels of pelvis", deep, "l", true, hip);

    // ---- Along aorta and vena cava to the cisterna ----
    let cistern = mm(-1.6, 1126.0, 11.4);
    let trunks = [
        [mm(19.5, 1094.0, 17.0), mm(16.5, 1108.0, 10.5), mm(9.5, 1117.5, 8.6), mm(3.0, 1122.0, 9.8), cistern],
        [mm(-19.5, 1092.0, 17.0), mm(-16.0, 1102.0, 11.5), mm(-9.0, 1112.0, 10.6), mm(-4.0, 1119.0, 10.8), cistern],
    ];
    let mut loin = vec![vec![], vec![]];
    let between = up(w.of("Intermediate common iliac nodes", ""));
    let sub = w.of("Subaortic nodes", "");
    let sac = up(w.of("Median sacral nodes", ""));
    for (k, s) in ["l", "r"].into_iter().enumerate() {
        let f = [1.0, -1.0][k];
        let o = &mut loin[k];
        let start = trunks[k][0];
        let chains: [&str; 3] = [["Lateral aortic nodes", "Pre-aortic nodes", "Retro-aortic nodes"], ["Lateral caval nodes", "Precaval nodes", "Retrocaval nodes"]][k];
        let feet = up(w.of("Lateral common iliac nodes", s));
        let inner_end = *inn.last().unwrap() * Vec3::new(f, 1.0, 1.0);
        let medial = up(w.of("Medial common iliac nodes", s));
        o.push(w.through(&cat(&[&[inner_end], &medial, &[between[1]]]), 0.0006));
        for (c, n) in chains.into_iter().enumerate() {
            let v = up(w.of(n, ""));
            // The lower nodes drain upward, the upper ones down, both to the beginning of the trunk
            let (below, above): (Vec<Vec3>, Vec<Vec3>) = v.iter().partition(|p| p.y < start.y);
            let foot = match c {
                0 => feet.clone(),
                1 if k == 0 => vec![sub[1], sub[0]],
                1 => vec![feet[feet.len() - 2]],
                _ => vec![feet[feet.len() - 1]],
            };
            o.push(w.through(&cat(&[&foot, &below, &[start]]), 0.00075));
            if !above.is_empty() {
                o.push(w.through(&cat(&[&up(above), &[start]]), 0.0006));
            }
        }
    }
    let v = up(w.of("Intermediate lumbar nodes", ""));
    let (below, above): (Vec<Vec3>, Vec<Vec3>) = v.iter().partition(|p| p.y < 1.100);
    loin[1].push(w.through(&cat(&[&between, &below, &[mm(-19.5, 1092.0, 17.0)]]), 0.0007));
    loin[1].push(w.through(&cat(&[&up(above), &[mm(-19.5, 1092.0, 17.0)]]), 0.0006));
    loin[0].push(w.through(&cat(&[&sac, &[sub[2]]]), 0.0005));
    let (aortic, caval) = (w.of("Lateral aortic nodes", ""), w.of("Lateral caval nodes", ""));
    let [mut ll, mut lr]: [Vec<Run>; 2] = loin.try_into().ok().unwrap();
    let kidney = |s: &str, along: &[&str], into: Vec3| grove(w, &Grove { along, side: s, nodes: &[], into, apart: 0.012, most: 2, r: 0.0004 });
    ll.extend(kidney("l", &["Left renal vein", "Left renal artery", "Anterior branch of renal artery", "Posterior branch of renal artery"], near(&aortic, mm(18.0, 1110.0, 20.0))));
    lr.extend(kidney("r", &["Right renal vein", "Right renal artery", "Anterior branch of renal artery", "Posterior branch of renal artery"], near(&caval, mm(-20.0, 1110.0, 20.0))));
    add("Lumbar lymphatic vessels", deep, "l", false, ll);
    add("Lumbar lymphatic vessels", deep, "r", false, lr);
    add("Lymphatic vessels of testis", deep, "l", false, kidney("l", &["Left testicular artery"], near(&aortic, mm(18.0, 1080.0, 25.0))));
    add("Lymphatic vessels of testis", deep, "r", false, kidney("r", &["Right testicular artery"], near(&caval, mm(-20.0, 1080.0, 25.0))));

    // ---- Bowel, stomach, liver, spleen ----
    let coeliac = w.of("Coeliac nodes", "");
    let gather = mm(15.5, 1131.0, 31.0);
    let central = w.of("Central superior mesenteric nodes", "");
    let mut gut = grove(
        w,
        &Grove {
            along: &["Superior mesenteric artery", "Ileocolic artery", "Colic branch of ileocolic artery", "Ileal branch of ileocolic artery", "Right colic artery", "Middle colic artery", "Inferior pancreaticoduodenal artery"],
            side: "",
            nodes: &["Central superior mesenteric nodes", "Juxta-intestinal mesenteric nodes", "Ileocolic nodes", "Right colic nodes", "Middle colic nodes", "Appendicular nodes", "Precaecal nodes", "Retrocaecal nodes", "Paracolic superior mesenteric nodes"],
            into: mm(1.0, 1118.0, 36.0),
            apart: 0.018,
            most: 3,
            r: 0.00045,
        },
    );
    gut.push(w.through(&[central[0], mm(1.0, 1118.0, 36.0), mm(8.0, 1126.0, 35.0), gather], 0.0008));
    // From the wall of the small bowel to the nodes along it
    let coil: Vec<Pt> = w.parts.iter().filter(|p| p.name == "Jejunum").flat_map(|p| p.lines.iter().flatten().copied()).collect();
    for b in w.of("Juxta-intestinal mesenteric nodes", "") {
        let mut near: Vec<&Pt> = coil.iter().filter(|q| q.p.distance(b) < q.r + 0.028).collect();
        near.sort_by(|x, y| (x.p.distance(b) - x.r).total_cmp(&(y.p.distance(b) - y.r)));
        let mut ways: Vec<Vec3> = vec![];
        for q in near {
            let d = (q.p - b).normalize_or(Vec3::Y);
            if ways.len() < 4 && ways.iter().all(|w| w.dot(d) < 0.72) {
                ways.push(d);
                let wall = q.p - d * q.r * 0.96;
                if wall.distance(b) > 0.004 {
                    let run = smooth_path(&[wall, wall.lerp(b, 0.5) + noise(b / 0.004 + d) * 0.0016, b], 0.003);
                    gut.push(Run { r: vec![0.00032; run.len()], p: run, skin: vec![] });
                }
            }
        }
    }
    gut.extend(grove(
        w,
        &Grove {
            along: &["Inferior mesenteric artery", "Left colic artery", "Ascending branch of left colic artery", "Descending branch of left colic artery", "Sigmoid arteries", "Superior anorectal artery", "Marginal artery"],
            side: "",
            nodes: &["Left colic nodes", "Sigmoid nodes", "Pararectal nodes"],
            into: near(&w.of("Pre-aortic nodes", ""), mm(8.0, 1060.0, 38.0)),
            apart: 0.018,
            most: 2,
            r: 0.00045,
        },
    ));
    add("Lymphatic vessels of intestines", deep, "", false, gut);
    let mut upper = grove(
        w,
        &Grove {
            along: &["Coeliac trunk", "Splenic artery", "Common hepatic artery", "Proper hepatic artery", "Left gastric artery", "Right gastric artery", "Gastroduodenal artery", "*gastro-omental artery", "Anterior inferior pancreaticoduodenal artery", "Left gastro-omental artery", "Right gastro-omental artery"],
            side: "",
            nodes: &[
                "Right gastric nodes", "Right gastro-omental nodes", "Suprapyloric node", "Subpyloric nodes", "Retropyloric nodes", "Superior pancreatic nodes", "Inferior pancreatic nodes", "Splenic nodes", "Superior pancreaticoduodenal nodes", "Cystic node",
            ],
            into: coeliac[3],
            apart: 0.016,
            most: 3,
            r: 0.00045,
        },
    );
    upper.push(w.through(&[coeliac[1], coeliac[0], coeliac[2], gather], 0.0007));
    upper.push(w.through(&[coeliac[3], gather], 0.0008));
    let under = w.of("Inferior diaphragmatic nodes", "");
    upper.push(w.through(&cat(&[&under[..4], &[mm(-3.0, 1200.0, 6.0), w.of("Intermediate lumbar nodes", "")[0]]]), 0.0005));
    upper.push(w.through(&cat(&[&under[4..], &[w.of("Pre-aortic nodes", "")[0]]]), 0.0005));
    add("Lymphatic vessels of stomach, liver and spleen", deep, "", false, upper);

    // ---- Chest ----
    let (lung_l, lung_r) = (w.of("Superior tracheobronchial nodes", "l"), w.of("Superior tracheobronchial nodes", "r"));
    for (s, side, into) in [("left lung", "l", lung_l[0]), ("right lung", "r", lung_r[0])] {
        let names: Vec<String> = w.parts.iter().filter(|p| p.sys == sys("organ") && !p.lines.is_empty() && p.name.contains("ronchus")).filter(|p| p.name.contains(s) || p.name.to_lowercase().starts_with(&s[..s.len() - 5]) || side == "r" && ["Middle lobar bronchus", "Intermediate bronchus"].contains(&p.name.as_str())).map(|p| p.name.clone()).collect();
        let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
        let mut v = grove(w, &Grove { along: &names, side: if side == "r" { "r" } else { "l" }, nodes: &["Intrapulmonary nodes", "Inferior tracheobronchial nodes"], into, apart: 0.022, most: 3, r: 0.00045 });
        let more = if side == "l" { &lung_l } else { &lung_r };
        more[1..].iter().for_each(|p| v.push(w.through(&[*p, more[0]], 0.0005)));
        add("Lymphatic vessels of lung", deep, side, false, v);
    }

    // The duct behind the oesophagus, then left and up over the top of the lung
    let duct = [
        cistern + mm(0.0, 30.0, -8.6), mm(-3.2, 1172.0, 0.2), mm(-3.2, 1188.0, -4.6), mm(-2.8, 1205.0, -8.6), mm(-2.6, 1222.0, -14.0), mm(-3.0, 1240.0, -19.6), mm(-3.4, 1260.0, -23.6), mm(-4.2, 1280.0, -27.6),
        mm(-5.0, 1300.0, -31.6), mm(-5.0, 1318.0, -33.6), mm(-3.4, 1336.0, -33.4), mm(1.6, 1354.0, -31.4), mm(8.0, 1369.0, -27.6), mm(12.8, 1384.0, -21.6), mm(14.0, 1402.0, -14.6), mm(14.4, 1420.0, -8.8), mm(16.0, 1436.0, -4.6),
        mm(21.0, 1447.0, -1.6), mm(28.0, 1447.5, 1.6), mm(34.2, 1439.0, 5.0), mm(36.6, 1428.0, 10.0), mm(34.6, 1420.0, 14.6), mm(31.0, 1416.0, 17.4),
    ];
    let pool: Vec<Vec3> = [0.0, 6.0, 12.0, 18.0, 24.0, 30.0].iter().map(|d| cistern + mm(-0.02 * d, *d, -8.6 * (d / 30.0) * (0.55 + 0.45 * d / 30.0))).collect();
    let mut sac = w.through(&pool, 0.0026);
    let m = sac.p.len();
    sac.r = (0..m).map(|i| { let t = i as f32 / (m - 1) as f32; 0.0015 + 0.0017 * (t * std::f32::consts::PI).sin().max(0.0).powf(0.7) }).collect();
    let bottom = sac.p[0];
    add("Cisterna chyli", trunk, "", false, vec![sac]);
    let mut main = w.through(&duct, 0.0016);
    let k = main.p.len() as f32;
    main.r = (0..main.p.len()).map(|i| 0.0015 + 0.0004 * (i as f32 / k * 23.0).sin().abs() + 0.0003 * (i as f32 / k - 0.8).max(0.0) * 5.0).collect();
    let spine = main.p.clone();
    add("Thoracic duct", trunk, "", false, vec![main]);
    for (k, s) in ["l", "r"].into_iter().enumerate() {
        let mut t = trunks[k];
        t[4] = bottom;
        add("Lumbar lymphatic trunk", trunk, s, false, vec![w.through(&t, 0.0011)]);
    }
    add("Intestinal lymphatic trunk", trunk, "", false, vec![w.through(&[gather, mm(19.8, 1124.0, 22.0), mm(17.6, 1114.0, 11.6), trunks[0][2]], 0.0011)]);

    // Between the ribs, over the nodes beside the spine to the duct
    for s in ["l", "r"] {
        let f = if s == "l" { 1.0 } else { -1.0 };
        let post = w.of("Intercostal nodes", s);
        let mut v = vec![];
        for p in w.parts.iter().filter(|p| p.side == s && (p.name == "Posterior intercostal arteries" || p.name == "Second posterior intercostal artery" || p.name == "First posterior intercostal artery")) {
            for l in &p.lines {
                let road = Roads::new(std::iter::once(l));
                let (a, b) = (road.p[0], *road.p.last().unwrap());
                let mut q: Vec<(Vec3, f32)> = road.p.iter().copied().zip(road.r.iter().copied()).collect();
                if a.x * f < b.x * f || a.z < b.z && (a.x - b.x).abs() < 0.02 {
                    // from the front to the spine
                    q.reverse();
                }
                let end = q.iter().position(|x| x.0.x * f < 0.026 && x.0.z < 0.0).unwrap_or(q.len() - 1).max(2);
                let q = &q[..end + 1];
                if q.len() < 12 {
                    continue;
                }
                let way: Vec<Vec3> = q.iter().step_by(4).map(|(p, r)| *p - Vec3::Y * (r + 0.0014)).collect();
                let node = near(&post, *way.last().unwrap());
                let mut run = w.through(&cat(&[&way, &[node]]), 0.0004);
                let n = run.p.len() as f32;
                run.r.iter_mut().enumerate().for_each(|(i, r)| *r *= 0.75 + 0.4 * i as f32 / n);
                v.push(run);
            }
        }
        add("Intercostal lymphatic vessels", deep, s, false, v);
        // Each node hands on to the duct a little higher up
        let hand = post.iter().map(|b| {
            let to = near(&spine, Vec3::new(0.0, (b.y + 0.012).min(1.43), b.z + 0.01));
            w.through(&[*b, b.lerp(to, 0.55) + mm(0.0, 0.0, 3.0), to], 0.0005)
        });
        add("Intercostal lymphatic trunks", trunk, s, false, hand.collect());
    }
    let mut mid = vec![];
    for n in ["Prevertebral nodes", "Juxta-oesophageal nodes"] {
        let v = up(w.of(n, ""));
        mid.push(w.through(&v, 0.00045));
        v.iter().step_by(3).for_each(|b| mid.push(w.through(&[*b, near(&spine, *b + Vec3::Y * 0.010)], 0.0004)));
    }
    let heart = up(w.of("Lateral pericardial nodes", ""));
    let above = w.of("Superior diaphragmatic nodes", "");
    let brach = up(w.of("Brachiocephalic nodes", ""));
    let peri = up(w.of("Prepericardial nodes", ""));
    mid.push(w.through(&[above[3], above[1], above[0], heart[0], heart[1], heart[2], heart[3], mm(-36.0, 1330.0, 27.0), mm(-32.0, 1358.0, 29.0), peri[0]], 0.0005));
    mid.push(w.through(&[above[4], above[5], above[2], near(&spine, mm(-3.0, 1250.0, -20.0))], 0.00045));
    mid.push(w.through(&cat(&[&peri, &[brach[1], brach[2]]]), 0.0005));
    mid.push(w.through(&[brach[0], brach[2]], 0.0005));
    mid.push(w.through(&[w.of("Node of ligamentum arteriosum", "")[0], mm(22.0, 1396.0, 0.0), w.of("Paratracheal thoracic nodes", "l")[2]], 0.0005));
    mid.push(w.through(&[w.of("Node of arch of azygos vein", "")[0], lung_r[0]], 0.0005));
    add("Lymphatic vessels of mediastinum", deep, "", false, mid);
    // Up beside the breastbone and on into the trunk that comes from the lung
    let breast = up(l("Parasternal nodes"));
    let below: Vec<Vec3> = [1.110, 1.140, 1.170, 1.200, 1.225].iter().map(|y| level(w.parts, "Superior epigastric artery", "l", *y).0 + mm(-1.8, 0.0, 0.6)).collect();
    let above: Vec<Vec3> = [1.380, 1.397].iter().map(|y| level(w.parts, "Internal thoracic artery", "l", *y).0 + mm(-1.8, 0.0, 0.6)).collect();
    add("Parasternal lymphatic vessels", deep, "l", true, vec![w.through(&cat(&[&below, &breast, &above, &[mm(23.0, 1415.0, 17.0), mm(27.0, 1429.0, 5.0)]]), 0.0006)]);

    // ---- Arm and armpit ----
    let lateral = l("Lateral axillary nodes");
    let mut arm = grove(
        w,
        &Grove {
            along: &[
                "Brachial artery", "Radial artery", "Ulnar artery", "Deep palmar arch", "Superficial palmar arch", "Common palmar digital arteries", "Palmar metacarpal arteries", "Common interosseous artery", "Anterior interosseous artery", "Posterior interosseous artery",
                "Deep brachial artery", "Superior ulnar collateral artery",
            ],
            side: "l",
            nodes: &["Cubital nodes", "Brachial nodes"],
            into: lateral[1],
            apart: 0.026,
            most: 3,
            r: 0.00045,
        },
    );
    let brachial = l("Brachial nodes");
    let elbow = up(l("Supratrochlear nodes"));
    arm.push(w.through(&cat(&[&elbow, &[*brachial.last().unwrap()]]), 0.0006));
    add("Deep lymphatic vessels of upper limb", deep, "l", true, arm);
    let (front, back, centre, apex) = (up(l("Anterior axillary nodes")), up(l("Posterior axillary nodes")), up(l("Central axillary nodes")), up(l("Apical axillary nodes")));
    let clav = up(l("Infraclavicular nodes"));
    let gate = mm(86.0, 1407.5, -0.5);
    let mut pit = vec![
        w.through(&cat(&[&front[1..], &[centre[1]]]), 0.0007),
        w.through(&[front[0], front[1]], 0.0006),
        w.through(&cat(&[&[mm(138.0, 1277.0, -31.0)], &back, &[centre[0]]]), 0.0007),
        w.through(&[lateral[1], lateral[0], centre[1]], 0.0007),
        w.through(&[lateral[0], mm(135.0, 1373.0, 4.0), apex[0]], 0.0006),
        w.through(&[centre[0], centre[1], mm(122.0, 1368.0, -8.0), apex[0], apex[1]], 0.0008),
        w.through(&[front[4], mm(113.0, 1364.0, 6.0), apex[0]], 0.0005),
        w.through(&[apex[1], gate], 0.0009),
        w.through(&cat(&[&clav, &[gate]]), 0.0006),
        w.through(&[clav[1], apex[1]], 0.0005),
    ];
    let pect = up(l("Interpectoral nodes"));
    pit.push(w.through(&[pect[0], pect[2], pect[4], mm(112.0, 1368.0, 18.0), clav[1]], 0.0005));
    pit.push(w.through(&[pect[1], pect[3], pect[4]], 0.0005));
    add("Axillary lymphatic plexus", deep, "l", true, pit);

    // ---- Head and neck ----
    let digastric = l("Jugulodigastric node")[0];
    let high = l("Lateral superior jugular node");
    let ant = l("Anterior inferior jugular nodes");
    let lowest = l("Inferior deep lateral cervical nodes");
    let sup = l("Supraclavicular nodes");
    let (ear, par, inside, below) = (l("Pre-auricular nodes"), l("Superficial parotid nodes"), l("Intraglandular parotid nodes"), l("Infra-auricular nodes"));
    let (mast, occ, ext) = (l("Mastoid nodes"), l("Occipital nodes"), l("Superficial lateral cervical nodes"));
    let (jaw, chin, mand, cheek, nose) = (up(l("Submandibular nodes")), l("Submental nodes"), l("Mandibular node"), l("Bucinator node"), l("Nasolabial node"));
    let (thy, pre, tra, fore) = (l("Thyroid nodes"), l("Pretracheal nodes"), l("Paratracheal cervical nodes"), l("Superficial anterior cervical nodes"));
    let ret = l("Retropharyngeal nodes");
    let tonsil = w.parts.iter().find(|p| p.name == "Palatine tonsil" && p.side != "r").map(|p| p.pos.iter().sum::<Vec3>() / p.pos.len() as f32).unwrap();
    let mut neck = vec![
        w.through(&cat(&[&[digastric], &high, &[ant[0], ant[1]], &lowest[..1], &[lowest[2]]]), 0.0009),
        w.through(&cat(&[&[high[3]], &ant[..1], &ant[2..], &[lowest[0]]]), 0.0007),
        w.through(&[digastric, mm(38.0, 1505.0, -3.0), mm(37.5, 1480.0, 2.0), mm(37.0, 1452.0, 7.0), lowest[1]], 0.0007),
        w.through(&[ret[0], ret[1], high[0]], 0.0005),
        w.through(&[tonsil, digastric], 0.0005),
        w.over(&[ear[0], ear[2], mm(62.0, 1570.0, 14.0), par[0]], 0.0005),
        w.through(&[par[0], par[1], par[2], digastric], 0.0006),
        w.through(&cat(&[&inside, &[mm(44.0, 1536.0, 14.0), digastric]]), 0.0005),
        w.over(&[below[0], below[1], mm(52.0, 1536.0, 1.0), mm(48.0, 1510.0, -2.0), ext[0]], 0.0005),
        w.through(&[mast[0], mast[2], mast[3], mm(46.0, 1540.0, -5.0), digastric], 0.0006),
        w.over(&[mast[1], mast[4], mm(54.0, 1525.0, -14.0), mm(50.0, 1500.0, -12.0), ext[1]], 0.0005),
        w.over(&[occ[0], occ[1], mm(44.0, 1565.0, -64.0), mm(50.0, 1535.0, -40.0), mm(52.0, 1500.0, -22.0), ext[2]], 0.0005),
        w.through(&cat(&[&ext, &[mm(52.0, 1428.0, 4.0), sup[3], sup[1]]]), 0.0006),
        w.through(&[sup[0], sup[1], lowest[2]], 0.0006),
        w.through(&[sup[2], sup[1]], 0.0005),
        w.over(&[nose[0], cheek[1], cheek[2], mand[0], mand[2], *jaw.last().unwrap()], 0.0005),
        w.through(&[cheek[0], cheek[2]], 0.0004),
        w.over(&[mand[1], jaw[1]], 0.0004),
        w.through(&[ear[1], ear[2]], 0.0004),
        w.through(&jaw, 0.0006),
        w.through(&[*jaw.last().unwrap(), mm(31.0, 1504.0, 44.0), mm(33.0, 1513.0, 24.0), digastric], 0.0007),
        w.through(&[chin[0], chin[1], chin[2], mm(18.0, 1497.0, 34.0), mm(27.0, 1500.0, 20.0), high[2]], 0.0005),
        w.through(&[fore[0], fore[1], fore[2], mm(21.0, 1417.0, 36.0), sup[2]], 0.0005),
        w.through(&[thy[0], thy[1], pre[0], pre[1], pre[2], ant[4]], 0.0005),
        w.through(&[tra[0], tra[1], tra[2], mm(20.0, 1420.0, 8.0), lowest[3]], 0.0005),
        w.through(&[thy[0], mm(21.0, 1484.0, 17.0), high[4]], 0.0004),
    ];
    neck.push(w.through(&[lowest[3], lowest[2]], 0.0006));
    add("Deep lymphatic vessels of head and neck", deep, "l", true, neck);

    // ---- The last stretch, one for each side ----
    let angle = *spine.last().unwrap();
    let mouth = |s: &str| if s == "l" { spine[spine.len() - 4] } else { mm(-35.0, 1424.0, 12.0) };
    add("Right lymphatic duct", trunk, "", false, vec![w.through(&[mouth("r"), mm(-34.4, 1419.0, 14.6), Vec3::new(-angle.x - 0.0004, angle.y - 0.001, angle.z)], 0.0013)]);
    for s in ["l", "r"] {
        let m = Vec3::new(if s == "l" { 1.0 } else { -1.0 }, 1.0, 1.0);
        add("Jugular lymphatic trunk", trunk, s, false, vec![w.through(&[lowest[2] * m, lowest[2].lerp(mouth(s) * m, 0.5) * m + mm(0.0, 1.0, -0.6), mouth(s)], 0.0011)]);
        let along: Vec<Vec3> = [(80.0, 1413.0, 1.0), (68.0, 1418.0, 4.0), (55.0, 1420.5, 6.4), (45.0, 1421.5, 8.6)].map(|(x, y, z)| mm(x, y, z) * m).into();
        add("Subclavian lymphatic trunk", trunk, s, false, vec![w.through(&cat(&[&[gate * m], &along, &[mouth(s)]]), 0.0011)]);
        let mut wind = vec![if s == "l" { lung_l[0] } else { lung_r[0] }];
        wind.extend(up(w.of("Paratracheal thoracic nodes", s)));
        wind.extend([mm(18.0, 1426.0, 3.0) * m, mm(27.0, 1429.0, 5.0) * m, mouth(s)]);
        let mut v = vec![w.through(&wind, 0.0009)];
        if s == "r" {
            v.push(w.through(&[brach[2], mm(-28.0, 1412.0, 6.0), mm(-31.0, 1421.0, 8.0), mouth(s)], 0.0006));
        }
        add("Bronchomediastinal lymphatic trunk", trunk, s, false, v);
    }
    sets
}

pub fn build(parts: &mut Vec<Part>, sheet: &Sheet) {
    mend(parts);
    let some = |f: &dyn Fn(&Part) -> bool| fold(parts, f).0;
    let skin = Bvh::new(some(&|p| p.sys == sys("skin")));
    let mut bone = vec![];
    for p in parts.iter().filter(|p| p.sys == sys("bone")) {
        for t in &p.tri {
            let q = t.map(|i| p.pos[i as usize]);
            bone.push(q.map(Vec3A::from));
            if p.mirrored {
                bone.push([q[0], q[2], q[1]].map(|q| Vec3A::new(-q.x, q.y, q.z)));
            }
        }
    }
    let face: Vec<Vec3> = bone.iter().map(|t: &[Vec3A; 3]| Vec3::from((t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero())).collect();
    let bone = Bvh::new(bone);
    let crowd = Crowd::new(parts.iter().filter(|p| p.sys == sys("artery") || p.sys == sys("vein")).flat_map(|p| {
        p.lines.iter().flat_map(|l| {
            let twin = p.mirrored.then(|| l.iter().map(|q| Pt { p: q.p * Vec3::new(-1.0, 1.0, 1.0), ..*q }).collect());
            std::iter::once(l.clone()).chain(twin)
        })
    }));
    swell(parts, &crowd, &bone, &face, &skin);
    let sets = {
        let w = World { beads: beads(parts), crowd, bone, face, sheet, parts };
        let (mut a, b) = rayon::join(|| surface(&w, &skin), || deep(&w));
        a.extend(b);
        a
    };
    for s in sets.into_iter().filter(|s| !s.runs.is_empty()) {
        let lines: Vec<Vec<Pt>> = s
            .runs
            .into_iter()
            .map(|r| {
                let l: Vec<Pt> = (0..r.p.len()).map(|i| Pt { p: r.p[i], r: r.r[i], skin: r.skin.get(i).copied().unwrap_or_default(), ..Default::default() }).collect();
                thin(&l, 0.0003)
            })
            .collect();
        println!("  {:50} {:1} {:4} vessels {:5} points", s.name, s.side, lines.len(), lines.iter().map(|l| l.len()).sum::<usize>());
        parts.push(Part {
            name: s.name.into(),
            side: s.side.into(),
            path: [s.group, "Lymphatic vessels", "Lymphatic system"].map(|s| s.to_string()).into(),
            sys: sys("lymph"),
            mat: if s.group.starts_with("Superficial") { mat::LYMPHATIC } else { mat::DUCT },
            mirrored: s.twin,
            lines,
            ..Default::default()
        });
    }
}
