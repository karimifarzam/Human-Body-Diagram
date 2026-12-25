//! Organs that surgeons take out in pieces, cut into those pieces.
//!
//! The liver's eight segments follow the planes through its large veins. The model has no veins inside
//! the liver, so the planes run through the landmarks they are known by: the lower vena cava, the
//! gallbladder, the notch of the round ligament and the place where the portal vein enters.
use crate::steady::HashMap;
use crate::flow::{Pt, blend};
use crate::{Part, SYS, Skin, bvh::Bvh, geom};
use glam::{Vec2, Vec3, Vec3A};

/// The piece to cut, the name of what comes off, a point on the plane, and the direction what comes off lies in
type Cut = (&'static str, &'static str, [f32; 3], [f32; 3]);

struct Organ {
    name: &'static str,
    side: &'static str,
    /// what is left once everything else is off
    rest: &'static str,
    /// the pieces are structures of their own, not parts of one organ
    own: bool,
    /// a pipe, which stays open where it is cut
    pipe: bool,
    cuts: &'static [Cut],
}

const STOMACH: &[Cut] = &[
    ("Body of stomach", "Fundus of stomach", [0.05, 1.206, 0.0], [0.0, 1.0, 0.0]),
    ("Body of stomach", "Pyloric part of stomach", [0.016, 1.147, 0.03], [-0.937, -0.349, 0.0]),
];

const ORGANS: &[Organ] = &[
    // The source calls the rectum and the anal canal "sigmoid colon", and the real one is part of its "descending colon"
    Organ { name: "Sigmoid colon", side: "", rest: "Rectum", own: true, pipe: true, cuts: &[("Rectum", "Anal canal", [0.0, 0.831, 0.0], [0.0, -1.0, 0.0])] },
    Organ { name: "Descending colon", side: "", rest: "Descending colon", own: true, pipe: true, cuts: &[("Descending colon", "Sigmoid colon", [0.09, 0.972, 0.0], [0.0, -1.0, 0.0])] },
    Organ { name: "Ascending colon", side: "", rest: "Ascending colon", own: true, pipe: true, cuts: &[("Ascending colon", "Caecum", [-0.087, 0.974, 0.0], [0.0, -1.0, 0.0])] },
    Organ { name: "Stomach", side: "", rest: "Body of stomach", own: false, pipe: true, cuts: STOMACH },
    Organ { name: "Mucosa of stomach", side: "", rest: "Body of stomach", own: false, pipe: true, cuts: STOMACH },
    Organ {
        name: "Thyroid gland",
        side: "",
        rest: "Isthmus of thyroid gland",
        own: false,
        pipe: false,
        cuts: &[("Isthmus of thyroid gland", "Left lobe of thyroid gland", [0.006, 0.0, 0.0], [1.0, 0.0, 0.0]), ("Isthmus of thyroid gland", "Right lobe of thyroid gland", [-0.006, 0.0, 0.0], [-1.0, 0.0, 0.0])],
    },
    Organ {
        name: "Pancreas",
        side: "",
        rest: "Body of pancreas",
        own: false,
        pipe: false,
        // The head ends at the left edge of the superior mesenteric vein
        cuts: &[("Body of pancreas", "Head of pancreas", [-0.002, 1.122, 0.036], [-0.96, -0.28, 0.0]), ("Body of pancreas", "Tail of pancreas", [0.049, 1.140, 0.005], [0.93, 0.2, -0.3])],
    },
    Organ { name: "Kidney", side: "l", rest: "Middle of kidney", own: false, pipe: false, cuts: &[("Middle of kidney", "Upper pole of kidney", [0.0564, 1.1472, -0.0449], [-0.08, 0.985, -0.152]), ("Middle of kidney", "Lower pole of kidney", [0.0596, 1.1088, -0.0391], [0.08, -0.985, 0.152])] },
    Organ { name: "Kidney", side: "r", rest: "Middle of kidney", own: false, pipe: false, cuts: &[("Middle of kidney", "Upper pole of kidney", [-0.054, 1.1332, -0.0388], [0.0, 0.989, -0.147]), ("Middle of kidney", "Lower pole of kidney", [-0.054, 1.0948, -0.0332], [0.0, -0.989, 0.147])] },
    Organ {
        name: "Liver",
        side: "",
        rest: "Segment V of liver",
        own: false,
        pipe: false,
        cuts: &[
            // Between the halves: from the gallbladder to the vena cava
            ("Segment V of liver", "Segment IVb of liver", [-0.014, 1.2, 0.013], [0.857, 0.0, 0.514]),
            // At the round ligament
            ("Segment IVb of liver", "Segment III of liver", [0.0007, 1.157, 0.09], [1.0, -0.076, 0.108]),
            ("Segment III of liver", "Segment II of liver", [0.045, 1.203, 0.045], [0.0, 0.64, -0.77]),
            // In front of the vena cava
            ("Segment IVb of liver", "Segment I of liver", [0.0, 1.2, 0.032], [0.0, 0.0, -1.0]),
            ("Segment IVb of liver", "Segment IVa of liver", [0.0, 1.196, 0.06], [0.0, 1.0, 0.0]),
            // The right vein, then the portal vein's level
            ("Segment V of liver", "Segment VI of liver", [-0.014, 1.2, 0.013], [-0.174, 0.0, -0.985]),
            ("Segment V of liver", "Segment VIII of liver", [-0.06, 1.178, 0.04], [0.0, 1.0, 0.0]),
            ("Segment VI of liver", "Segment VII of liver", [-0.08, 1.170, -0.02], [0.0, 1.0, 0.0]),
        ],
    },
];

