//! Vessel and nerve graph: distance from the heart or the motor cortex along the tree.
//!
//! The source atlas stores every vessel and nerve as a loose centreline. Here the loose ends
//! are joined to their nearest neighbours (smallest gap first, as in Kruskal's algorithm) and
//! a shortest-path search from the heart or brain gives each point its distance and its
//! upstream neighbour, so the client can animate a pulse or trace one signal to its source.
use crate::{Part, Skin, bvh::Bvh, classify::{mat, sys}, rig::Rig};
use glam::{Vec3, Vec3A};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default, Clone, Copy)]
pub struct Pt {
    pub p: Vec3,
    pub r: f32,
    pub skin: Skin,
    /// metres from the heart (vessels) or motor cortex (nerves)
    pub tau: f32,
    /// upstream point, as an index into the concatenation of all lines (-1 at a root)
    pub up: i32,
}

pub const GROUPS: [&str; 7] = ["artery", "pulmonary artery", "vein", "pulmonary vein", "portal vein", "nerve", "sympathetic"];

pub fn group(p: &Part) -> usize {
    let lung = p.name.contains("lung") || p.name.contains("ulmonary");
    if p.sys == sys("artery") {
        lung as usize
    } else if p.sys == sys("vein") {
        if lung {
            3
        } else if ["Hepatic portal vein", "mesenteric vein", "Splenic vein", "colic vein", "gastro-omental vein", "Sigmoid veins"].iter().any(|n| p.name.contains(n)) {
            4
        } else {
            2
        }
    } else if p.name.contains("ympathetic") {
        6
    } else {
        5
    }
}

