//! The fat between the skin and the fascia. The source has none, but both of its bounds are there: this is
//! the skin's own surface let down by the thickness of the skin, cut into regions, with walls that go down to
//! the fascia, so that a region that is taken away leaves an edge as deep as the fat is there.
//!
//! In the woman the fascia goes with the field for all inside and the skin with its own, and what lies
//! between goes by both. How much by which is worked out here, for the fat and for all that runs in it.
use crate::{
    Part, SYS,
    bvh::Bvh,
    classify::{mat, sys},
    cover::Cover,
    fascia::{Sheet, step},
    flow, geom,
    woman::Outline,
};
use glam::{Vec2, Vec3, Vec3A};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// Each piece of the layer, the regions of the skin above it, how thick that skin is in millimetres, and how
/// much of the piece is fibres: none in soft fat, 1 where pads of it are held in tight chambers
struct Piece {
    name: &'static str,
    above: &'static [&'static str],
    skin: f32,
    fibre: f32,
}
const fn piece(name: &'static str, above: &'static [&'static str], skin: f32, fibre: f32) -> Piece {
    Piece { name, above, skin, fibre }
}
const PIECES: [Piece; 27] = [
    piece("Subcutaneous tissue of scalp", &["Frontal region", "Parietal region", "Occipital region", "Temporal region", "Mastoid region", "Auricular region", "Eyebrow"], 1.6, 0.85),
    piece("Subcutaneous fat of face", &["Buccal region", "Infra-orbital region", "Mental region", "Mentolabial sulcus", "Parotideomasseteric region", "Zygomatic region", "Nasolabial sulcus", "Angle of mouth", "Oral region", "Philtrum"], 1.2, 0.2),
    piece("Subcutaneous fat of front of neck", &["Submandibular triangle", "Submental triangle", "Carotid triangle", "Muscular triangle", "Sternocleidomastoid region", "Lesser supraclavicular fossa", "Lateral region of neck", "Greater supraclavicular fossa"], 1.3, 0.1),
    piece("Subcutaneous fat of back of neck", &["Posterior region of neck"], 2.4, 0.5),
    piece("Subcutaneous fat of chest", &["Pectoral region", "Inframammary region", "Infraclavicular fossa", "Presternal region", "Deltopectoral triangle"], 1.7, 0.1),
    piece("Adipose tissue of breast", &["Mammary region"], 1.5, 0.05),
    piece("Subcutaneous fat of side of chest", &["Lateral region of thorax"], 1.7, 0.1),
    piece("Subcutaneous fat of abdomen", &["Epigastric region", "Umbilical region", "Umbilicus", "Hypochondriac region", "Hypogastric region", "Inguinal region", "Lateral region of abdomen"], 1.9, 0.0),
    piece("Subcutaneous fat of back", &["Infrascapular region", "Interscapular region", "Scapular region", "Triangle of auscultation", "Vertebral region"], 2.8, 0.35),
    piece("Subcutaneous fat of loin", &["Lumbar region", "Sacral region"], 2.6, 0.25),
    piece("Subcutaneous fat of perineum", &["Anal region"], 1.5, 0.1),
    piece("Subcutaneous fat of shoulder", &["Deltoid region"], 1.9, 0.1),
    piece("Subcutaneous fat of arm", &["Anterior region of arm", "Lateral bicipital groove", "Medial bicipital groove", "Posterior region of arm"], 1.4, 0.05),
    piece("Subcutaneous fat of elbow", &["Anterior region of elbow", "Cubital fossa", "Posterior region of elbow"], 1.4, 0.1),
    piece("Subcutaneous fat of forearm", &["Anterior region of forearm", "Posterior region of forearm", "Lateral border of forearm", "Medial border of forearm"], 1.2, 0.05),
    piece("Subcutaneous tissue of wrist and back of hand", &["Dorsum of hand", "Anterior region of wrist", "Posterior region of wrist", "Radial foveola"], 1.1, 0.1),
    piece("Subcutaneous fat of palm", &["Palm"], 1.6, 0.9),
    piece("Subcutaneous fat of fingers", &["Palmar surfaces of digits of hand", "Dorsal surfaces of digits of hand"], 1.0, 0.7),
    piece("Subcutaneous fat of buttock", &["Gluteal region", "Gluteal fold", "Hip region"], 2.2, 0.3),
    piece("Subcutaneous fat of thigh", &["Anterior region of thigh", "Femoral triangle", "Posterior region of thigh"], 1.7, 0.05),
    piece("Subcutaneous fat of knee", &["Anterior region of knee", "Posterior region of knee", "Popliteal fossa"], 1.6, 0.1),
    piece("Subcutaneous fat of leg", &["Anterior region of leg", "Posterior region of leg"], 1.4, 0.05),
    piece("Subcutaneous fat of ankle", &["Lateral malleolus", "Lateral retromalleolar region", "Medial malleolus", "Medial retromalleolar region", "Anterior region of ankle"], 1.3, 0.1),
    piece("Subcutaneous tissue of back of foot", &["Dorsum of foot", "Metatarsal region", "Lateral border of foot", "Medial border of foot"], 1.3, 0.2),
    piece("Subcutaneous fat of sole", &["Sole", "Lateral part of longitudinal arch of foot", "Medial part of longitudinal arch of foot", "Proximal transverse arch of foot", "Distal transverse arch of foot", "Hallucial eminence"], 2.2, 0.95),
    piece("Heel fat pad", &["Heel region"], 2.2, 1.0),
    piece("Subcutaneous fat of toes", &["Dorsal surfaces of digits of foot", "Plantar surfaces of digits of foot"], 1.1, 0.7),
];

/// Whether a vessel or nerve runs in the fat for most of its way, so that it is seen once the skin is off.
/// Those of the parts between the legs, which have no fat around them, are left out.
pub fn holds(p: &Part) -> bool {
    let steps = || p.lines.iter().flat_map(|l| l.windows(2)).map(|w| (w[0].p.distance(w[1].p), w[0].cover.min(w[1].cover)));
    let (all, some) = steps().fold((0.0, 0.0), |(a, s), (d, c)| (a + d, s + d * step(0.4, 0.6, c)));
    some > 0.5 * all && !(p.name.contains("penis") || p.name.contains("pudendal"))
}

/// Rows of a wall from the surface of the fat down to the fascia, as shares of the way
pub const ROWS: usize = 4;
const DOWN: [f32; ROWS] = [0.0, 0.34, 0.67, 1.0];
/// How much of the way from the fascia to the skin has to be left for the fat
const LEAST: f32 = 0.55;

/// How much something goes by the field for the skin that lies at this share of the way from the fascia to it
fn by_skin(share: f32) -> f32 {
    step(0.0, LEAST + 0.02, share)
}

/// Edges of the surface that have a triangle on one side only
fn rim(tri: &[[u32; 3]]) -> Vec<(u32, u32)> {
    let edges = || tri.iter().flat_map(|t| (0..3).map(move |k| (t[k], t[(k + 1) % 3])));
    let all: HashSet<(u32, u32)> = edges().collect();
    edges().filter(|e| !all.contains(&(e.1, e.0))).collect()
}

/// A region of the surface with walls along its border, in fewer rows the coarser it is
pub fn walled(mut tri: Vec<u32>, column: &HashMap<u32, [u32; ROWS]>, level: usize) -> Vec<u32> {
    let rows: &[usize] = [&[0, 1, 2, 3][..], &[0, 2, 3], &[0, 3]][level];
    let t: Vec<[u32; 3]> = tri.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
    for (a, b) in rim(&t) {
        let (Some(a), Some(b)) = (column.get(&a), column.get(&b)) else { continue };
        for r in rows.windows(2) {
            tri.extend([b[r[0]], a[r[0]], a[r[1]], b[r[0]], a[r[1]], b[r[1]]]);
        }
    }
    tri
}

pub struct Fat {
    skin: Bvh,
    tri: Vec<[u32; 3]>,
    /// its outer surface, and how high that is above the fascia below each corner of the skin
    top: Bvh,
    high: Vec<f32>,
    /// small lumps that vessels lead to and that stay in place
    nodes: Bvh,
}

pub fn build(parts: &mut Vec<Part>, cover: &Cover, sheet: &Sheet, breast: Option<&Outline>) {
    let n = cover.pos.len();
    let of: Vec<Option<usize>> = cover.of.iter().map(|(i, _)| PIECES.iter().position(|p| p.above.contains(&parts[*i].name.as_str()))).collect();
    let taken: HashSet<&str> = cover.of.iter().map(|(i, _)| parts[*i].name.as_str()).collect();
    for p in &PIECES {
        p.above.iter().for_each(|a| assert!(taken.contains(a), "no skin called {a}"));
    }

    // ---- Room between skin and fascia ----
    let below: Vec<Vec3> = cover.pos.par_iter().map(|p| sheet.fine.near(*p, 0.2).unwrap().at).collect();
    let room: Vec<f32> = cover.pos.par_iter().zip(&below).map(|(p, b)| if sheet.over(*p) > 0.0 { p.distance(*b) } else { 0.0 }).collect();
    let mut cut: Vec<(f32, f32)> = vec![(0.0, 0.0); n];
    for (t, &f) in cover.tri.iter().zip(&cover.from) {
        let k = of[f as usize].map_or(1.2, |k| PIECES[k].skin) * 1e-3;
        t.iter().for_each(|&v| cut[v as usize] = (cut[v as usize].0 + k, cut[v as usize].1 + 1.0));
    }
    let mut cut: Vec<f32> = cut.iter().map(|c| c.0 / c.1.max(1.0)).collect();
    geom::smooth(&mut cut, &cover.adj, 12);
    let mut fibre: Vec<(f32, f32)> = vec![(0.0, 0.0); n];
    for (t, &f) in cover.tri.iter().zip(&cover.from) {
        let k = of[f as usize].map_or(0.3, |k| PIECES[k].fibre);
        t.iter().for_each(|&v| fibre[v as usize] = (fibre[v as usize].0 + k, fibre[v as usize].1 + 1.0));
    }
    let mut fibre: Vec<f32> = fibre.iter().map(|c| c.0 / c.1.max(1.0)).collect();
    geom::smooth(&mut fibre, &cover.adj, 12);
    // A film of it stays even where the skin lies close, or the fascia would look through from afar
    let film = |r: f32| (r * 0.85).min(0.0011);
    let mut depth: Vec<f32> = cut.iter().zip(&room).map(|(c, r)| c.min(r * (1.0 - LEAST)).min(r - film(*r))).collect();
    geom::smooth(&mut depth, &cover.adj, 3);

    // ---- Its outer surface: the skin's, let down and without its small creases ----
    let lips: Vec<bool> = {
        let mut v = vec![false; n];
        for (i, own) in &cover.of {
            own.iter().zip(&parts[*i].uv).for_each(|(&o, uv)| v[o as usize] |= uv.x > 0.3);
        }
        v
    };
    let use_tri: Vec<bool> = cover.tri.iter().zip(&cover.from).map(|(t, &f)| of[f as usize].is_some() && t.iter().all(|&v| !lips[v as usize])).collect();
    let mut top: Vec<Vec3> = (0..n).map(|v| cover.pos[v] - cover.nrm[v] * depth[v]).collect();
    let still: Vec<bool> = {
        // Edges stay where they are
        let mut v = vec![0u8; n];
        cover.tri.iter().zip(&use_tri).for_each(|(t, &u)| t.iter().for_each(|&i| v[i as usize] |= if u { 1 } else { 2 }));
        // and so does the fold at the armpit, which is smoothed as it is when open
        v.iter().zip(&cover.far).map(|(&x, &far)| x != 1 || far < 0.03).collect()
    };
    let shell = Bvh::new(cover.tri.iter().map(|t| t.map(|i| cover.pos[i as usize].into())).collect());
    for _ in 0..10 {
        for k in [0.5, -0.52] {
            let old = top.clone();
            top.par_iter_mut().enumerate().filter(|x| !still[x.0]).for_each(|(i, p)| {
                let nb = cover.adj.of(i);
                let d = (nb.iter().map(|&j| old[j as usize]).sum::<Vec3>() / nb.len().max(1) as f32 - *p) * k;
                *p += if cover.pos[i].x == 0.0 { Vec3::new(0.0, d.y, d.z) } else { d };
            });
        }
    }
    // Between the two bounds it stays
    top.par_iter_mut().enumerate().filter(|x| !still[x.0]).for_each(|(i, p)| {
        let (to, at) = shell.closest_point((*p).into(), 0.05);
        let least = depth[i] * 0.6;
        let out = (*p - Vec3::from(at)).dot(cover.nrm[i]) > 0.0;
        if to < least || out {
            let q = Vec3::from(at) - cover.nrm[i] * least;
            *p = if cover.pos[i].x == 0.0 { Vec3::new(0.0, q.y, q.z) } else { q };
        }
        let (h, least) = (sheet.over(*p), film(room[i]).max(0.0004));
        if h < least {
            let on = sheet.fine.near(*p, 0.05).unwrap();
            let up = if room[i] > 0.0005 { (cover.pos[i] - on.at).normalize_or(cover.nrm[i]) } else { cover.nrm[i] };
            let q = on.at + up * least;
            *p = if cover.pos[i].x == 0.0 { Vec3::new(0.0, q.y, q.z) } else { q };
        }
    });
    cover.ease(&mut top, &depth.iter().map(|d| (d * 0.6).clamp(0.0004, 0.0015)).collect::<Vec<_>>());
    let mut piece: Vec<Option<usize>> = cover.from.iter().zip(&use_tri).map(|(&f, &u)| of[f as usize].filter(|_| u)).collect();
    if let Some(line) = breast {
        // The fat of the breast reaches as far as her gland, which is further than the region of the skin
        let near = |v: u32| Outline::faces(cover.pos[v as usize], cover.nrm[v as usize]);
        let was = Bvh::new(cover.tri.iter().map(|t| t.map(|i| top[i as usize].into())).collect());
        let mut to: HashMap<u32, Vec3> = HashMap::new();
        for t in cover.tri.iter().filter(|t| t.iter().all(|&v| near(v))) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (p, q) = (line.edge(top[a as usize]), line.edge(top[b as usize]));
                if p.1 * q.1 < 0.0 {
                    // Corners next to the outline go onto it, along the surface
                    let (v, on) = if p.1.abs() < q.1.abs() { (a, p.0) } else { (b, q.0) };
                    let h = was.nearest((on + Outline::OUT * 0.01).into(), -Vec3A::from(Outline::OUT), 0.03);
                    to.insert(v, h.map_or(on, |h| on + Outline::OUT * (0.01 - h.t)));
                }
            }
        }
        let most = to.iter().map(|(&v, p)| p.distance(top[v as usize])).fold(0.0, f32::max);
        to.iter().for_each(|(&v, p)| top[v as usize] = *p);
        let own = PIECES.iter().position(|p| p.name == "Adipose tissue of breast").unwrap();
        let mut more = 0;
        for (t, k) in cover.tri.iter().zip(&mut piece).filter(|x| x.1.is_some_and(|k| k != own) && x.0.iter().all(|&v| near(v))) {
            let c = t.iter().map(|&v| top[v as usize]).sum::<Vec3>() / 3.0;
            if line.edge(c).1 < 0.0 {
                *k = Some(own);
                more += 1;
            }
        }
        println!("  fat: the breast takes {more} triangles more, {} corners moved onto its outline by up to {:.1} mm", to.len(), most * 1e3);
    }
    let kept: Vec<[u32; 3]> = cover.tri.iter().zip(&use_tri).filter(|x| *x.1).map(|x| *x.0).collect();
    let nrm = {
        let mut m = geom::normals(&top, &kept);
        // In the fold of the armpit the skin's hold for the open fold, which these would not
        m.iter_mut().enumerate().for_each(|(v, n)| *n = n.lerp(cover.nrm[v], step(0.07, 0.035, cover.far[v])).normalize_or(*n));
        m.iter_mut().zip(&top).filter(|x| x.1.x == 0.0).for_each(|(n, _)| *n = Vec3::new(0.0, n.y, n.z).normalize_or(Vec3::Z));
        m
    };
    let foot: Vec<Vec3> = top.par_iter().map(|p| sheet.fine.near(*p, 0.2).unwrap().at).collect();
    let high: Vec<f32> = top.iter().zip(&foot).map(|(a, b)| a.distance(*b)).collect();
    let share: Vec<f32> = (0..n).map(|v| by_skin(high[v] / room[v].max(1e-5))).collect();

    // ---- Region by region ----
    let mut made = vec![];
    for (k, name) in PIECES.iter().map(|p| p.name).enumerate() {
        let tri: Vec<[u32; 3]> = cover.tri.iter().zip(&piece).filter(|x| *x.1 == Some(k)).map(|x| *x.0).collect();
        assert!(!tri.is_empty(), "{name} is nowhere");
        let mut p = Part {
            name: name.into(),
            side: "l".into(),
            path: vec!["Subcutaneous tissue".into(), "Regions of human body".into()],
            sys: sys("fat"),
            mat: mat::FAT,
            mirrored: true,
            ..Default::default()
        };
        let mut to: HashMap<u32, u32> = HashMap::new();
        let put = |p: &mut Part, q: Vec3, n: Vec3, v: u32, s: f32, wall: bool| {
            p.pos.push(q);
            p.nrm.push(n);
            p.mask.push(wall as u8 as f32);
            // how much it goes by the field for the skin, and how deep the fat is in millimetres
            p.uv.push(Vec2::new(s, (high[v as usize] * 1e3).min(60.0)));
            p.dense.push(fibre[v as usize]);
            p.skin.push(cover.skin[v as usize]);
            p.flat.push(wall);
            p.pos.len() as u32 - 1
        };
        for t in &tri {
            let q = t.map(|v| *to.entry(v).or_insert_with(|| put(&mut p, top[v as usize], nrm[v as usize], v, share[v as usize], false)));
            p.tri.push(q);
        }
        // Its walls stand where a triangle of it has no neighbour of the same region
        let rim = rim(&tri);
        let down = |v: u32| {
            let (a, b) = (top[v as usize], foot[v as usize]);
            // a little into the fascia, so that no light falls through under it, but not out on the other side
            let long = (a.distance(b) + 0.0003).min(0.5 * cover.wide[v as usize]).min(0.0035 + 0.03 * step(0.05, 0.09, cover.far[v as usize]));
            let way = (b - a).normalize_or(-nrm[v as usize]);
            a + if way.dot(nrm[v as usize]) > -0.5 { -nrm[v as usize] } else { way } * long
        };
        let mut side: HashMap<u32, Vec3> = HashMap::new();
        for &(a, b) in &rim {
            let (pa, pb) = (top[a as usize], top[b as usize]);
            let out = (pb - pa).cross((nrm[a as usize] + nrm[b as usize]) * 0.5).normalize_or_zero();
            *side.entry(a).or_default() += out;
            *side.entry(b).or_default() += out;
        }
        for (&v, &out) in side.iter().collect::<std::collections::BTreeMap<_, _>>() {
            let (up, low) = (top[v as usize], down(v));
            let across = (low - up).normalize_or(-nrm[v as usize]);
            let out = (out - across * out.dot(across)).normalize_or(Vec3::X);
            let out = if up.x == 0.0 { Vec3::NEG_X } else { out };
            let at = |r: f32| (1.0 - r) * high[v as usize] / room[v as usize].max(1e-5);
            let c = DOWN.map(|r| put(&mut p, up.lerp(low, r), out, v, by_skin(at(r)), true));
            p.column.insert(to[&v], c);
        }
        let flat = walled(p.tri.iter().flatten().copied().collect(), &p.column, 0);
        p.tri = flat.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
        made.push(p);
    }
    let all: usize = made.iter().map(|p| p.tri.len()).sum();
    made.push(membrane(parts, cover, &use_tri, &top, &foot));
    println!("  fat: {} regions, {} triangles, {} of them walls", made.len(), all, all - kept.len());

    // ---- What runs in it lies near its surface, as the veins of the arm do ----
    let nodes = Bvh::new(parts.iter().filter(|p| p.sys == sys("lymph") && !p.tri.is_empty()).flat_map(|p| p.tri.iter().map(|t| t.map(|i| Vec3A::from(p.pos[i as usize])))).collect());
    let fat = Fat { skin: shell, tri: cover.tri.clone(), top: Bvh::new(kept.iter().map(|t| t.map(|i| top[i as usize].into())).collect()), high, nodes };
    // The vessels and nerves that do not come up into the fat, as thin strips: each joins its own kind
    let deep = ["artery", "vein", "nerve", "lymph"].map(|s| {
        let own = parts.iter().filter(|p| SYS[p.sys] == s && !RUNS.iter().any(|r| p.name.starts_with(r.0)));
        (sys(s), Bvh::new(own.flat_map(|p| p.lines.iter().flat_map(|l| l.windows(2).map(|w| [w[0].p, w[1].p, w[1].p + Vec3::splat(1e-5)].map(Vec3A::from)))).collect()))
    });
    let moved: Vec<(usize, usize, f32)> = parts.par_iter_mut().filter(|p| matches!(SYS[p.sys], "artery" | "vein" | "nerve" | "lymph") && !p.lines.is_empty()).map(|p| {
        let ends = &deep.iter().find(|d| d.0 == p.sys).unwrap().1;
        fat.thread(p, ends, cover, sheet)
    }).collect();
    println!("  fat: {} points of vessels and nerves run in it, {} of them brought nearer to its surface by up to {:.1} mm", moved.iter().map(|m| m.0).sum::<usize>(), moved.iter().map(|m| m.1).sum::<usize>(), moved.iter().map(|m| m.2).fold(0.0, f32::max) * 1e3);
    parts.extend(made);
}