/// Two thirds of the small bowel beyond the duodenum, the last ones, are ileum
const ILEUM: f32 = 0.6;

/// The source lets the rectum and the sigmoid colon slide past each other, both open at the end, with a gap between
/// them on one side. Each rim is laid onto the wall of the other wherever it stands clear of it, and the wall behind
/// the rim gives way.
fn meet(parts: &mut [Part]) {
    const GIVE: f32 = 0.030;
    let at = ["Descending colon", "Sigmoid colon"].map(|n| parts.iter().position(|p| p.name == n && SYS[p.sys] == "organ").unwrap_or_else(|| panic!("no {n}")));
    for (me, other) in [(at[0], at[1]), (at[1], at[0])] {
        let wall = &parts[other];
        let side = |t: u32| wall.tri[t as usize].map(|i| wall.pos[i as usize]);
        let bvh = Bvh::new((0..wall.tri.len() as u32).map(|t| side(t).map(Vec3A::from)).collect());
        let p = &parts[me];
        let (one, first, tri) = weld(p);
        let pos: Vec<Vec3> = first.iter().map(|&i| p.pos[i]).collect();
        let mut by = vec![Vec3::ZERO; pos.len()];
        let mut rim = vec![];
        let mut most = 0f32;
        for i in edge(&tri).into_iter().flatten() {
            // The far end of the pipe is out of reach
            let q = pos[i as usize];
            if let Some((_, c, t)) = bvh.closest(q.into(), 0.02) {
                let (c, [u, v, w]) = (Vec3::from(c), side(t));
                let n = (v - u).cross(w - u).normalize_or_zero();
                if (q - c).dot(n) > 0.0 {
                    by[i as usize] = c - n * 0.0004 - q;
                    most = most.max(q.distance(c));
                }
                rim.push(i);
            }
        }
        rim.sort_unstable();
        rim.dedup();
        assert!(rim.len() > 8, "{} and {} do not meet", p.name, wall.name);
        let adj = geom::Adj::new(pos.len(), &tri);
        let far = geom::dijkstra(&pos, &adj, &rim);
        let free: Vec<usize> = (0..pos.len()).filter(|&i| far[i] > 0.0 && far[i] < GIVE).collect();
        for _ in 0..1500 {
            for &i in &free {
                let near = adj.of(i).iter().map(|&j| j as usize).filter(|&j| far[j] < GIVE);
                let (sum, n) = near.fold((Vec3::ZERO, 0.0), |(s, n), j| (s + by[j], n + 1.0));
                by[i] = sum / f32::max(n, 1.0);
            }
        }
        for &i in &free {
            let t = 1.0 - far[i] / GIVE;
            by[i] *= t * t * (3.0 - 2.0 * t);
        }
        let new: Vec<Vec3> = pos.iter().zip(&by).map(|(p, d)| *p + *d).collect();
        let nrm = geom::normals(&new, &tri);
        println!("  {}: end laid onto {} by up to {:.1} mm", p.name, wall.name, most * 1e3);
        // The bands of muscle on it go along
        for b in parts.iter_mut().filter(|b| b.name.ends_with("taenia")) {
            for q in &mut b.pos {
                let k = free.iter().copied().min_by(|&i, &j| pos[i].distance_squared(*q).total_cmp(&pos[j].distance_squared(*q))).unwrap();
                if pos[k].distance(*q) < 0.006 {
                    *q += by[k];
                }
            }
        }
        let p = &mut parts[me];
        for (k, &i) in one.iter().enumerate().filter(|(_, i)| far[**i] < GIVE + 0.005) {
            p.pos[k] = new[i];
            p.nrm[k] = nrm[i];
        }
    }
}