/// Drop points that add neither bend nor taper.
pub fn thin(l: &[Pt], tol: f32) -> Vec<Pt> {
    fn go(l: &[Pt], a: usize, b: usize, tol: f32, keep: &mut [bool]) {
        if b <= a + 1 {
            return;
        }
        let d = l[b].p - l[a].p;
        let mut m = (0f32, a);
        for i in a + 1..b {
            let t = ((l[i].p - l[a].p).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let e = (l[a].p + d * t).distance(l[i].p) + 0.7 * (l[a].r + (l[b].r - l[a].r) * t - l[i].r).abs();
            if e > m.0 {
                m = (e, i);
            }
        }
        if m.0 > tol || d.length() > 0.045 {
            let i = if m.0 > tol { m.1 } else { (a + b) / 2 };
            keep[i] = true;
            go(l, a, i, tol, keep);
            go(l, i, b, tol, keep);
        }
    }
    let n = l.len();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    go(l, 0, n - 1, tol, &mut keep);
    l.iter().zip(keep).filter(|x| x.1).map(|x| *x.0).collect()
}

struct Line {
    part: usize,
    group: usize,
    pts: Vec<Pt>,
}

fn find(u: &mut [usize], mut i: usize) -> usize {
    while u[i] != i {
        u[i] = u[u[i]];
        i = u[i];
    }
    i
}

pub fn solve(parts: &mut [Part], rg: &Rig) {
    let mut lines: Vec<Line> = vec![];
    for (i, p) in parts.iter().enumerate() {
        if !p.lines.is_empty() && p.name != TWIG && ["artery", "vein", "nerve"].iter().any(|s| sys(s) == p.sys) {
            let g = group(p);
            lines.extend(p.lines.iter().filter(|l| l.len() > 1).map(|l| Line { part: i, group: g, pts: l.clone() }));
        }
    }
    // Links between lines, joining components smallest gap first
    let mut links: Vec<((usize, usize), (usize, usize), f32)> = vec![];
    for g in 0..GROUPS.len() {
        let ids: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].group == g).collect();
        let mut cand = vec![];
        for &a in &ids {
            let n = lines[a].pts.len();
            for e in [0, n - 1] {
                let p = lines[a].pts[e].p;
                for &b in ids.iter().filter(|&&b| b != a) {
                    let (mut m, mut at) = (f32::MAX, 0);
                    for (k, q) in lines[b].pts.iter().enumerate() {
                        let d = q.p.distance(p) - q.r * 0.9;
                        if d < m {
                            (m, at) = (d, k);
                        }
                    }
                    cand.push((m.max(0.0), a, e, b, at));
                }
            }
        }
        cand.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut uf: Vec<usize> = (0..lines.len()).collect();
        let mut wide = vec![];
        for (gap, a, e, b, at) in cand {
            if gap > 0.030 {
                break;
            }
            let (x, y) = (find(&mut uf, a), find(&mut uf, b));
            if x != y {
                uf[x] = y;
                links.push(((a, e), (b, at), gap));
                if gap > 0.012 {
                    wide.push(format!("{}~{} {:.0}mm", parts[lines[a].part].name, parts[lines[b].part].name, gap * 1e3));
                }
            }
        }
        let mut c: Vec<usize> = ids.iter().map(|&i| find(&mut uf, i)).collect();
        c.sort_unstable();
        c.dedup();
        println!("  {:16} lines {:4} trees {} wide joins {}: {}", GROUPS[g], ids.len(), c.len(), wide.len(), wide.join("; "));
    }
    // Pull loose ends onto the vessel they spring from
    let mut shift = vec![0usize; lines.len()];
    for l in 0..links.len() {
        let ((a, e), (b, at), gap) = links[l];
        if gap < 0.010 && lines[a].pts[e].p.distance(lines[b].pts[at].p) > 1e-4 {
            let mut q = lines[b].pts[at];
            q.r = q.r.min(lines[a].pts[e].r);
            if e == 0 {
                lines[a].pts.insert(0, q);
                shift[a] += 1;
                for m in links.iter_mut() {
                    if m.0.0 == a && m.0.1 > 0 {
                        m.0.1 += 1;
                    }
                    if m.1.0 == a {
                        m.1.1 += 1;
                    }
                }
            } else {
                lines[a].pts.push(q);
                let n = lines[a].pts.len() - 1;
                for m in links.iter_mut() {
                    if m.0.0 == a && m.0.1 == e {
                        m.0.1 = n;
                    }
                }
            }
        }
    }
    let mut base = vec![0usize];
    for l in &lines {
        base.push(base.last().unwrap() + l.pts.len());
    }
    let n = *base.last().unwrap();
    let mut adj: Vec<Vec<(u32, f32)>> = vec![vec![]; n];
    let mut edge = |a: usize, b: usize, w: f32| {
        adj[a].push((b as u32, w));
        adj[b].push((a as u32, w));
    };
    for (i, l) in lines.iter().enumerate() {
        for k in 1..l.pts.len() {
            edge(base[i] + k - 1, base[i] + k, l.pts[k].p.distance(l.pts[k - 1].p));
        }
    }
    for &((a, e), (b, at), _) in &links {
        edge(base[a] + e, base[b] + at, lines[a].pts[e].p.distance(lines[b].pts[at].p) + 1e-5);
    }

    // Sources
    let mid = |n: &str| {
        let p = parts.iter().find(|p| p.name == n && !p.pos.is_empty()).unwrap_or_else(|| panic!("no {n}"));
        p.pos.iter().sum::<Vec3>() / p.pos.len() as f32
    };
    let mut seed: Vec<(usize, f32)> = vec![];
    let mut near = |names: &[&str], c: Vec3, t: f32| {
        for name in names {
            let mut best = (f32::MAX, 0);
            for (i, l) in lines.iter().enumerate().filter(|(_, l)| parts[l.part].name == *name) {
                for k in [0, l.pts.len() - 1] {
                    let d = l.pts[k].p.distance(c);
                    if d < best.0 {
                        best = (d, base[i] + k);
                    }
                }
            }
            if best.0 < f32::MAX {
                seed.push((best.1, t));
            }
        }
    };
    let (lv, ra, la, pt) = (mid("Left ventricle"), mid("Right atrium"), mid("Left atrium"), mid("Pulmonary trunk"));
    let liver = mid("Liver");
    near(&["Ascending aorta"], lv, 0.0);
    near(&["Bifurcation of pulmonary trunk"], pt, 0.0);
    near(&["Superior vena cava", "Inferior vena cava (thoracic part)", "Coronary sinus"], ra, 0.0);
    near(&["Right superior pulmonary vein", "Right inferior pulmonary vein", "Left superior pulmonary vein", "Left inferior pulmonary vein"], la, 0.0);
    near(&["Hepatic portal vein"], liver, 0.16);
    let top = parts.iter().filter(|p| p.name == "White matter of spinal cord").flat_map(|p| &p.pos).map(|p| p.y).fold(0.0, f32::max);
    let cns = Bvh::new(
        parts
            .iter()
            .filter(|p| p.sys == sys("brain") && p.mat == mat::BRAIN && p.name != "Spinal ganglion" && !p.name.contains("trunk"))
            .flat_map(|p| p.tri.iter().map(|t| t.map(|i| Vec3A::from(p.pos[i as usize]))))
            .collect(),
    );
    for (i, l) in lines.iter().enumerate().filter(|(_, l)| l.group == 5) {
        for k in [0, l.pts.len() - 1] {
            let q = l.pts[k].p;
            if cns.distance(q.into(), 0.004) < 0.004 {
                seed.push((base[i] + k, 0.14 + (top - q.y).max(0.0)));
            }
        }
    }
    // One entry per disconnected remainder: the end closest to what is already supplied
    let mut tau = vec![f32::MAX; n];
    let mut up = vec![-1i32; n];
    let run = |seed: &[(usize, f32)], tau: &mut Vec<f32>, up: &mut Vec<i32>| {
        let mut h: BinaryHeap<(Reverse<u64>, usize)> = BinaryHeap::new();
        for &(i, t) in seed {
            if t < tau[i] {
                tau[i] = t;
                h.push((Reverse((t * 1e7) as u64), i));
            }
        }
        while let Some((Reverse(d), i)) = h.pop() {
            if d > (tau[i] * 1e7) as u64 {
                continue;
            }
            for &(j, w) in &adj[i] {
                let j = j as usize;
                if tau[i] + w < tau[j] - 1e-6 {
                    tau[j] = tau[i] + w;
                    up[j] = i as i32;
                    h.push((Reverse((tau[j] * 1e7) as u64), j));
                }
            }
        }
    };
    run(&seed, &mut tau, &mut up);
    let mut orphans = vec![];
    for i in 0..lines.len() {
        if tau[base[i]] == f32::MAX {
            orphans.push(parts[lines[i].part].name.clone());
            // Start from the thicker end
            let l = &lines[i].pts;
            let k = if l[0].r >= l[l.len() - 1].r { 0 } else { l.len() - 1 };
            run(&[(base[i] + k, 0.2)], &mut tau, &mut up);
        }
    }
    orphans.sort();
    orphans.dedup();
    println!("  seeds {} unreached: {}", seed.len(), orphans.join("; "));

    // Match skinning where a branch leaves its parent, parents first
    let mut order: Vec<usize> = (0..lines.len()).collect();
    let entry = |i: usize| (base[i]..base[i + 1]).min_by(|&a, &b| tau[a].total_cmp(&tau[b])).unwrap();
    order.sort_by(|&a, &b| tau[entry(a)].total_cmp(&tau[entry(b)]));
    let line_of = |g: usize| base.partition_point(|&b| b <= g) - 1;
    for i in order {
        let e = entry(i);
        if up[e] >= 0 {
            let q = up[e] as usize;
            let o = line_of(q);
            if o != i {
                let s = lines[o].pts[q - base[o]].skin;
                let k = e - base[i];
                let len = lines[i].pts.len();
                for m in 0..len {
                    let d = (tau[base[i] + m] - tau[e]) / 0.03;
                    if d < 1.0 {
                        let f = 1.0 - d.max(0.0);
                        lines[i].pts[m].skin = blend(&lines[i].pts[m].skin, &s, f * f * (3.0 - 2.0 * f));
                    }
                }
                lines[i].pts[k].skin = s;
            }
        }
    }
    // Renumber to the concatenated order the writer uses
    for p in parts.iter_mut() {
        if p.name != TWIG && ["artery", "vein", "nerve"].iter().any(|s| sys(s) == p.sys) {
            p.lines.clear();
        }
    }
    let first: Vec<usize> = {
        // the writer walks parts in order; other curve parts (ducts, bronchi) sit in between
        let mut at = vec![0usize; lines.len()];
        let mut by: Vec<Vec<usize>> = vec![vec![]; parts.len()];
        for (i, l) in lines.iter().enumerate() {
            by[l.part].push(i);
        }
        let mut c = 0;
        for (i, p) in parts.iter().enumerate() {
            for &l in &by[i] {
                at[l] = c;
                c += lines[l].pts.len();
            }
            c += p.lines.iter().map(|l| l.len()).sum::<usize>();
        }
        at
    };
    for i in 0..lines.len() {
        let mut l = std::mem::take(&mut lines[i].pts);
        for (k, q) in l.iter_mut().enumerate() {
            q.tau = tau[base[i] + k];
            let u = up[base[i] + k];
            q.up = if u < 0 { -1 } else { let o = line_of(u as usize); (first[o] + u as usize - base[o]) as i32 };
        }
        parts[lines[i].part].lines.push(l);
    }
    for p in parts.iter_mut().filter(|p| p.sys == sys("organ") || p.name == TWIG) {
        for l in &mut p.lines {
            l.iter_mut().for_each(|q| q.up = -1);
        }
    }
    let _ = rg;
}