/// Below the navel a sheet of fibres runs through the fat of the belly. It ends on the fascia of the thigh.
fn membrane(parts: &[Part], cover: &Cover, used: &[bool], top: &[Vec3], foot: &[Vec3]) -> Part {
    const OVER: [&str; 5] = ["Umbilical region", "Umbilicus", "Hypogastric region", "Inguinal region", "Lateral region of abdomen"];
    let of: Vec<bool> = cover.of.iter().map(|(i, _)| OVER.contains(&parts[*i].name.as_str())).collect();
    let navel = {
        let p = &parts.iter().find(|p| p.name == "Umbilicus").unwrap().pos;
        p.iter().map(|p| p.y).sum::<f32>() / p.len() as f32
    };
    let low = |t: &[u32; 3]| t.iter().all(|&v| cover.pos[v as usize].y < navel + 0.012);
    let tri: Vec<[u32; 3]> = (0..cover.tri.len()).filter(|&t| used[t] && of[cover.from[t] as usize] && low(&cover.tri[t])).map(|t| cover.tri[t]).collect();
    let end: Vec<u32> = rim(&tri).into_iter().flat_map(|e| [e.0, e.1]).filter(|&v| cover.pos[v as usize].x > 0.001).collect();
    let far = geom::dijkstra(&cover.pos, &cover.adj, &end);
    let mut p = Part {
        name: "Membranous layer of subcutaneous tissue of abdomen".into(),
        side: "l".into(),
        path: vec!["Subcutaneous tissue".into(), "Regions of human body".into()],
        sys: sys("fat"),
        mat: mat::FILM,
        mirrored: true,
        ..Default::default()
    };
    let mut to: HashMap<u32, u32> = HashMap::new();
    for t in &tri {
        let q = t.map(|v| {
            *to.entry(v).or_insert_with(|| {
                let v = v as usize;
                let on = step(0.0, 0.035, far[v]);
                let (a, b) = (foot[v], top[v]);
                let mut q = a.lerp(b, (0.44 * on).max((0.00035 / a.distance(b).max(1e-5)).min(0.5)));
                // Both halves meet over the groove in the middle
                if b.x == 0.0 {
                    q.x = 0.0;
                }
                p.pos.push(q);
                // round the body, and down it
                p.uv.push(Vec2::new(4.0 + q.x.atan2(q.z + 0.03) * 0.13 / 0.045, (navel + 0.02 - q.y) / 0.18));
                p.dense.push(0.30 + 0.32 * on);
                p.mask.push(0.0);
                p.skin.push(cover.skin[v]);
                p.pos.len() as u32 - 1
            })
        });
        p.tri.push(q);
    }
    p.nrm = geom::normals(&p.pos, &p.tri);
    p.nrm.iter_mut().zip(&p.pos).filter(|x| x.1.x == 0.0).for_each(|(n, _)| *n = Vec3::new(0.0, n.y, n.z).normalize_or(Vec3::Z));
    p.flat = vec![false; p.pos.len()];
    p
}