/// Glands the source has only the outer face of, and how far their inner face is pushed in where it would lie close below
const SHELLS: [(&str, f32); 5] =
    [("Thyroid gland", 0.0035), ("Parotid gland", 0.0085), ("(Accessory parotid gland)", 0.0030), ("Superior parathyroid gland", 0.0015), ("Inferior parathyroid gland", 0.0015)];

/// Gives those glands an inner face: a copy of the outer one, drawn taut across the opening and pushed in, up to what
/// lies next to it
fn back(parts: &mut [Part]) {
    let solid = |p: &Part| matches!(SYS[p.sys], "organ" | "bone" | "joint" | "muscle") && !SHELLS.iter().any(|s| s.0 == p.name);
    for at in 0..parts.len() {
        let Some(&(_, deep)) = SHELLS.iter().find(|s| s.0 == parts[at].name) else { continue };
        let p = &parts[at];
        let lo = p.pos.iter().copied().reduce(Vec3::min).unwrap() - 0.02;
        let hi = p.pos.iter().copied().reduce(Vec3::max).unwrap() + 0.02;
        let mut near = vec![];
        for q in parts.iter().filter(|q| solid(q)) {
            for x in if q.mirrored { &[1.0, -1.0][..] } else { &[1.0][..] } {
                let there = q.tri.iter().map(|t| t.map(|i| q.pos[i as usize] * Vec3::new(*x, 1.0, 1.0)));
                near.extend(there.filter(|t| t.iter().any(|v| v.cmpgt(lo).all() && v.cmplt(hi).all())).map(|t| t.map(Vec3A::from)));
            }
        }
        shut(&mut parts[at], &Bvh::new(near), deep);
    }
}

fn shut(p: &mut Part, near: &Bvh, deep: f32) {
    const GAP: f32 = 0.0004;
    let (one, first, tri) = weld(p);
    let pos: Vec<Vec3> = first.iter().map(|&i| p.pos[i]).collect();
    let mut rim: Vec<u32> = edge(&tri).into_iter().flatten().collect();
    rim.sort_unstable();
    rim.dedup();
    assert!(!rim.is_empty(), "{} is closed", p.name);
    let adj = geom::Adj::new(pos.len(), &tri);
    let far = geom::dijkstra(&pos, &adj, &rim);
    let out = geom::normals(&pos, &tri);
    let free: Vec<usize> = (0..pos.len()).filter(|&i| far[i] > 0.0).collect();
    // Round towards the rim
    let round = |i: usize, r: f32| r * (1.0 - (1.0 - (far[i] / r).min(1.0)).powi(2)).sqrt();
    let mut at = pos.clone();
    let turns = 700;
    for turn in 0..turns {
        let nrm = geom::normals(&at, &tri);
        let old = at.clone();
        for &i in &free {
            let mean = adj.of(i).iter().map(|&j| old[j as usize]).sum::<Vec3>() / adj.of(i).len() as f32;
            let push = if turn + 12 < turns && old[i].distance(pos[i]) < round(i, deep) { 0.0002 } else { 0.0 };
            let mut q = old[i].lerp(mean, 0.4) - nrm[i] * push;
            // Never through the outer face
            let least = round(i, 0.0008);
            q -= out[i] * (least - (pos[i] - q).dot(out[i])).max(0.0);
            let room = near.distance(q.into(), 0.01);
            if room > GAP || room >= near.distance(old[i].into(), 0.01) || turn < 5 {
                at[i] = q;
            }
        }
    }
    // The two faces share the corners of the rim
    let mut both = pos.clone();
    let mut to: Vec<u32> = (0..pos.len() as u32).collect();
    for &i in &free {
        to[i] = both.len() as u32;
        both.push(at[i]);
    }
    let inner: Vec<[u32; 3]> = tri.iter().map(|t| [to[t[0] as usize], to[t[2] as usize], to[t[1] as usize]]).collect();
    let nrm = geom::normals(&both, &tri.iter().chain(&inner).copied().collect::<Vec<_>>());
    for (k, &i) in one.iter().enumerate().filter(|(_, i)| far[**i] == 0.0) {
        p.nrm[k] = nrm[i];
    }
    let mut own: Vec<u32> = first.iter().map(|&i| i as u32).collect();
    for &i in &free {
        own[i] = p.pos.len() as u32;
        p.pos.push(at[i]);
        p.nrm.push(nrm[to[i] as usize]);
        p.mask.push(p.mask[first[i]]);
        p.skin.push(p.skin[first[i]]);
        if !p.uv.is_empty() {
            p.uv.push(p.uv[first[i]]);
        }
    }
    p.tri.extend(tri.iter().map(|t| [own[t[0] as usize], own[t[2] as usize], own[t[1] as usize]]));
    let holds: f32 = tri.iter().map(|t| t.map(|i| pos[i as usize])).chain(inner.iter().map(|t| t.map(|i| both[i as usize]))).map(|[a, b, c]| a.dot(b.cross(c)) / 6.0).sum();
    println!("  {} {}: closed, {:.1} ml", p.name, p.side, holds * 1e6);
}

