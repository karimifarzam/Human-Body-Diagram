//! The fat between the skin and the fascia. The source has none, but both of its bounds are there: this is
//! the skin's own surface let down by the thickness of the skin, cut into regions, with walls that go down to
//! the fascia, so that a region that is taken away leaves an edge as deep as the fat is there.
//!
//! In the woman the fascia goes with the field for all inside and the skin with its own, and what lies
//! between goes by both. How much by which is worked out here, for the fat and for all that runs in it.
use crate::steady::{HashMap, HashSet};
use crate::{
    Part,
    bvh::Bvh,
    classify::{mat, sys},
    cover::Cover,
    fascia::{Sheet, step},
    geom,
    woman::{HIS, Key, Outline, Source, key},
};
use glam::{Vec2, Vec3, Vec3A};
use rayon::prelude::*;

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

/// Rows of a wall from the surface of the fat down to the fascia, as shares of the way
pub const ROWS: usize = 4;
const DOWN: [f32; ROWS] = [0.0, 0.34, 0.67, 1.0];
/// How much of the way from the fascia to the skin has to be left for the fat
const LEAST: f32 = 0.55;

/// How much something goes by the field for the skin that lies at this share of the way from the fascia to it
pub fn by_skin(share: f32) -> f32 {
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

/// The skin between the legs, which is another in each body
const BETWEEN: &str = "Urogenital region";

pub struct Fat {
    pub skin: Bvh,
    /// its outer surface, and how high that is above the fascia below each corner of the skin
    pub top: Bvh,
    pub high: Vec<f32>,
    /// where the fat ends below each corner of the edge of the skin between the legs, and how much it goes by the
    /// field for the skin there
    pub rim: HashMap<Key, (Vec3, f32)>,
}

pub fn build(parts: &mut Vec<Part>, cover: &Cover, sheet: &Sheet, her: Option<&Source>) -> Fat {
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
    if let Some(line) = her.map(|w| w.outline()) {
        // The fat of the breast reaches as far as her gland, which is further than the region of the skin
        let near = |v: u32| Outline::faces(cover.pos[v as usize], cover.nrm[v as usize]);
        let was = Bvh::new(cover.tri.iter().map(|t| t.map(|i| top[i as usize].into())).collect());
        let mut to: HashMap<u32, Vec3> = HashMap::default();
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
        // but not so far that a triangle turns over
        for round in 0..6 {
            let flat = |q: [Vec3; 3]| (q[1] - q[0]).cross(q[2] - q[0]);
            let turned: HashSet<u32> = cover
                .tri
                .iter()
                .filter(|t| t.iter().any(|v| to.contains_key(v)))
                .filter(|t| {
                    let (old, new) = (flat(t.map(|v| top[v as usize])), flat(t.map(|v| to.get(&v).copied().unwrap_or(top[v as usize]))));
                    old.dot(new) < 0.15 * old.length_squared()
                })
                .flatten()
                .copied()
                .filter(|v| to.contains_key(v))
                .collect();
            for v in turned {
                if round < 5 {
                    let q = to.get_mut(&v).unwrap();
                    *q = q.lerp(top[v as usize], 0.5);
                } else {
                    to.remove(&v);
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
    let crumbs = tidy(&cover.tri, &mut piece);
    println!("  fat: {crumbs} triangles stood apart from their region, or out of its border");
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
    let mut share: Vec<f32> = (0..n).map(|v| by_skin(high[v] / room[v].max(1e-5))).collect();
    if let Some(w) = her {
        // Where there is next to no fat this jumps from corner to corner, which would fold the surface wherever the
        // two fields lie apart. So it goes down no faster than the surface can follow.
        let apart: Vec<f32> = top.par_iter().map(|p| w.apart(*p)).collect();
        for _ in 0..80 {
            let old = share.clone();
            share.par_iter_mut().enumerate().for_each(|(i, s)| {
                for &j in cover.adj.of(i) {
                    let j = j as usize;
                    *s = s.max(old[j] - 0.35 * top[i].distance(top[j]) / apart[i].max(apart[j]).max(1e-4));
                }
            });
        }
    }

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
        let mut to: HashMap<u32, u32> = HashMap::default();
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
        let mut side: HashMap<u32, Vec3> = HashMap::default();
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
            let c = DOWN.map(|r| put(&mut p, up.lerp(low, r), out, v, share[v as usize] * by_skin(at(r)) / by_skin(at(0.0)).max(1e-3), true));
            p.column.insert(to[&v], c);
        }
        let flat = walled(p.tri.iter().flatten().copied().collect(), &p.column, 0);
        p.tri = flat.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
        made.push(p);
    }
    let all: usize = made.iter().map(|p| p.tri.len()).sum();
    made.push(membrane(parts, cover, &use_tri, &top, &foot));
    let between = |t: usize| parts[cover.of[cover.from[t] as usize].0].name == BETWEEN;
    let edge: HashSet<u32> = (0..cover.tri.len()).filter(|&t| !between(t)).flat_map(|t| cover.tri[t]).collect();
    let inner: Vec<[u32; 3]> = (0..cover.tri.len()).filter(|&t| between(t)).map(|t| cover.tri[t]).collect();
    let rim: HashMap<Key, (Vec3, f32)> = inner.iter().flatten().filter(|v| edge.contains(v)).map(|&v| (key(cover.pos[v as usize]), (top[v as usize], share[v as usize]))).collect();
    made.push(dartos(cover, &inner, &edge, &top));
    println!("  fat: {} regions, {} triangles, {} of them walls", made.len(), all, all - kept.len());

    parts.extend(made);
    Fat { skin: shell, top: Bvh::new(kept.iter().map(|t| t.map(|i| top[i as usize].into())).collect()), high, rim }
}

/// Crumbs of a region that hang on the rest of it by a corner at most, and teeth along its border, go to the
/// region they lie in
fn tidy(tri: &[[u32; 3]], piece: &mut [Option<usize>]) -> usize {
    let edge = |t: usize, k: usize| (tri[t][k], tri[t][(k + 1) % 3]);
    let at: HashMap<(u32, u32), usize> = (0..tri.len()).flat_map(|t| (0..3).map(move |k| (t, k))).map(|(t, k)| (edge(t, k), t)).collect();
    let next = |t: usize| (0..3).filter_map(|k| at.get(&(edge(t, k).1, edge(t, k).0)).copied()).collect::<Vec<_>>();
    let mut seen = vec![false; tri.len()];
    let mut lumps: Vec<Vec<usize>> = vec![];
    for t in 0..tri.len() {
        if seen[t] || piece[t].is_none() {
            continue;
        }
        seen[t] = true;
        let mut lump = vec![t];
        let mut k = 0;
        while k < lump.len() {
            for o in next(lump[k]) {
                if !seen[o] && piece[o] == piece[t] {
                    seen[o] = true;
                    lump.push(o);
                }
            }
            k += 1;
        }
        lumps.push(lump);
    }
    let mut moved = 0;
    let crumbs: Vec<&Vec<usize>> = lumps.iter().filter(|l| l.len() < 60 && lumps.iter().any(|o| o.len() > l.len() && piece[o[0]] == piece[l[0]])).collect();
    for lump in crumbs {
        let mut round: std::collections::BTreeMap<usize, usize> = Default::default();
        lump.iter().flat_map(|&t| next(t)).filter_map(|o| piece[o].filter(|k| Some(*k) != piece[lump[0]])).for_each(|k| *round.entry(k).or_default() += 1);
        if let Some((&k, _)) = round.iter().max_by_key(|x| x.1) {
            lump.iter().for_each(|&t| piece[t] = Some(k));
            moved += lump.len();
        }
    }
    // Teeth: triangles with one neighbour at most in their own region, and two in another
    for _ in 0..12 {
        let teeth: Vec<(usize, usize)> = (0..tri.len())
            .filter_map(|t| {
                let own = piece[t]?;
                let round: Vec<usize> = next(t).iter().filter_map(|&o| piece[o]).collect();
                round.iter().copied().find(|&k| k != own && round.iter().filter(|&&x| x == k).count() > 1).map(|k| (t, k))
            })
            .collect();
        moved += teeth.len();
        if teeth.is_empty() {
            break;
        }
        teeth.into_iter().for_each(|(t, k)| piece[t] = Some(k));
    }
    moved
}

/// Penis and scrotum have no fat under their skin. A sheet of fibres and smooth muscle takes its place.
fn dartos(cover: &Cover, tri: &[[u32; 3]], edge: &HashSet<u32>, top: &[Vec3]) -> Part {
    let far = geom::dijkstra(&cover.pos, &cover.adj, &tri.iter().flatten().filter(|v| edge.contains(v)).copied().collect::<Vec<_>>());
    let mut p = Part {
        name: "Dartos fascia".into(),
        side: "l".into(),
        path: vec!["Subcutaneous tissue".into(), "Regions of human body".into()],
        sys: sys("fat"),
        mat: mat::FILM,
        mirrored: true,
        sex: HIS,
        ..Default::default()
    };
    let mut to: HashMap<u32, u32> = HashMap::default();
    for t in tri {
        p.tri.push(t.map(|v| {
            *to.entry(v).or_insert_with(|| {
                let v = v as usize;
                // It begins where the fat ends
                let q = top[v].lerp(cover.pos[v] - cover.nrm[v] * 0.0007, step(0.0, 0.010, far[v]));
                p.pos.push(q);
                p.nrm.push(cover.nrm[v]);
                p.uv.push(Vec2::new(4.0 + (q.x + 0.5 * q.z) / 0.045, 0.5 + (0.90 - q.y) / 0.18));
                p.dense.push(0.50);
                p.mask.push(0.45);
                p.skin.push(cover.skin[v]);
                p.pos.len() as u32 - 1
            })
        }));
    }
    p.flat = vec![false; p.pos.len()];
    p
}

/// Below the navel a sheet of fibres runs through the fat of the belly. It ends on the fascia of the thigh.
fn membrane(parts: &[Part], cover: &Cover, used: &[bool], top: &[Vec3], foot: &[Vec3]) -> Part {
    const OVER: [&str; 5] = ["Umbilical region", "Umbilicus", "Hypogastric region", "Inguinal region", "Lateral region of abdomen"];
    let of: Vec<bool> = cover.of.iter().map(|(i, _)| OVER.contains(&parts[*i].name.as_str())).collect();
    let navel = {
        let p = &parts.iter().find(|p| p.name == "Umbilicus").unwrap().pos;
        p.iter().map(|p| p.y).sum::<f32>() / p.len() as f32
    };
    // Its outline is a smooth line across the triangles, where this passes one half
    let mut on = vec![(0f32, 0f32); cover.pos.len()];
    for (t, tri) in cover.tri.iter().enumerate() {
        for &v in tri {
            let o = &mut on[v as usize];
            *o = (o.0 + (used[t] && of[cover.from[t] as usize]) as u8 as f32, o.1 + 1.0);
        }
    }
    let mut on: Vec<f32> = on.into_iter().map(|(a, b)| a / b.max(1.0)).collect();
    geom::smooth(&mut on, &cover.adj, 14);
    let on: Vec<f32> = on.iter().zip(&cover.pos).map(|(o, p)| o.min(0.5 + (navel + 0.012 - p.y) / 0.02) - 0.5).collect();
    let tri: Vec<[u32; 3]> = (0..cover.tri.len()).filter(|&t| used[t]).map(|t| cover.tri[t]).filter(|t| t.iter().any(|&v| on[v as usize] > 0.0)).collect();
    let end: Vec<u32> = tri.iter().flatten().copied().filter(|&v| on[v as usize] <= 0.0).chain(rim(&tri).into_iter().flat_map(|e| [e.0, e.1]).filter(|&v| cover.pos[v as usize].x > 0.001)).collect();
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
    // A corner of the mesh, or the place on the edge between two of them where the outline crosses it
    let mut to: HashMap<(u32, u32), u32> = HashMap::default();
    let mut corner = |p: &mut Part, a: u32, b: u32| {
        *to.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let (a, b) = (a.min(b) as usize, a.max(b) as usize);
            let k = if a == b { 0.0 } else { on[a] / (on[a] - on[b]) };
            let (low, high) = (foot[a].lerp(foot[b], k), top[a].lerp(top[b], k));
            let up = if a == b { step(0.0, 0.035, far[a]) } else { 0.0 };
            let mut q = low.lerp(high, (0.44 * up).max((0.00035 / low.distance(high).max(1e-5)).min(0.5)));
            // Both halves meet over the groove in the middle
            if top[a].x == 0.0 && top[b].x == 0.0 {
                q.x = 0.0;
            }
            p.pos.push(q);
            // round the body, and down it
            p.uv.push(Vec2::new(4.0 + q.x.atan2(q.z + 0.03) * 0.13 / 0.045, (navel + 0.02 - q.y) / 0.18));
            p.dense.push(0.30 + 0.32 * up);
            p.mask.push(0.0);
            p.skin.push(crate::flow::blend(&cover.skin[a], &cover.skin[b], k));
            p.pos.len() as u32 - 1
        })
    };
    for t in &tri {
        let mut ring: Vec<u32> = vec![];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if on[a as usize] > 0.0 {
                ring.push(corner(&mut p, a, a));
            }
            if (on[a as usize] > 0.0) != (on[b as usize] > 0.0) {
                ring.push(corner(&mut p, a, b));
            }
        }
        p.tri.extend((2..ring.len()).map(|k| [ring[0], ring[k - 1], ring[k]]));
    }
    p.nrm = geom::normals(&p.pos, &p.tri);
    p.nrm.iter_mut().zip(&p.pos).filter(|x| x.1.x == 0.0).for_each(|(n, _)| *n = Vec3::new(0.0, n.y, n.z).normalize_or(Vec3::Z));
    p.flat = vec![false; p.pos.len()];
    p
}