fn blend(a: &Skin, b: &Skin, f: f32) -> Skin {
    let mut v: Vec<(usize, f32)> = vec![];
    for (s, f) in [(a, 1.0 - f), (b, f)] {
        for k in 0..4 {
            if s.w[k] > 0.0 {
                match v.iter_mut().find(|x| x.0 == s.j[k] as usize) {
                    Some(x) => x.1 += s.w[k] * f,
                    None => v.push((s.j[k] as usize, s.w[k] * f)),
                }
            }
        }
    }
    crate::top4(v)
}

/// The last centimetres from a named nerve into a muscle. The client reshapes this line for
/// whichever muscle is being shown.
pub const TWIG: &str = "Motor branch";

/// Nerves the source atlas lacks, laid along their textbook course over landmarks that it has.
pub fn supplement(parts: &mut Vec<Part>) {
    let flip = |s: f32| Vec3::new(s, 1.0, 1.0);
    if let Some(p) = parts.iter_mut().find(|p| p.name == "Cauda equina") {
        // drawn with its right half only
        let twin: Vec<Vec<Pt>> = p.lines.iter().filter(|l| l.iter().any(|q| q.p.x.abs() > 0.008)).map(|l| l.iter().map(|q| Pt { p: q.p * flip(-1.0), ..*q }).collect()).collect();
        p.lines.extend(twin);
    }
    let mesh = |n: &str| parts.iter().find(|p| p.name == n && p.side != "r" && p.sys == sys("muscle")).map(|p| p.pos.clone()).unwrap_or_default();
    let line = |v: &[Vec3], r: f32| -> Vec<Pt> { thin(&smooth_path(v, 0.004).into_iter().map(|p| Pt { p, r, ..Default::default() }).collect::<Vec<_>>(), 0.00014) };
    let mut roots: Vec<Vec3> = parts
        .iter()
        .find(|p| p.name == "Anterior root of spinal nerve")
        .map(|p| p.lines.iter().map(|l| if l[0].p.x > l[l.len() - 1].p.x { l[0].p } else { l[l.len() - 1].p }).collect())
        .unwrap_or_default();
    roots.sort_by(|a, b| b.y.total_cmp(&a.y));
    let (c3, c4, c5) = (roots[1], roots[2], roots[3]);
    let scal = mesh("Scalenus anterior muscle");
    let front = |v: &[Vec3], y: f32| {
        let s: Vec<Vec3> = v.iter().copied().filter(|p| (p.y - y).abs() < 0.005).collect();
        let x = s.iter().map(|p| p.x).sum::<f32>() / s.len().max(1) as f32;
        Vec3::new(x, y, s.iter().map(|p| p.z).fold(f32::MIN, f32::max) + 0.0015)
    };
    let heart: Vec<Vec3> = parts.iter().filter(|p| p.sys == sys("heart")).flat_map(|p| p.pos.iter().copied()).collect();
    let dome = mesh("Diaphragm");
    let mut made: Vec<(&str, &str, bool, Vec<Vec<Pt>>)> = vec![];
    for (side, s) in [("l", 1.0f32), ("r", -1.0)] {
        let (a, b, c) = (front(&scal, 1.478), front(&scal, 1.452), front(&scal, 1.428) - Vec3::X * 0.008);
        let mut v = vec![c4 * flip(s), a * flip(s), b * flip(s), c * flip(s), Vec3::new(s * 0.036, 1.392, 0.008), Vec3::new(s * 0.040, 1.362, 0.012)];
        let mut y = 1.335;
        while y > 1.236 {
            // along the side of the heart, just outside it
            let e = heart.iter().filter(|p| (p.y - y).abs() < 0.006 && p.z > 0.0 && p.z < 0.045).map(|p| p.x * s).fold(0.028, f32::max);
            v.push(Vec3::new(s * (e + 0.004), y, 0.022));
            y -= 0.024;
        }
        let last = *v.last().unwrap();
        let top = |x: f32, z: f32| dome.iter().filter(|p| (p.x - x).abs() < 0.010 && (p.z - z).abs() < 0.010).map(|p| p.y).fold(f32::MIN, f32::max);
        let land = Vec3::new(last.x, top(last.x, 0.022).min(1.24) + 0.001, 0.022);
        v.push(land);
        let mut l = vec![line(&v, 0.0006), line(&[c3 * flip(s), (a + Vec3::Y * 0.006) * flip(s)], 0.0004), line(&[c5 * flip(s), b.lerp(a, 0.4) * flip(s)], 0.0004)];
        for (dx, dz) in [(0.028, 0.012), (0.012, 0.040), (0.018, -0.036)] {
            let run: Vec<Vec3> = (0..=5).map(|k| { let t = k as f32 / 5.0; let (x, z) = (land.x + s * dx * t, land.z + dz * t); let y = top(x, z); Vec3::new(x, if k == 0 || y < 1.0 { land.y } else { y + 0.001 }, z) }).collect();
            l.push(line(&run, 0.00035));
        }
        made.push(("Phrenic nerve", side, false, l));
    }
    let glut = mesh("Gluteus maximus muscle");
    let sci = parts.iter().find(|p| p.name == "Sciatic nerve").map(|p| p.lines.iter().flatten().map(|q| q.p).min_by(|a, b| (a.y - 0.902).abs().total_cmp(&(b.y - 0.902).abs())).unwrap());
    if let Some(a) = sci {
        // the deep face of gluteus maximus looks forward
        let deep = |x: f32, y: f32| Vec3::new(x, y, glut.iter().filter(|p| (p.x - x).abs() < 0.008 && (p.y - y).abs() < 0.008).map(|p| p.z).fold(f32::MIN, f32::max).clamp(-0.09, -0.02) - 0.003);
        let hub = a.lerp(deep(a.x + 0.010, a.y - 0.020), 0.72);
        let mut l = vec![line(&[a, a.lerp(hub, 0.5) - Vec3::Z * 0.002, hub], 0.0006)];
        for (x, y) in [(0.090, 0.900), (0.098, 0.850), (0.078, 0.812), (0.050, 0.835)] {
            let e = deep(x, y);
            l.push(line(&[hub, hub.lerp(e, 0.5) + Vec3::Z * 0.001, e], 0.0004));
        }
        made.push(("Inferior gluteal nerve", "l", true, l));
    }
    let lev = mesh("Levator scapulae");
    let core = |y: f32| {
        let v: Vec<Vec3> = lev.iter().copied().filter(|p| (p.y - y).abs() < 0.005).collect();
        v.iter().sum::<Vec3>() / v.len().max(1) as f32
    };
    let (e3, e4) = (core(1.482), core(1.468));
    made.push(("Muscular branches of cervical plexus", "l", true, vec![line(&[c3, c3.lerp(e3, 0.5) + Vec3::new(0.004, 0.0, 0.004), e3], 0.0004), line(&[c4, c4.lerp(e4, 0.5) + Vec3::new(0.004, 0.0, 0.004), e4], 0.0004)]));
    made.push((TWIG, "l", true, vec![(0..24).map(|k| Pt { p: Vec3::new(0.0005, 1.10 + 0.001 * k as f32, -0.030), r: 0.0005, up: -1, ..Default::default() }).collect()]));
    for (name, side, mirrored, lines) in made {
        println!("  added {name} {side}: {} lines, {} points", lines.len(), lines.iter().map(|l| l.len()).sum::<usize>());
        parts.push(Part { name: name.into(), side: side.into(), path: vec!["Peripheral nervous system".into()], sys: sys("nerve"), mat: mat::NERVE, mirrored, lines, ..Default::default() });
    }
}