/// Closes small holes with a fan
fn plug(p: &mut Part) {
    let (_, first, tri) = weld(p);
    let pos: Vec<Vec3> = first.iter().map(|&i| p.pos[i]).collect();
    for l in loops(&pos, &edge(&tri)) {
        let l: Vec<u32> = l.into_iter().map(|i| first[i as usize] as u32).collect();
        let mid = p.pos.len() as u32;
        let mean = |v: &[Vec3]| l.iter().map(|&i| v[i as usize]).sum::<Vec3>() / l.len() as f32;
        let (at, nrm) = (mean(&p.pos), mean(&p.nrm).normalize_or(Vec3::Y));
        p.pos.push(at);
        p.nrm.push(nrm);
        p.mask.push(p.mask[l[0] as usize]);
        p.skin.push(p.skin[l[0] as usize]);
        if !p.uv.is_empty() {
            p.uv.push(p.uv[l[0] as usize]);
        }
        p.tri.extend((0..l.len()).map(|k| [l[(k + 1) % l.len()], l[k], mid]));
        println!("  {}: hole of {} corners closed", p.name, l.len());
    }
}

/// Corners in one place are one: which one each is, a corner for each place, and the triangles between them
fn weld(p: &Part) -> (Vec<usize>, Vec<usize>, Vec<[u32; 3]>) {
    let mut id = HashMap::default();
    let mut first = vec![];
    let one: Vec<usize> = (0..p.pos.len())
        .map(|k| {
            *id.entry(p.pos[k].to_array().map(f32::to_bits)).or_insert_with(|| {
                first.push(k);
                first.len() - 1
            })
        })
        .collect();
    let tri = p.tri.iter().map(|t| t.map(|i| one[i as usize] as u32)).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).collect();
    (one, first, tri)
}

/// Edges with a triangle on one side only, in the direction that triangle has them
fn edge(tri: &[[u32; 3]]) -> Vec<[u32; 2]> {
    let all: Vec<[u32; 2]> = tri.iter().flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]).collect();
    let mut n: HashMap<[u32; 2], u32> = HashMap::default();
    all.iter().for_each(|e| *n.entry([e[0].min(e[1]), e[0].max(e[1])]).or_default() += 1);
    all.into_iter().filter(|e| n[&[e[0].min(e[1]), e[0].max(e[1])]] == 1).collect()
}