/// What runs in the fat, though the source has it dip under the fascia here and there: its name, or how that
/// begins, and between which heights. Beyond them it lies deep.
const RUNS: [(&str, f32, f32); 56] = [
    ("Cephalic vein", 0.0, 1.40),
    ("Basilic vein", 0.0, 1.19),
    ("Median cubital vein", 0.0, 9.0),
    ("Median antebrachial vein", 0.0, 9.0),
    ("Dorsal venous network of hand", 0.0, 9.0),
    ("Dorsal digital veins of hand", 0.0, 9.0),
    ("Great saphenous vein", 0.0, 0.84),
    ("Small saphenous vein", 0.0, 0.44),
    ("Dorsal venous arch of foot", 0.0, 9.0),
    ("Dorsal metatarsal veins", 0.0, 9.0),
    ("Dorsal digital veins of foot", 0.0, 9.0),
    ("Superficial epigastric vein", 0.85, 9.0),
    ("Superficial circumflex iliac vein", 0.85, 9.0),
    ("External pudendal veins", 0.0, 9.0),
    ("External jugular vein", 1.45, 9.0),
    ("Anterior jugular vein", 1.44, 9.0),
    ("Superficial temporal veins", 1.58, 9.0),
    ("Occipital vein", 1.56, 9.0),
    ("Posterior auricular vein", 1.56, 9.0),
    ("Superficial temporal artery", 1.58, 9.0),
    ("Frontal branch of superficial temporal artery", 0.0, 9.0),
    ("Occipital artery", 1.57, 9.0),
    ("Superficial epigastric artery", 0.86, 9.0),
    ("Superficial external pudendal artery", 0.0, 9.0),
    ("Medial antebrachial cutaneous nerve", 0.0, 1.19),
    ("Anterior branch of medial antebrachial cutaneous nerve", 0.0, 9.0),
    ("Posterior branch of medial antebrachial cutaneous nerve", 0.0, 9.0),
    ("Lateral antebrachial cutaneous nerve", 0.0, 1.10),
    ("Posterior antebrachial cutaneous nerve", 0.0, 1.13),
    ("Medial brachial cutaneous nerve", 0.0, 1.25),
    ("Superior lateral brachial cutaneous nerve", 0.0, 1.33),
    ("Inferior lateral brachial cutaneous nerve", 0.0, 1.22),
    ("Intercostobrachial nerve", 0.0, 1.27),
    ("Superficial branch of radial nerve", 0.0, 0.92),
    ("Dorsal branch of ulnar nerve", 0.0, 0.87),
    ("Dorsal digital branches of radial nerve", 0.0, 9.0),
    ("Dorsal digital branches of ulnar nerve", 0.0, 9.0),
    ("Lateral femoral cutaneous nerve", 0.0, 0.84),
    ("Anterior cutaneous branches of femoral nerve", 0.0, 0.74),
    ("Saphenous nerve", 0.0, 0.46),
    ("Infrapatellar branch of saphenous nerve", 0.0, 9.0),
    ("Medial crural cutaneous branches of saphenous nerve", 0.0, 9.0),
    ("Sural nerve", 0.0, 0.27),
    ("Sural communicating branch of common fibular nerve", 0.0, 0.36),
    ("Superficial fibular nerve", 0.0, 0.18),
    ("Medial dorsal cutaneous nerve of foot", 0.0, 9.0),
    ("Intermediate dorsal cutaneous nerve of foot", 0.0, 9.0),
    ("Dorsal digital branches of superficial fibular nerve", 0.0, 9.0),
    ("Dorsal digital branches of deep fibular nerve", 0.0, 0.06),
    ("Superficial lymphatic vessels", 0.0, 9.0),
    ("Posterior superficial lymphatic vessels", 0.0, 9.0),
    ("Lateral mammary", 0.0, 9.0),
    ("Medial mammary", 0.0, 9.0),
    ("Mammary branches", 0.0, 9.0),
    ("Mental nerve", 0.0, 0.0),
    ("Perforating veins", 0.0, 0.0),
];