/// The descending motor pathway to one side of the body: motor cortex of the opposite
/// hemisphere, internal capsule, cerebral peduncle, pyramid, crossing, lateral column.
/// Three starting points follow the motor map: leg near the midline, arm, then face.
pub fn motor_pathway(parts: &mut Vec<Part>, rg: &Rig) {
    let get = |n: &str, s: &str| parts.iter().find(|p| p.name == n && (p.side == s || p.side.is_empty()) && !p.pos.is_empty());
    let mean = |v: &[Vec3]| v.iter().sum::<Vec3>() / v.len().max(1) as f32;
    let (Some(gyrus), Some(ped), Some(pyr), Some(put), Some(tha)) = (get("Precentral gyrus", "l"), get("Base of peduncle", "l"), get("Pyramid of medulla oblongata", "l"), get("Globus pallidus", "l"), get("Thalamus", "l")) else {
        println!("  motor pathway: landmarks missing");
        return;
    };
    let Some(tract) = get("Lateral corticospinal tract", "l") else {
        println!("  motor pathway: no lateral corticospinal tract");
        return;
    };
    let m = Vec3::new(-1.0, 1.0, 1.0);
    let capsule = (mean(&put.pos) + mean(&tha.pos)) * 0.5;
    let peduncle = mean(&ped.pos);
    let (lo, hi) = pyr.pos.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    let slice = |v: &[Vec3], y: f32, h: f32| {
        let s: Vec<Vec3> = v.iter().copied().filter(|p| (p.y - y).abs() < h).collect();
        (!s.is_empty()).then(|| mean(&s))
    };
    let (tlo, thi) = tract.pos.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    let mut cord = vec![];
    let mut y = thi - 0.004;
    while y > tlo {
        if let Some(c) = slice(&tract.pos, y, 0.006) {
            cord.push(c);
        }
        y -= 0.012;
    }
    // cortex targets along the crown of the gyrus
    let (gx0, gx1) = gyrus.pos.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
    let crown = |f: f32| {
        let x = gx0 + (gx1 - gx0) * f;
        let s: Vec<Vec3> = gyrus.pos.iter().copied().filter(|p| (p.x - x).abs() < 0.004).collect();
        s.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(mean(&gyrus.pos)) - Vec3::Y * 0.003
    };
    let mut lines = vec![];
    for f in [0.12f32, 0.48, 0.86] {
        let c = crown(f);
        let mut v = vec![c * m, (c.lerp(capsule, 0.45) + Vec3::new(0.004, 0.004, 0.0)) * m, capsule * m, peduncle * m];
        for t in [0.95f32, 0.5, 0.1] {
            if let Some(c) = slice(&pyr.pos, lo + (hi - lo) * t, 0.004) {
                v.push(c * m);
            }
        }
        v.push(Vec3::new(0.0, (lo + cord[0].y) * 0.5, (v.last().unwrap().z + cord[0].z) * 0.5));
        v.extend(&cord);
        let v = smooth_path(&v, 0.004);
        let mut s = 0.0;
        let l: Vec<Pt> = (0..v.len())
            .map(|i| {
                if i > 0 {
                    s += v[i].distance(v[i - 1]);
                }
                Pt { p: v[i], r: 0.0009, tau: s, up: i as i32 - 1, ..Default::default() }
            })
            .collect();
        lines.push(l);
    }
    println!("  motor pathway: {} points, cortex to decussation {:.3} m, cord ends at y {:.3}", lines.iter().map(|l| l.len()).sum::<usize>(), lines[1].iter().find(|p| p.p.x > 0.0).map_or(0.0, |p| p.tau), tlo);
    let _ = rg;
    parts.push(Part {
        name: "Corticospinal tract".into(),
        side: "l".into(),
        path: vec!["Pyramidal tract".into(), "Central nervous system".into()],
        sys: sys("nerve"),
        mat: mat::NERVE,
        mirrored: true,
        lines,
        ..Default::default()
    });
}

/// Catmull-Rom through the points, resampled at roughly equal steps.
fn smooth_path(v: &[Vec3], step: f32) -> Vec<Vec3> {
    let g = |i: isize| v[i.clamp(0, v.len() as isize - 1) as usize];
    let mut o = vec![v[0]];
    for i in 0..v.len() as isize - 1 {
        let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
        let n = (b.distance(c) / step).ceil().max(1.0) as usize;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            o.push(0.5 * ((2.0 * b) + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    o
}