pub fn apply(parts: &mut Vec<Part>) {
    meet(parts);
    back(parts);
    plug(parts.iter_mut().find(|p| p.name == "Liver").expect("no liver"));
    for o in ORGANS {
        let Some(at) = parts.iter().position(|p| p.name == o.name && p.side == o.side && p.piece.is_empty()) else { panic!("nothing to cut: {}", o.name) };
        let mut pieces = vec![(o.rest, parts[at].clone())];
        for &(from, to, p, n) in o.cuts {
            let k = pieces.iter().position(|q| q.0 == from).unwrap_or_else(|| panic!("no piece {from}"));
            let [rest, off] = split(&pieces[k].1, Vec3::from(p), Vec3::from(n).normalize(), !o.pipe);
            assert!(rest.tri.len() > 8 && off.tri.len() > 8, "{from} / {to}: nothing on one side");
            pieces[k].1 = rest;
            pieces.push((to, off));
        }
        println!("  {} {}: {}", o.name, o.side, pieces.iter().map(|(n, p)| format!("{n} {}", p.tri.len())).collect::<Vec<_>>().join(", "));
        for (k, (name, mut p)) in pieces.into_iter().enumerate() {
            if o.own { p.name = name.into() } else { p.piece = name.into() }
            if k == 0 { parts[at] = p } else { parts.push(p) }
        }
    }
    // Drawn as one line from the caecum back to the duodenum
    let at = parts.iter().position(|p| p.name == "Jejunum").unwrap();
    let l = parts[at].lines[0].clone();
    let mut way = vec![0.0];
    for w in l.windows(2) {
        way.push(way.last().unwrap() + w[0].p.distance(w[1].p));
    }
    assert!(parts[at].lines.len() == 1 && l[0].p.x < -0.07);
    let k = way.partition_point(|s| *s < ILEUM * way.last().unwrap());
    let mut end = parts[at].clone();
    end.name = "Ileum".into();
    end.lines = vec![l[..=k].to_vec()];
    parts[at].lines = vec![l[k..].iter().map(|q| Pt { up: -1, ..*q }).collect()];
    parts.push(end);
}

/// Cut along a plane: what stays, and what lies in the direction of `n`. `solid`: close both with a flat face
fn split(p: &Part, o: Vec3, n: Vec3, solid: bool) -> [Part; 2] {
    let d: Vec<f32> = p.pos.iter().map(|q| (*q - o).dot(n)).map(|d| if d.abs() < 1e-7 { 1e-7 } else { d }).collect();
    let mut all = p.clone();
    if all.seam.is_empty() {
        all.seam = vec![false; p.pos.len()];
        all.flat = vec![false; p.pos.len()];
    }
    let mut made: HashMap<(u32, u32), u32> = HashMap::default();
    let mut on = |a: u32, b: u32, all: &mut Part| {
        *made.entry((a.min(b), a.max(b))).or_insert_with(|| {
            // Always from the same end, so that corners which share a place still do after the cut
            let (a, b) = (a as usize, b as usize);
            let (a, b) = if p.pos[a].to_array().map(f32::to_bits) < p.pos[b].to_array().map(f32::to_bits) { (a, b) } else { (b, a) };
            let f = d[a] / (d[a] - d[b]);
            all.pos.push(p.pos[a].lerp(p.pos[b], f));
            all.nrm.push(p.nrm[a].lerp(p.nrm[b], f).normalize_or(p.nrm[a]));
            all.mask.push(p.mask[a] + (p.mask[b] - p.mask[a]) * f);
            all.skin.push(blend(&p.skin[a], &p.skin[b], f));
            if !p.uv.is_empty() {
                all.uv.push(p.uv[a].lerp(p.uv[b], f));
            }
            all.seam.push(true);
            let both = all.flat[a] && all.flat[b];
            all.flat.push(both);
            all.pos.len() as u32 - 1
        })
    };
    let mut tri: [Vec<[u32; 3]>; 2] = Default::default();
    // The way along the cut that a face on what stays goes, seen from the other side
    let mut rim: Vec<[u32; 2]> = vec![];
    for t in &p.tri {
        let up = t.map(|i| d[i as usize] > 0.0);
        let k = up.iter().filter(|x| **x).count();
        if k % 3 == 0 {
            tri[k / 3].push(*t);
            continue;
        }
        // The corner that is alone on its side
        let i = (0..3).find(|&i| up[i] != up[(i + 1) % 3] && up[i] != up[(i + 2) % 3]).unwrap();
        let [a, b, c] = [t[i], t[(i + 1) % 3], t[(i + 2) % 3]];
        let (ab, ac) = (on(a, b, &mut all), on(a, c, &mut all));
        let s = up[i] as usize;
        tri[s].push([a, ab, ac]);
        tri[1 - s].extend([[ab, b, c], [ab, c, ac]]);
        rim.push(if s == 0 { [ac, ab] } else { [ab, ac] });
    }
    if solid {
        for l in loops(&all.pos, &rim) {
            let base = all.pos.len() as u32;
            for (s, m) in [(0, n), (1, -n)] {
                for &v in &l {
                    let v = v as usize;
                    all.pos.push(all.pos[v]);
                    all.nrm.push(m);
                    all.mask.push(0.0);
                    all.skin.push(all.skin[v]);
                    if !p.uv.is_empty() {
                        all.uv.push(all.uv[v]);
                    }
                    all.seam.push(true);
                    all.flat.push(true);
                }
                let from = base + (s * l.len()) as u32;
                for t in ears(&l.iter().map(|&v| flat(all.pos[v as usize], n)).collect::<Vec<_>>()) {
                    let t = t.map(|k| k + from);
                    tri[s].push(if s == 0 { t } else { [t[0], t[2], t[1]] });
                }
            }
        }
    }
    tri.map(|t| tidy(&all, t))
}