/// How steeply what runs in the fat climbs into it
const SLOPE: f32 = 0.7;

impl Fat {
    /// How much a place goes by the field for the skin
    fn share(&self, p: Vec3, sheet: &Sheet) -> f32 {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let on = sheet.fine.near(q, 0.1).unwrap().at;
        self.skin.closest(on.into(), 0.08).map_or(0.0, |s| by_skin((sheet.over(q) / on.distance(s.1.into()).max(1e-4)).max(0.0)))
    }

    /// Where a point of a vessel goes, and how much it goes by the field for the skin. `high` says how sure
    /// it is that it belongs into the fat: then it is lifted from under the fascia too.
    fn lift(&self, p: Vec3, r: f32, high: f32, cover: &Cover, sheet: &Sheet) -> (Vec3, f32) {
        let m = Vec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
        let q = p * m;
        let h = sheet.over(q);
        if h < 0.0002 && high == 0.0 || h < -0.016 {
            return (p, 0.0);
        }
        let on = sheet.fine.near(q, 0.1).unwrap().at;
        let Some((_, at, t)) = self.skin.closest(on.into(), 0.08) else { return (p, 0.0) };
        let at = Vec3::from(at);
        // outside the skin, as around an ear
        if h > 0.0 {
            let near = self.skin.closest(q.into(), 0.08).unwrap();
            if (q - Vec3::from(near.1)).dot(cover.nrm[self.tri[near.2 as usize][0] as usize]) > 0.0 {
                return (p, 1.0);
            }
        }
        let room = on.distance(at).max(1e-4);
        let up = (at - on) / room;
        // Half of it looks out of the fat
        let top = self.top.nearest((on + up * 1e-5).into(), up.into(), room + 0.0005).map_or_else(|| self.tri[t as usize].iter().map(|&v| self.high[v as usize]).sum::<f32>() / 3.0, |h| h.t);
        let want = top + 0.35 * r + 0.0001;
        let calm = step(0.004, 0.016, self.nodes.distance(q.into(), 0.02));
        let much = calm * (step(0.10, 0.45, h / room)).max(high * step(-0.016, -0.006, h));
        if h > want {
            return (p, by_skin(h / room));
        }
        let to = q.lerp(on + up * want, much);
        (to * m, by_skin((sheet.over(to) / room).max(0.0)))
    }