/// Only the corners in use
fn tidy(all: &Part, mut tri: Vec<[u32; 3]>) -> Part {
    let mut to = vec![u32::MAX; all.pos.len()];
    let mut keep = vec![];
    for i in tri.iter_mut().flatten() {
        let v = *i as usize;
        if to[v] == u32::MAX {
            to[v] = keep.len() as u32;
            keep.push(v);
        }
        *i = to[v];
    }
    fn pick<T: Clone>(v: &[T], keep: &[usize]) -> Vec<T> {
        if v.is_empty() { vec![] } else { keep.iter().map(|&k| v[k].clone()).collect() }
    }
    let mut p = Part { tri, ..all.clone() };
    p.pos = pick(&all.pos, &keep);
    p.nrm = pick(&all.nrm, &keep);
    p.mask = pick(&all.mask, &keep);
    p.uv = pick(&all.uv, &keep);
    p.skin = pick::<Skin>(&all.skin, &keep);
    p.seam = pick(&all.seam, &keep);
    p.flat = pick(&all.flat, &keep);
    p
}

/// Edges to closed loops, joined where their ends share a place
fn loops(pos: &[Vec3], rim: &[[u32; 2]]) -> Vec<Vec<u32>> {
    let key = |v: u32| pos[v as usize].to_array().map(f32::to_bits);
    let mut from: HashMap<[u32; 3], Vec<usize>> = HashMap::default();
    for (k, e) in rim.iter().enumerate() {
        if key(e[0]) != key(e[1]) {
            from.entry(key(e[0])).or_default().push(k);
        }
    }
    let mut out = vec![];
    while let Some(k) = from.values_mut().find_map(|v| v.pop()) {
        let start = key(rim[k][0]);
        let mut l = vec![rim[k][0]];
        let mut end = rim[k][1];
        while key(end) != start {
            l.push(end);
            // An open surface leaves a gap here, which the flat face then bridges
            let Some(k) = from.get_mut(&key(end)).and_then(|v| v.pop()) else { break };
            end = rim[k][1];
        }
        if l.len() > 2 {
            out.push(l);
        }
    }
    out
}

/// Place on the plane, so that a loop running counter-clockwise looks along `n`
fn flat(q: Vec3, n: Vec3) -> Vec2 {
    let (u, v) = n.any_orthonormal_pair();
    let v = if u.cross(v).dot(n) > 0.0 { v } else { -v };
    Vec2::new(q.dot(u), q.dot(v))
}

/// Fill a loop with triangles by cutting off one corner after the other
fn ears(q: &[Vec2]) -> Vec<[u32; 3]> {
    let turn = |a: usize, b: usize, c: usize| (q[b] - q[a]).perp_dot(q[c] - q[b]);
    let mut left: Vec<usize> = (0..q.len()).collect();
    let area: f32 = (0..q.len()).map(|i| q[i].perp_dot(q[(i + 1) % q.len()])).sum();
    // A loop the other way round is a hole in another face
    if area <= 0.0 {
        return vec![];
    }
    let mut out = vec![];
    while left.len() > 3 {
        let m = left.len();
        let ear = |i: usize, strict: bool| {
            let (a, b, c) = (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
            let t = turn(a, b, c);
            if strict && t <= 0.0 {
                return None;
            }
            let free = left.iter().all(|&k| k == a || k == b || k == c || turn(a, b, k) < 0.0 || turn(b, c, k) < 0.0 || turn(c, a, k) < 0.0 || q[k] == q[a] || q[k] == q[b] || q[k] == q[c]);
            // Rather plump triangles than slivers
            (free || !strict).then(|| (t / (q[a].distance_squared(q[b]) + q[b].distance_squared(q[c]) + q[c].distance_squared(q[a])).max(1e-20), i))
        };
        let best = (0..m).filter_map(|i| ear(i, true)).max_by(|a, b| a.0.total_cmp(&b.0)).or_else(|| (0..m).filter_map(|i| ear(i, false)).max_by(|a, b| a.0.total_cmp(&b.0))).unwrap().1;
        out.push([left[(best + m - 1) % m], left[best], left[(best + 1) % m]].map(|v| v as u32));
        left.remove(best);
    }
    out.push([left[0], left[1], left[2]].map(|v| v as u32));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball of 5 cm
    fn ball(nu: u32, nv: u32) -> Part {
        let mut p = Part::default();
        for j in 0..=nv {
            for i in 0..nu {
                // One corner for each pole
                let i = if j % nv == 0 { 0 } else { i };
                let (a, b) = (i as f32 / nu as f32 * std::f32::consts::TAU, j as f32 / nv as f32 * std::f32::consts::PI);
                p.pos.push(Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin()) * 0.05);
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let at = |i: u32, j: u32| j * nu + if j % nv == 0 { 0 } else { i % nu };
                let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                if j > 0 { p.tri.push([q[0], q[1], q[2]]) }
                if j < nv - 1 { p.tri.push([q[0], q[2], q[3]]) }
            }
        }
        p.nrm = p.pos.iter().map(|q| q.normalize()).collect();
        p.mask = vec![0.0; p.pos.len()];
        p.skin = vec![Skin { j: [0; 4], w: [1.0, 0.0, 0.0, 0.0] }; p.pos.len()];
        p
    }

    fn volume(p: &Part) -> f32 {
        p.tri.iter().map(|t| t.map(|i| p.pos[i as usize])).map(|[a, b, c]| a.dot(b.cross(c)) / 6.0).sum()
    }

    /// Every edge has a face on both sides
    fn closed(p: &Part) -> bool {
        let mut n: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::default();
        let key = |v: u32| p.pos[v as usize].to_array().map(f32::to_bits);
        for t in &p.tri {
            for k in 0..3 {
                *n.entry((key(t[k]), key(t[(k + 1) % 3]))).or_default() += 1;
            }
        }
        n.iter().all(|(k, v)| n.get(&(k.1, k.0)) == Some(v))
    }

    /// A ball cut twice: every piece stays closed and the pieces add up
    #[test]
    fn pieces_fit() {
        let p = ball(24, 16);
        let whole = volume(&p);
        let [a, b] = split(&p, Vec3::new(0.01, 0.0, 0.0), Vec3::new(0.8, 0.6, 0.0), true);
        let [c, d] = split(&a, Vec3::ZERO, Vec3::new(0.0, 0.6, 0.8), true);
        for q in [&a, &b, &c, &d] {
            assert!(volume(q) * whole > 0.0);
            assert!(closed(q), "an open edge");
        }
        assert!((volume(&b) + volume(&c) + volume(&d) - whole).abs() < whole.abs() * 1e-4);
    }

    /// A bowl gets an inner face, which stays inside it and off what lies in it
    #[test]
    fn glands_close() {
        let mut p = ball(36, 24);
        let sign = volume(&p).signum();
        p.tri.retain(|t| t.iter().all(|&i| p.pos[i as usize].y > -0.001));
        let mut p = tidy(&p, p.tri.clone());
        let (outer, open) = (p.pos.len(), volume(&p));
        assert!(!closed(&p));
        // Something flat across it, 3 cm up
        let far = 0.2;
        let near = Bvh::new(vec![[[-far, 0.03, -far], [far, 0.03, -far], [0.0, 0.03, far]].map(Vec3A::from)]);
        shut(&mut p, &near, 0.004);
        assert!(closed(&p) && p.pos.iter().chain(&p.nrm).all(|v| v.is_finite()));
        assert!(volume(&p) * sign > 0.0 && volume(&p).abs() < open.abs());
        assert!(p.pos[outer..].iter().all(|q| q.length() < 0.0495));
        let top = p.pos[outer..].iter().filter(|q| q.x.hypot(q.z) < 0.02).map(|q| q.y).fold(1.0, f32::min);
        assert!(top > 0.03, "through what lies in it: {top}");
    }

    #[test]
    fn holes_close() {
        let mut p = ball(24, 16);
        let whole = volume(&p);
        p.tri.retain(|t| !t.contains(&0));
        let mut p = tidy(&p, p.tri.clone());
        assert!(!closed(&p));
        plug(&mut p);
        assert!(closed(&p) && (volume(&p) / whole - 1.0).abs() < 0.01);
    }
}