    fn thread(&self, p: &mut Part, ends: &Bvh, cover: &Cover, sheet: &Sheet) -> (usize, usize, f32) {
        let run = RUNS.iter().find(|r| p.name.starts_with(r.0) && r.2 > r.1);
        let mut sum = (0, 0, 0f32);
        for l in &mut p.lines {
            // Where it joins a deep vessel it stays with that
            let mut far = vec![1f32; l.len()];
            for back in [false, true] {
                let at = |i: usize| if back { l.len() - 1 - i } else { i };
                if ends.distance(l[at(0)].p.into(), 0.004) < 0.0035 + l[at(0)].r {
                    let mut s = 0.0;
                    for i in 0..l.len() {
                        s += if i > 0 { l[at(i)].p.distance(l[at(i - 1)].p) } else { 0.0 };
                        far[at(i)] = far[at(i)].min(step(0.0, 0.025, s));
                    }
                }
            }
            let sure = |p: Vec3, far: f32| run.map_or(0.0, |r| far * step(r.1 - 0.02, r.1 + 0.01, p.y) * step(r.2 + 0.02, r.2 - 0.02, p.y));
            let there: Vec<(Vec3, f32)> = l.iter().zip(&far).map(|(q, f)| self.lift(q.p, q.r, sure(q.p, *f), cover, sheet)).collect();
            if there.iter().all(|t| t.1 == 0.0) {
                continue;
            }
            let mut out: Vec<flow::Pt> = vec![];
            let mut was: Vec<Vec3> = vec![];
            for i in 0..l.len() {
                let (a, to) = (l[i], there[i]);
                out.push(flow::Pt { p: to.0, cover: to.1, ..a });
                was.push(a.p);
                // Long straight stretches get points between, where they would cut through the fat
                if let Some(b) = l.get(i + 1) {
                    let n = (a.p.distance(b.p) / 0.006).ceil().min(12.0) as usize;
                    let mid: Vec<flow::Pt> = (1..n)
                        .map(|k| {
                            let f = k as f32 / n as f32;
                            let (r, at) = (a.r + (b.r - a.r) * f, a.p.lerp(b.p, f));
                            let (p, s) = self.lift(at, r, sure(at, far[i] + (far[i + 1] - far[i]) * f), cover, sheet);
                            flow::Pt { p, r, cover: s, skin: flow::blend(&a.skin, &b.skin, f), ..a }
                        })
                        .collect();
                    let line = |f: f32| there[i].0.lerp(there[i + 1].0, f);
                    let steep = (there[i].0.distance(a.p) - there[i + 1].0.distance(b.p)).abs() > SLOPE * a.p.distance(b.p);
                    if steep || mid.iter().enumerate().any(|(k, q)| q.p.distance(line((k + 1) as f32 / n as f32)) > 0.0004) {
                        was.extend((1..n).map(|k| a.p.lerp(b.p, k as f32 / n as f32)));
                        out.extend(mid);
                    }
                }
            }
            // It climbs into the fat at a slant, never in one step
            let up: Vec<f32> = out.iter().zip(&was).map(|(q, w)| q.p.distance(*w)).collect();
            let mut most = up.clone();
            for back in [false, true] {
                let at = |i: usize| if back { up.len() - 1 - i } else { i };
                for i in 1..up.len() {
                    most[at(i)] = most[at(i)].min(most[at(i - 1)] + SLOPE * was[at(i)].distance(was[at(i - 1)]));
                }
            }
            for i in 0..out.len() {
                if most[i] < up[i] - 1e-5 {
                    out[i].p = was[i].lerp(out[i].p, most[i] / up[i]);
                    out[i].cover = self.share(out[i].p, sheet).min(out[i].cover);
                }
                sum.0 += (out[i].cover > 0.0) as usize;
                sum.1 += (most[i] > 0.0003) as usize;
                sum.2 = sum.2.max(most[i]);
            }
            *l = out;
        }
        sum
    }
}
