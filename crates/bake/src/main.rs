//! Offline baker: raw Z-Anatomy geometry in, streamable quantised packs out.
//!
//!     bake <raw dir> <out dir> [--fast]
//!     bake <raw dir> <out dir> --shape    only the finished surfaces, for pipeline/female.py
mod bvh;
mod classify;
mod cover;
mod cut;
mod fascia;
mod fat;
mod flow;
mod grain;
mod lymph;
mod near;
mod pads;
mod geom;
mod rig;
mod shape;
mod steady;
mod threads;
mod woman;

use crate::steady::{HashMap, HashSet};
use bvh::Bvh;
use classify::{Bind, SYS, mat, sys};
use glam::{Vec2, Vec3, Vec3A};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Deserialize, Clone)]
pub struct Raw {
    pub name: String,
    pub side: String,
    pub sys: String,
    pub path: Vec<String>,
    pub parent: Option<String>,
    pub mats: Vec<String>,
    pub patch: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub v: [usize; 2],
    #[serde(default)]
    pub t: [usize; 2],
    #[serde(default)]
    pub splines: Vec<[usize; 2]>,
}

#[derive(Deserialize)]
struct RawBone {
    head: [f32; 3],
    tail: [f32; 3],
}

#[derive(Deserialize)]
struct RawFile {
    structures: Vec<Raw>,
    rig: HashMap<String, RawBone>,
}

#[derive(Default, Clone)]
pub struct Part {
    pub name: String,
    pub side: String,
    pub path: Vec<String>,
    pub sys: usize,
    pub mat: u8,
    /// `true` when the opposite side is an exact mirror image generated on the client
    pub mirrored: bool,
    pub patch: String,
    pub bone: String,
    /// which piece of the organ this is, for organs that were cut
    pub piece: String,
    /// `woman::HERS` or `woman::HIS` for what only one of the two bodies has. Hers lie where they are in her.
    pub sex: u8,
    /// for her own skin and the fat below it: places and normals in the man's body, from which both are carried like what is around them
    home: Option<(Vec<Vec3>, Vec<Vec3>)>,
    /// corners along a cut, which both sides keep, and those on the flat faces of it
    seam: Vec<bool>,
    flat: Vec<bool>,
    /// skin: its normals in the woman
    hers: Vec<Vec3>,
    /// fat: below each corner of its surface that may come to lie on a border, the corners of the wall there
    column: HashMap<u32, [u32; fat::ROWS]>,
    pos: Vec<Vec3>,
    tri: Vec<[u32; 3]>,
    nrm: Vec<Vec3>,
    mask: Vec<f32>,
    uv: Vec<Vec2>,
    ao: Vec<[f32; 2]>,
    thick: Vec<f32>,
    /// fascia: from a film that muscle shines through to a tendinous sheet. Takes the place of the thickness
    dense: Vec<f32>,
    skin: Vec<Skin>,
    lod: [Vec<u32>; 3],
    // muscles
    ends: [Vec<usize>; 2],
    centre: Vec<(Vec3, Skin)>,
    /// where along the centreline the flesh begins and ends, counted in stations; the rest is tendon
    flesh: [f32; 2],
    length: f32,
    run: Option<Run>,
    cover: f32,
    over: Vec<(usize, f32)>,
    /// of a muscle: capsules and ligaments that hide some of it
    veil: Vec<usize>,
    view: [f32; 3],
    /// on the first piece of an organ that was cut: cover and view of all of it
    whole: Option<(f32, [f32; 3])>,
    // tubes
    pub lines: Vec<Vec<flow::Pt>>,
}

#[derive(serde::Deserialize)]
struct SkinPart {
    name: String,
    v: [usize; 2],
    t: [usize; 2],
}

#[derive(Default, Clone, Copy)]
pub struct Skin {
    pub j: [u8; 4],
    pub w: [f32; 4],
}

/// Stations along a muscle's track, and the joint number that stands for the first of them
const STOPS: usize = 16;
const STOP: usize = 240;

/// What the stretch after a pin slides over: a ball, or a ball drawn out along the three axes
#[derive(Clone, Copy)]
struct Over {
    pin: usize,
    /// bone that carries it
    on: usize,
    o: Vec3,
    axes: Vec3,
    r: f32,
    /// direction the muscle cannot pass
    shut: Vec3,
    /// how far from the centre the middle of the muscle has to stay
    clear: f32,
}

/// Half the breadth, height and depth of the rib cage, and its middle
const CHEST: (Vec3, Vec3) = (Vec3::new(0.15, 0.2405, 0.123), Vec3::new(0.0, 1.2209, 0.0029));
/// Shares of the way at which the strips of a sheet carry it, as stations
const ROWS: [usize; 5] = [0, 4, 8, 11, 15];

/// The track a muscle slides along when it works
#[derive(Default, Clone)]
pub struct Run {
    /// where bones hold it, origin first
    pins: Vec<(Vec3, Skin)>,
    /// how far along each is, 0 at the first station and 1 at the last
    on: Vec<f32>,
    /// how broad the muscle is at each
    broad: Vec<f32>,
    /// stations: place, share of belly at that point, and the direction in which it is broad, whose
    /// length says how flat it is: 0 for a round belly, 1 for a sheet
    stops: Vec<(Vec3, f32, Vec3)>,
    round: Option<Over>,
    /// the tendon, and its station, that carries the last pin
    onto: Option<(usize, usize)>,
    /// how far along the muscle each vertex is
    way: Vec<f32>,
    /// which strip of a sheet this is, and the parts that make it up
    sheet: Option<(usize, [usize; 3])>,
}
const LOD_ERR: [f32; 3] = [0.00006, 0.00038, 0.0016];
/// Parts the source has so few faces for that their outline looks angular from near by
const COARSE: [&str; 12] = ["Ulna", "Radius", "Tibia", "Fibula", "Patella", "Femur", "Humerus", "Clavicle", "Scapula", "Pulmonary trunk", "Linea alba", "Tongue"];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, out) = (&a[1], &a[2]);
    let fast = a.iter().any(|x| x == "--fast");
    let t0 = Instant::now();
    let lap = |s: &str| println!("{:6.1}s  {s}", t0.elapsed().as_secs_f32());

    let mut raw: RawFile = serde_json::from_slice(&std::fs::read(format!("{dir}/raw.json")).unwrap()).unwrap();
    let verts = read_f32(&format!("{dir}/verts.f32"));
    let tris = read_u32(&format!("{dir}/tris.u32"));
    let tmat = std::fs::read(format!("{dir}/tmat.u8")).unwrap();
    let curves = read_f32(&format!("{dir}/curves.f32"));
    // The skin arrives a second time as one smooth surface, from pipeline/skin.py
    let skin: HashMap<String, SkinPart> = match std::fs::read(format!("{dir}/skin.json")) {
        Ok(b) => serde_json::from_slice::<Vec<SkinPart>>(&b).unwrap().into_iter().map(|p| (p.name.clone(), p)).collect(),
        Err(_) => HashMap::default(),
    };
    let (skin_v, skin_t) = if skin.is_empty() { (vec![], vec![]) } else { (read_f32(&format!("{dir}/skin_v.f32")), read_u32(&format!("{dir}/skin_t.u32"))) };
    let vat = |i: usize| Vec3::new(verts[i * 3], verts[i * 3 + 1], verts[i * 3 + 2]);
    let cat = |i: usize| (Vec3::new(curves[i * 4], curves[i * 4 + 1], curves[i * 4 + 2]), curves[i * 4 + 3]);

    // The source calls the fibres that climb to the skull "ascending"; the accepted names go by the
    // direction of pull from the spine, so the upper fibres are the descending part.
    for r in &mut raw.structures {
        if r.name.contains("part of trapezius muscle") {
            r.name = if r.name.contains("Ascending") { r.name.replace("Ascending", "Descending") } else { r.name.replace("Descending", "Ascending") };
        }
        // All the veins between the ribs of a side go by the name of the uppermost there
        if r.name.ends_with("superior intercostal vein") {
            r.name = r.name.replace("superior intercostal vein", "posterior intercostal veins");
        }
    }

    // ---- A few one-sided structures reached us without their side ----
    let mid_x = |r: &Raw| if r.kind == "mesh" { (0..r.v[1]).map(|k| vat(r.v[0] + k).x).sum::<f32>() / r.v[1].max(1) as f32 } else { let v: Vec<f32> = r.splines.iter().flat_map(|s| (0..s[1]).map(|k| cat(s[0] + k).0.x)).collect(); v.iter().sum::<f32>() / v.len().max(1) as f32 };
    let sides: HashSet<(String, String, String, String)> = raw.structures.iter().map(|r| (r.sys.clone(), r.name.clone(), r.patch.clone().unwrap_or_default(), r.side.clone())).collect();
    raw.structures.retain_mut(|r| {
        let has = |s: &str| sides.contains(&(r.sys.clone(), r.name.clone(), r.patch.clone().unwrap_or_default(), s.to_string()));
        if !r.side.is_empty() || !(has("l") || has("r")) || mid_x(r).abs() < 0.012 {
            return true;
        }
        let s = if mid_x(r) > 0.0 { "l" } else { "r" };
        println!("  {} has no side: {}", r.name, if has(s) { "dropped, a sided copy exists".into() } else { format!("taken as {s}") });
        let keep = !has(s);
        r.side = s.into();
        keep
    });

    // ---- Pair left and right; keep one copy when they mirror exactly ----
    let mut key: HashMap<(String, String, String, String), usize> = HashMap::default();
    for (i, r) in raw.structures.iter().enumerate() {
        key.insert((r.sys.clone(), r.name.clone(), r.patch.clone().unwrap_or_default(), r.side.clone()), i);
    }
    let mut parts: Vec<Part> = vec![];
    let mx = Vec3::new(-1.0, 1.0, 1.0);
    let mut dropped = HashSet::default();
    for (i, r) in raw.structures.iter().enumerate() {
        let other = |s: &str| key.get(&(r.sys.clone(), r.name.clone(), r.patch.clone().unwrap_or_default(), s.to_string())).copied();
        let mut mirrored = false;
        if r.side == "l" {
            if let Some(o) = other("r") {
                let q = &raw.structures[o];
                let same = if r.kind == "mesh" {
                    r.v[1] == q.v[1] && (0..r.v[1]).all(|k| (vat(r.v[0] + k) * mx).distance(vat(q.v[0] + k)) < 4e-4)
                } else {
                    r.splines.len() == q.splines.len()
                        && r.splines.iter().zip(&q.splines).all(|(a, b)| a[1] == b[1] && (0..a[1]).all(|k| (cat(a[0] + k).0 * mx).distance(cat(b[0] + k).0) < 4e-4))
                };
                // Small ligaments and patches that differ slightly read better perfectly symmetric.
                mirrored = same || matches!(r.sys.as_str(), "2" | "3" | "9") || r.name == "Common flexor tendon sheath";
                if mirrored {
                    dropped.insert(o);
                }
            } else {
                mirrored = r.sys == "2" || r.sys == "3";
            }
        }
        let (s, m) = classify::classify(&r.sys, &r.name, &r.path, r.kind == "curve");
        let mut p = Part {
            name: r.name.clone(),
            side: r.side.clone(),
            path: r.path.clone(),
            sys: s,
            mat: m,
            mirrored,
            patch: match r.patch.as_deref().unwrap_or_default() {
                e if !classify::turned(&r.name, r.parent.as_deref().unwrap_or_default()) => e.into(),
                e if e.starts_with('o') => e.replacen('o', "e", 1),
                e => e.replacen('e', "o", 1),
            },
            bone: r.parent.clone().unwrap_or_default(),
            ..Default::default()
        };
        let smooth = (s == sys("skin") && r.kind == "mesh").then(|| skin.get(&r.name)).flatten();
        if let Some(q) = smooth {
            if r.side == "r" {
                dropped.insert(i);
            }
            let at = |k: usize| &skin_v[(q.v[0] + k) * 8..];
            p.mirrored = true;
            p.pos = (0..q.v[1]).map(|k| Vec3::from_slice(at(k))).collect();
            p.nrm = (0..q.v[1]).map(|k| Vec3::from_slice(&at(k)[3..])).collect();
            p.mask = (0..q.v[1]).map(|k| at(k)[6]).collect();
            p.uv = (0..q.v[1]).map(|k| Vec2::new(at(k)[7], 0.0)).collect();
            p.tri = skin_t[q.t[0] * 3..(q.t[0] + q.t[1]) * 3].chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        } else if r.kind == "mesh" {
            p.pos = (0..r.v[1]).map(|k| vat(r.v[0] + k)).collect();
            let keep: Vec<usize> = (r.t[0]..r.t[0] + r.t[1]).collect();
            p.tri = keep.iter().map(|&k| [tris[k * 3], tris[k * 3 + 1], tris[k * 3 + 2]]).collect();
            let second: Vec<bool> = r.mats.iter().map(|m| matches!(m.as_str(), "Tendon" | "Cartilage" | "Ligament" | "Teeth-roots")).collect();
            let mut acc = vec![[0f32; 2]; p.pos.len()];
            for (k, t) in p.tri.iter().enumerate() {
                let is = second.get(tmat[keep[k]] as usize).copied().unwrap_or(false) && m != mat::LIGAMENT && m != mat::CARTILAGE;
                for &i in t {
                    acc[i as usize][0] += is as u8 as f32;
                    acc[i as usize][1] += 1.0;
                }
            }
            p.mask = acc.iter().map(|a| if a[1] > 0.0 { a[0] / a[1] } else { 0.0 }).collect();
        } else {
            p.lines = r.splines.iter().map(|s| (0..s[1]).map(|k| flow::Pt { p: cat(s[0] + k).0, r: cat(s[0] + k).1, ..Default::default() }).collect()).collect();
        }
        // One attachment area in ten has the name of the other side in the source
        if s == sys("patch") && mirrored && p.pos.iter().map(|q| q.x).sum::<f32>() < -0.003 * p.pos.len() as f32 {
            p.pos.iter_mut().for_each(|q| q.x = -q.x);
            p.tri.iter_mut().for_each(|t| t.swap(1, 2));
            p.bone = match p.bone.strip_suffix(".r") {
                Some(n) => format!("{n}.l"),
                None => p.bone.strip_suffix(".l").map_or(p.bone.clone(), |n| format!("{n}.r")),
            };
        }
        parts.push(p);
    }
    let mut k = 0;
    parts.retain(|p| {
        k += 1;
        // The seam down the middle of the belly is no attachment of the straight muscle beside it
        let seam = p.name == "Rectus abdominis muscle" && p.bone.contains("seventh rib");
        !dropped.contains(&(k - 1)) && !p.name.starts_with("Central canal") && !seam
    });
    add_kidneys(&mut parts, dir);
    println!("parts {} (mirrored on client: {})", parts.len(), parts.iter().filter(|p| p.mirrored).count());

    // ---- Clean up meshes ----
    let coarse = |n: &str| COARSE.contains(&n.trim_end_matches(".l").trim_end_matches(".r"));
    let fresh: Vec<bool> = parts.iter().map(|p| !p.tri.is_empty() && p.nrm.is_empty()).collect();
    parts.par_iter_mut().zip(&fresh).filter(|x| *x.1).for_each(|(p, _)| {
        weld(p);
        let adj = geom::Adj::new(p.pos.len(), &p.tri);
        let (c, n) = geom::components(&adj);
        geom::orient(&p.pos, &mut p.tri, &c, n);
        geom::face_out(&p.pos, &mut p.tri, &c, n);
        p.nrm = geom::normals(&p.pos, &p.tri);
        if coarse(&p.name) && p.sys != sys("patch") {
            round(p);
        }
    });
    // What muscles attach to, by name and side
    let on: HashSet<&str> = parts.iter().filter(|p| p.sys == sys("patch")).map(|p| p.bone.as_str()).collect();
    let grounds: HashMap<String, Ground> = parts
        .iter()
        .filter(|p| p.sys != sys("patch") && !p.tri.is_empty())
        .flat_map(|p| {
            let key = |side: &str| if side.is_empty() { p.name.clone() } else { format!("{}.{side}", p.name) };
            [(key(&p.side), 1.0), (key(if p.mirrored { "r" } else { &p.side }), -1.0)].into_iter().take(1 + p.mirrored as usize).filter(|k| on.contains(k.0.as_str())).map(|(k, x)| (k, Ground::new(p, x)))
        })
        .collect();
    parts.par_iter_mut().zip(&fresh).filter(|x| *x.1).for_each(|(p, _)| {
        if p.sys == sys("patch") && let Some(g) = grounds.get(&p.bone) {
            settle(p, g, coarse(&p.bone));
        }
        let adj = geom::Adj::new(p.pos.len(), &p.tri);
        if p.mat == mat::MUSCLE || p.mat == mat::HEART {
            geom::smooth(&mut p.mask, &adj, 5);
        } else {
            geom::smooth(&mut p.mask, &adj, 1);
        }
        paint(p);
    });
    share_normals(&mut parts, sys("brain"));
    lap("meshes cleaned");

    // ---- Joint centres from articular cartilage, then the rig ----
    let bone = |n: &str| parts.iter().find(|p| p.sys == sys("bone") && p.name == n && p.side != "r").unwrap();
    let cart = |n: &str, f: &dyn Fn(Vec3, Vec3) -> bool| -> (Vec<Vec3>, Vec<Vec3>) {
        let b = bone(n);
        (0..b.pos.len()).filter(|&i| b.mask[i] > 0.75 && f(b.pos[i], b.nrm[i])).map(|i| (b.pos[i], b.nrm[i])).unzip()
    };
    let (hp, _) = cart("Femur", &|p, _| p.y > 0.8);
    let (sp, _) = cart("Humerus", &|p, _| p.y > 1.3);
    let (ep, en) = cart("Humerus", &|p, _| p.y < 1.2);
    let (kp, kn) = cart("Femur", &|p, n| p.y < 0.55 && n.y < 0.3);
    let (ap, an) = cart("Talus", &|p, n| n.y > 0.45 && p.z < bone("Talus").pos.iter().map(|q| q.z).fold(f32::MIN, f32::max) - 0.02);
    let (hc, hr) = geom::fit_sphere(&hp);
    let (sc, sr) = geom::fit_sphere(&sp);
    let el = geom::fit_hinge(&ep, &en);
    let kn_ = geom::fit_hinge(&kp, &kn);
    let an_ = geom::fit_hinge(&ap, &an);
    let jaw = bone("Mandible");
    let top = jaw.pos.iter().filter(|p| p.x > 0.03 && p.z < 0.0).map(|p| p.y).fold(f32::MIN, f32::max);
    let cd: Vec<Vec3> = jaw.pos.iter().copied().filter(|p| p.x > 0.03 && p.y > top - 0.008 && p.z < 0.012).collect();
    let mut jc = cd.iter().sum::<Vec3>() / cd.len().max(1) as f32;
    jc.x = 0.0;
    println!("hip {hc:.4} r{hr:.4} | shoulder {sc:.4} r{sr:.4} | elbow {:.4} axis {:.3} r{:.4} | knee {:.4} axis {:.3} r{:.4} | ankle {:.4} axis {:.3} r{:.4} | jaw {jc:.4}", el.0, el.1, el.2, kn_.0, kn_.1, kn_.2, an_.0, an_.1, an_.2);
    let rb: HashMap<String, (Vec3, Vec3)> = raw.rig.iter().map(|(k, b)| (k.clone(), (b.head.into(), b.tail.into()))).collect();
    let fits = rig::Fits { hip: hc, shoulder: sc, elbow: (el.0, el.1), knee: (kn_.0, kn_.1), ankle: (an_.0, an_.1), jaw: jc };
    let rg = rig::build(&rb, &fits);
    println!("joints {} dofs {}", rg.joints.len(), rg.dofs.len());

    // ---- One BVH per joint over the bones it carries ----
    let nj = rg.joints.len();
    let mut jt: Vec<Vec<[Vec3A; 3]>> = vec![vec![]; nj];
    for p in parts.iter().filter(|p| p.sys == sys("bone")) {
        let Some(j) = rig::bone_joint(&p.name, &p.side) else { continue };
        let mut add = |j: usize, f: Vec3| jt[j].extend(p.tri.iter().map(|t| t.map(|i| Vec3A::from(p.pos[i as usize] * f))));
        add(rg.idx[&j], Vec3::ONE);
        if p.mirrored {
            add(rg.idx[&rig::mirror(&j)], mx);
        }
    }
    let d = &parts.iter().find(|p| p.name == "Diaphragm").unwrap();
    jt[rg.idx["diaphragm"]] = d.tri.iter().filter(|t| t.iter().all(|&i| d.mask[i as usize] > 0.6)).map(|t| t.map(|i| d.pos[i as usize].into())).collect();
    let jb: Vec<Bvh> = jt.into_par_iter().map(Bvh::new).collect();

    // ---- Attachments ----
    let patches: Vec<(String, bool, String, Bvh)> = parts
        .iter()
        .filter(|p| p.sys == sys("patch"))
        .flat_map(|p| {
            let mk = |f: Vec3| Bvh::new(p.tri.iter().map(|t| t.map(|i| Vec3A::from(p.pos[i as usize] * f))).collect());
            let mut v = vec![(p.name.clone(), p.patch.starts_with('o'), p.bone.clone(), mk(Vec3::ONE))];
            if p.mirrored {
                v.push((p.name.clone(), p.patch.starts_with('o'), swap_side(&p.bone), mk(mx)));
            }
            v
        })
        .collect();

    for (n, _) in classify::ORIGIN {
        assert!(parts.iter().any(|p| p.sys == sys("muscle") && p.name == n), "no {n}");
    }
    let ribs: Vec<Bvh> = (1..=12)
        .map(|r| {
            let own = |p: &&Part| p.sys == sys("bone") && p.side != "r" && (rig::cartilage_rib(&p.name) == Some(r) || rig::bone_joint(&p.name, "") == Some(format!("rib{r}")));
            Bvh::new(parts.iter().filter(own).flat_map(|p| p.tri.iter().map(|t| t.map(|i| p.pos[i as usize].into()))).collect())
        })
        .collect();

    // ---- Muscles: fibre field; everything: skin weights ----
    let fibres: Vec<Option<(Vec<f32>, Vec<Vec2>, Vec<u32>, Vec<[u32; 3]>, f32, [Vec<usize>; 2])>> = parts
        .par_iter()
        .map(|p| (p.sys == sys("muscle") && !p.tri.is_empty()).then(|| muscle_field(p, &patches, &rg, &jb, &ribs)))
        .collect();
    let mut ts: Vec<Vec<f32>> = vec![vec![]; parts.len()];
    for (i, f) in fibres.into_iter().enumerate() {
        let Some((t, uv, src, tri, len, ends)) = f else { continue };
        let p = &mut parts[i];
        let pick = |v: &Vec<Vec3>| src.iter().map(|&s| v[s as usize]).collect::<Vec<_>>();
        p.pos = pick(&p.pos);
        p.nrm = pick(&p.nrm);
        p.mask = src.iter().map(|&s| p.mask[s as usize]).collect();
        p.tri = tri;
        p.uv = uv;
        p.length = len;
        p.ends = ends;
        ts[i] = t;
    }
    lap("fibre fields");
    parts.par_iter_mut().for_each(|p| p.lines.iter_mut().for_each(|l| *l = flow::thin(l, 0.00014)));
    let sheet = fascia::build(&mut parts, &rg, &jb);
    lap("fascia");
    lymph::build(&mut parts, &sheet);
    lap("lymph vessels");
    // Skin goes along with the fascia below, and so do the veins and nerves between them
    parts.par_iter_mut().for_each(|p| {
        let key = SYS[p.sys];
        if key == "skin" && !p.tri.is_empty() {
            // Ears have none
            let rest = Skin { j: [rg.idx[if p.name == "Urogenital region" { "pelvis" } else { "skull" }] as u8, 0, 0, 0], w: [1.0, 0.0, 0.0, 0.0] };
            let own = |q: &Vec3, n: &Vec3| sheet.carry(*q, *n, &rg).filter(|_| p.name != "Urogenital region");
            let to: Vec<Option<Skin>> = p.pos.iter().zip(&p.nrm).map(|(q, n)| own(q, n).or_else(|| sheet.carry(*q, Vec3::ZERO, &rg).filter(|_| q.y < 1.4))).collect();
            p.skin = to.into_iter().map(|k| k.unwrap_or(rest)).collect();
        } else if matches!(key, "artery" | "vein" | "nerve") {
            for q in p.lines.iter_mut().flatten() {
                let d = sheet.over(q.p);
                if d > -0.0005 && d < 0.05 {
                    if let Some(k) = sheet.carry(q.p, Vec3::ZERO, &rg) {
                        q.skin = k;
                    }
                }
            }
        }
    });
    lap("carried by the fascia");
    let gone: Vec<bool> = parts.iter().map(|p| p.sys == sys("deep") && fascia::REPLACED.contains(&p.name.as_str())).collect();
    let mut k = gone.iter();
    parts.retain(|_| !k.next().unwrap());
    let mut k = gone.iter().chain(std::iter::repeat(&false));
    ts.retain(|_| !k.next().unwrap());
    flow::supplement(&mut parts);
    flow::motor_pathway(&mut parts, &rg);
    ts.resize(parts.len(), vec![]);
    parts.par_iter_mut().zip(&ts).for_each(|(p, t)| weights(p, t, &rg, &jb));
    parts.par_iter_mut().zip(&ts).for_each(|(p, t)| ruler(p, t, &rg, &jb));
    parts.par_iter_mut().zip(&ts).for_each(|(p, t)| centreline(p, t));
    join(&mut parts);
    sheets(&mut parts);
    tails(&mut parts);
    lap("skin weights");
    cut::apply(&mut parts);
    pads::folds(&mut parts);
    pads::lining(&mut parts);
    lap("organs cut");
    if a.iter().any(|x| x == "--shape") {
        shape::dump(out, &parts, &rg);
        return lap("written for pipeline/female");
    }
    let mut cover = cover::Cover::new(&parts, sys("skin"));
    cover.settle(&mut parts, &rg);
    cover.lend(&mut parts);
    lap("skin settled");
    let source = woman::Source::read(dir);
    let layer = fat::build(&mut parts, &cover, &sheet, source.as_ref());
    threads::lay(&mut parts, &layer, &cover, &sheet, &rg, source.as_ref());
    pads::build(&mut parts, &cover, &sheet, &rg);
    lap("fat");
    let her = source.map(|s| woman::join(&mut parts, s, &layer, &rg, &jb));
    if let Some(w) = &her {
        woman::light(&mut parts, w);
    }
    lap("the woman's own parts");

    // ---- Levels of detail as nested vertex subsets ----
    let whole = [sys("skin"), sys("fascia"), sys("fat"), sys("brain")];
    parts.par_iter_mut().filter(|p| !p.tri.is_empty() && (!whole.contains(&p.sys) || p.sex == woman::HERS)).for_each(|p| lods(p, her.as_ref()));
    for s in whole {
        lods_joined(&mut parts, s, her.as_ref());
    }
    // Nothing may hang between the hand and the hip beside it
    for p in &parts {
        let to = |k: &Skin, z: std::ops::RangeInclusive<i32>| k.j.iter().zip(k.w).filter(|x| (*x.0 as usize) < rg.joints.len() && z.contains(&classify::zone(&rg.joints[*x.0 as usize].name).1)).map(|x| x.1).sum::<f32>();
        let both = |k: &[&Skin]| k.iter().any(|k| to(k, 3..=8) > 0.02) && k.iter().any(|k| to(k, 10..=15) > 0.02);
        let sheet = p.tri.iter().filter(|t| both(&t.map(|v| &p.skin[v as usize]))).count();
        let cord = p.lines.iter().flat_map(|l| l.windows(2)).filter(|w| both(&[&w[0].skin, &w[1].skin])).count();
        if sheet + cord > 0 {
            println!("  {} {} hangs between hand and hip in {} places", p.name, p.side, sheet + cord);
        }
    }
    if a.iter().any(|x| x == "--stray") {
        stray(&parts, her.as_ref());
        if let Some(w) = &her {
            folded(&parts, w);
        }
        return lap("measured");
    }
    lap("levels of detail");

    // ---- Occlusion, thickness ----
    let hollow = |p: &Part| matches!(p.mat, mat::FASCIA | mat::BURSA | mat::CLEAR | mat::FAT);
    let occ = |w: Option<&woman::Woman>, f: &dyn Fn(&Part) -> bool| {
        let mut t: Vec<[Vec3A; 3]> = vec![];
        for p in parts.iter().filter(|p| f(p) && p.sex != if w.is_some() { woman::HIS } else { woman::HERS }) {
            for c in p.lod[1].chunks(3) {
                let q = [c[0], c[1], c[2]].map(|i| w.map_or(p.pos[i as usize], |w| w.place(p, i)));
                t.push(q.map(|v| v.into()));
                if p.mirrored {
                    t.push([q[0] * mx, q[2] * mx, q[1] * mx].map(|v| v.into()));
                }
            }
        }
        Bvh::new(t)
    };
    let ctx: BTreeMap<usize, Bvh> = [
        (sys("bone"), occ(None, &|p| p.sys == sys("bone"))),
        (sys("joint"), occ(None, &|p| p.sys == sys("bone") || p.sys == sys("joint") && !hollow(p))),
        (sys("muscle"), occ(None, &|p| (p.sys == sys("bone") || p.sys == sys("muscle")) && !hollow(p))),
        (sys("organ"), occ(None, &|p| p.sys == sys("organ") && !hollow(p))),
        (sys("brain"), occ(None, &|p| p.sys == sys("brain") && !hollow(p) && !p.name.contains("White matter of tel"))),
        (sys("heart"), occ(None, &|p| p.sys == sys("heart"))),
        (sys("skin"), occ(None, &|p| p.sys == sys("skin"))),
        (sys("fascia"), occ(None, &|p| p.sys == sys("fascia"))),
    ]
    .into();
    // The same around what only she has, which lies among the parts as they are in her
    let round_hers: BTreeMap<usize, Bvh> = her.iter().flat_map(|w| [("bone", "bone"), ("organ", "organ"), ("skin", "skin"), ("fascia", "fascia")].map(|(k, s)| (sys(k), occ(Some(w), &|p| p.sys == sys(s) && !hollow(p))))).collect();
    let rays = if fast { 16 } else { 72 };
    let dirs: Vec<Vec3> = (0..rays).map(|i| hemi(i, rays)).collect();
    let boxes: Vec<Bvh> = parts.par_iter().map(|p| Bvh::new(p.lod[1].chunks(3).map(|c| [c[0], c[1], c[2]].map(|i| p.pos[i as usize].into())).collect())).collect();
    parts.par_iter_mut().zip(&boxes).filter(|(p, _)| !p.tri.is_empty()).for_each(|(p, own)| {
        let world = if p.sex == woman::HERS { round_hers.get(&p.sys) } else { ctx.get(&p.sys) };
        let (pos, nrm) = (&p.pos, &p.nrm);
        let v: Vec<([f32; 2], f32)> = (0..pos.len())
            .into_par_iter()
            .map(|i| {
                let n = nrm[i];
                let o = Vec3A::from(pos[i] + n * 0.0011);
                let (u, w) = n.any_orthonormal_pair();
                let mut a = [0f32; 2];
                for d in &dirs {
                    let d = Vec3A::from(u * d.x + w * d.y + n * d.z);
                    let f = |h: Option<bvh::Hit>, r: f32| h.map_or(1.0, |h| (h.t / r).powi(2).min(1.0));
                    let s = f(own.nearest(o, d, 0.05), 0.05);
                    a[1] += s;
                    a[0] += if s < 0.02 || !p.flat.is_empty() && p.flat[i] { s } else { world.map_or(s, |b| f(b.nearest(o, d, 0.07), 0.07).min(s)) };
                }
                // Local thickness along the inward normal, for bulging and light transmission
                let q = Vec3A::from(pos[i] - n * 0.0004);
                let th = own.nearest(q, Vec3A::from(-n), 0.08).map_or(0.004, |h| h.t);
                ([a[0] / rays as f32, a[1] / rays as f32], th)
            })
            .collect();
        (p.ao, p.thick) = v.into_iter().unzip();
        let adj = geom::Adj::new(pos.len(), &p.tri);
        for c in 0..2 {
            let mut x: Vec<f32> = p.ao.iter().map(|a| a[c]).collect();
            geom::smooth(&mut x, &adj, 1);
            for (a, x) in p.ao.iter_mut().zip(x) {
                a[c] = x;
            }
        }
        geom::smooth(&mut p.thick, &adj, 4);
        if !p.dense.is_empty() {
            p.thick = p.dense.iter().map(|d| d * 0.05).collect();
        }
        if p.name == "Iris" {
            p.ao.fill([0.9; 2]);
        }
    });
    lap("occlusion");

    // ---- What lies on top of what, and the best angle to see it from ----
    layering(&mut parts, &ctx[&sys("bone")], round_hers.get(&sys("bone")), her.as_ref());
    lap("layering");
    // Stable numbers: the left and the midline first, then the mirror images, which the app makes itself
    let mut next = parts.len() as i32 - 1;
    let mirror: Vec<i32> = parts.iter().map(|p| if p.mirrored { next += 1; next } else { -1 }).collect();
    let near = near::list(&parts, &mirror, her.as_ref());
    lap("what is near");

    flow::solve(&mut parts, None);
    if let Some(w) = &her {
        flow::solve(&mut parts, Some(w));
    }
    lap("flow graph");
    for p in &mut parts {
        if let Some((pos, nrm)) = p.home.take() {
            (p.pos, p.nrm) = (pos, nrm);
        }
    }

    write(out, &parts, &mirror, &rg, her.as_ref());
    std::fs::write(format!("{out}/near.json"), near.to_string()).unwrap();
    lap("packed");
}

pub fn read_f32(p: &str) -> Vec<f32> {
    std::fs::read(p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
}
pub fn read_u32(p: &str) -> Vec<u32> {
    std::fs::read(p).unwrap().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

fn swap_side(n: &str) -> String {
    if let Some(b) = n.strip_suffix(".l") { format!("{b}.r") } else if let Some(b) = n.strip_suffix(".r") { format!("{b}.l") } else { n.into() }
}

/// BodyParts3D kidneys (CC BY 4.0) replace the non-commercial ones, fitted to the renal bed.
fn add_kidneys(parts: &mut Vec<Part>, dir: &str) {
    for (file, side, c, h) in [("kidney_l.obj", "l", Vec3::new(0.062, 1.129, -0.043), 0.112), ("kidney_r.obj", "r", Vec3::new(-0.060, 1.112, -0.040), 0.108)] {
        let Ok(s) = std::fs::read_to_string(format!("{dir}/{file}")) else {
            println!("missing {file}");
            continue;
        };
        let mut p = Part { name: "Kidney".into(), side: side.into(), path: vec!["Urinary system".into(), "Visceral systems".into()], sys: sys("organ"), mat: mat::ORGAN, ..Default::default() };
        for l in s.lines() {
            let mut w = l.split_whitespace();
            match w.next() {
                Some("v") => {
                    let v: Vec<f32> = w.map(|x| x.parse().unwrap()).collect();
                    p.pos.push(Vec3::new(v[0], v[2], -v[1]));
                }
                Some("f") => {
                    let f: Vec<u32> = w.map(|x| x.split('/').next().unwrap().parse::<u32>().unwrap() - 1).collect();
                    for k in 1..f.len() - 1 {
                        p.tri.push([f[0], f[k], f[k + 1]]);
                    }
                }
                _ => {}
            }
        }
        let (lo, hi) = p.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        let k = h / (hi.y - lo.y);
        let m = (lo + hi) * 0.5;
        let flip = if (m.x > 0.0) != (c.x > 0.0) { -1.0 } else { 1.0 };
        for v in &mut p.pos {
            *v = (*v - m) * k * Vec3::new(flip, 1.0, 1.0) + c;
        }
        p.mask = vec![0.0; p.pos.len()];
        parts.push(p);
    }
}

/// Splits every edge that a smooth surface through its ends would stand off by more than 0.05 mm, with the new corner
/// on that surface. The shading stays as it is.
fn round(p: &mut Part) {
    for _ in 0..2 {
        finer(p, &|p, i, j| {
            let (way, m, n) = (p.pos[j] - p.pos[i], p.nrm[i], p.nrm[j]);
            // Along the shaft of a bone faces are long, and what lies on it must not lose touch
            let off = ((n * way.dot(n) - m * way.dot(m)) / 8.0).clamp_length_max(0.0004);
            // Around a sharp edge there is no such surface
            (off.length() > 0.00005 && m.dot(n) > 0.6).then(|| (p.pos[i] + p.pos[j]) * 0.5 + off)
        });
    }
}

/// A surface that muscles attach to: its faces, and which way each looks
struct Ground {
    bvh: Bvh,
    out: Vec<Vec3>,
}

impl Ground {
    /// `x`: -1 for the mirror image
    fn new(p: &Part, x: f32) -> Ground {
        let tri: Vec<[Vec3; 3]> = p.tri.iter().map(|t| t.map(|i| p.pos[i as usize] * Vec3::new(x, 1.0, 1.0))).collect();
        Ground { out: tri.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).normalize_or_zero() * x).collect(), bvh: Bvh::new(tri.iter().map(|t| t.map(|v| v.into())).collect()) }
    }
}

/// Turns the area where a muscle attaches so that it looks away from the bone, lays it back onto a bone that was
/// rounded, and lifts it just enough that the coarser levels of both do not cut through each other
fn settle(p: &mut Part, g: &Ground, rounded: bool) {
    let (c, n) = geom::components(&geom::Adj::new(p.pos.len(), &p.tri));
    let mut way = vec![0.0; n];
    for t in &p.tri {
        let [a, b, d] = t.map(|i| p.pos[i as usize]);
        if let Some((_, _, k)) = g.bvh.closest(((a + b + d) / 3.0).into(), 0.005) {
            way[c[t[0] as usize] as usize] += (b - a).cross(d - a).dot(g.out[k as usize]);
        }
    }
    p.tri.iter_mut().filter(|t| way[c[t[0] as usize] as usize] < 0.0).for_each(|t| t.swap(1, 2));
    p.nrm = geom::normals(&p.pos, &p.tri);
    if rounded {
        let on = |q: Vec3| g.bvh.closest(q.into(), 0.0015).map(|h| Vec3::from(h.1));
        p.pos.iter_mut().for_each(|q| *q = on(*q).unwrap_or(*q));
        for _ in 0..4 {
            finer(p, &|p, i, j| {
                let mid = (p.pos[i] + p.pos[j]) * 0.5;
                on(mid).filter(|q| q.distance(mid) > 0.00003)
            });
        }
    }
    p.pos.iter_mut().zip(&p.nrm).for_each(|(q, n)| *q += *n * 0.0002);
}

/// Splits every edge for which `at` gives a place for a corner in its middle
fn finer(p: &mut Part, at: &dyn Fn(&Part, usize, usize) -> Option<Vec3>) {
    let mut made: HashMap<[u32; 2], Option<u32>> = HashMap::default();
    let mut on = |a: u32, b: u32, p: &mut Part| {
        *made.entry([a.min(b), a.max(b)]).or_insert_with(|| {
            let (i, j) = (a.min(b) as usize, a.max(b) as usize);
            at(p, i, j).map(|q| {
                p.pos.push(q);
                p.nrm.push((p.nrm[i] + p.nrm[j]).normalize_or(p.nrm[i]));
                p.mask.push((p.mask[i] + p.mask[j]) * 0.5);
                p.pos.len() as u32 - 1
            })
        })
    };
    let mut tri = vec![];
    for t in p.tri.clone() {
        let m = [0, 1, 2].map(|k| on(t[k], t[(k + 1) % 3], p));
        // Turned so that the edges to split come first
        let k = match m.map(|x| x.is_some()) {
            [true, _, false] | [true, true, true] | [false, false, false] => 0,
            [false, true, _] => 1,
            _ => 2,
        };
        let ([a, b, c], [ab, bc, ca]) = ([0, 1, 2].map(|i| t[(i + k) % 3]), [0, 1, 2].map(|i| m[(i + k) % 3]));
        match (ab, bc, ca) {
            (None, ..) => tri.push(t),
            (Some(x), None, _) => tri.extend([[a, x, c], [x, b, c]]),
            (Some(x), Some(y), None) => {
                tri.push([x, b, y]);
                // The shorter way across what is left
                let d = |i: u32, j: u32| p.pos[i as usize].distance_squared(p.pos[j as usize]);
                tri.extend(if d(a, y) < d(x, c) { [[a, x, y], [a, y, c]] } else { [[a, x, c], [x, y, c]] });
            }
            (Some(x), Some(y), Some(z)) => tri.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]),
        }
    }
    p.tri = tri;
}

fn weld(p: &mut Part) {
    let q = |v: Vec3| ((v.x * 2e5).round() as i32, (v.y * 2e5).round() as i32, (v.z * 2e5).round() as i32);
    let mut m: HashMap<(i32, i32, i32), u32> = HashMap::with_capacity_and_hasher(p.pos.len(), Default::default());
    let (mut pos, mut mask, mut cnt) = (vec![], vec![], vec![]);
    let map: Vec<u32> = (0..p.pos.len())
        .map(|i| {
            let id = *m.entry(q(p.pos[i])).or_insert_with(|| {
                pos.push(p.pos[i]);
                mask.push(0f32);
                cnt.push(0f32);
                pos.len() as u32 - 1
            });
            mask[id as usize] += p.mask[i];
            cnt[id as usize] += 1.0;
            id
        })
        .collect();
    let mut seen = HashSet::default();
    p.tri = p
        .tri
        .iter()
        .map(|t| t.map(|i| map[i as usize]))
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        .filter(|t| {
            let mut s = *t;
            s.sort_unstable();
            seen.insert(s)
        })
        .collect();
    p.mask = mask.iter().zip(&cnt).map(|(a, b)| a / b).collect();
    p.pos = pos;
}

/// Hair, nails and the iris carry their colouring in the mask and the texture coordinates.
fn paint(p: &mut Part) {
    if p.mat == mat::SKIN {
        let nail = p.name.starts_with("Nail") as u8 as f32;
        p.uv = vec![Vec2::new(0.0, nail); p.pos.len()];
        p.mask = vec![(p.name.contains("Hairs") || p.name.contains("lashes")) as u8 as f32; p.pos.len()];
    }
    if p.mat == mat::EYE {
        p.mask = vec![1.0; p.pos.len()];
        if p.name == "Iris" {
            // A dark disc closes the pupil. Then: distance from the middle of the pupil, and the curve of the clear cornea in front as its gloss
            let (lo, hi) = p.pos.iter().fold((Vec3::MAX, Vec3::MIN), |a, &q| (a.0.min(q), a.1.max(q)));
            let c = (lo + hi) * 0.5;
            let r = |q: &Vec3| Vec2::new(q.x - c.x, q.y - c.y).length();
            let front = p.pos.iter().filter(|q| r(q) > 0.0012 && r(q) < 0.0022).map(|q| q.z).fold(f32::MIN, f32::max) - 0.0002;
            let base = p.pos.len() as u32;
            p.pos.push(Vec3::new(c.x, c.y, front));
            for k in 0..24 {
                let a = k as f32 / 24.0 * std::f32::consts::TAU;
                p.pos.push(Vec3::new(c.x + 0.0017 * a.cos(), c.y + 0.0017 * a.sin(), front));
                p.tri.push([base, base + 1 + k, base + 1 + (k + 1) % 24]);
            }
            p.nrm.resize(p.pos.len(), Vec3::Z);
            p.mask.resize(p.pos.len(), 0.0);
            for i in 0..p.pos.len() {
                let d = Vec2::new(p.pos[i].x - c.x, p.pos[i].y - c.y);
                let r = d.length();
                p.mask[i] = (r / 0.008).min(0.95);
                p.nrm[i] = Vec3::new(d.x, d.y, (0.0086f32.powi(2) - r * r).max(1e-6).sqrt()).normalize();
            }
        } else if p.name == "Retina" {
            p.mask = vec![0.0; p.pos.len()];
        }
    }
}

/// Regions cut from one continuous surface (the cortex) share normals along their seams.
fn share_normals(parts: &mut [Part], s: usize) {
    let q = |v: Vec3| ((v.x * 5e3).round() as i32, (v.y * 5e3).round() as i32, (v.z * 5e3).round() as i32);
    let mut m: HashMap<(i32, i32, i32), Vec3> = HashMap::default();
    for p in parts.iter().filter(|p| p.sys == s) {
        for i in 0..p.pos.len() {
            *m.entry(q(p.pos[i])).or_default() += p.nrm[i];
            if p.mirrored && p.pos[i].x.abs() < 4e-4 {
                *m.entry(q(p.pos[i])).or_default() += p.nrm[i] * Vec3::new(-1.0, 1.0, 1.0);
            }
        }
    }
    for p in parts.iter_mut().filter(|p| p.sys == s) {
        for i in 0..p.pos.len() {
            let n = m[&q(p.pos[i])];
            if n.length() > 0.2 && n.dot(p.nrm[i]) > 0.0 {
                p.nrm[i] = n.normalize();
            }
        }
    }
}

type Field = (Vec<f32>, Vec<Vec2>, Vec<u32>, Vec<[u32; 3]>, f32, [Vec<usize>; 2]);

fn muscle_field(p: &Part, patches: &[(String, bool, String, Bvh)], rg: &rig::Rig, jb: &[Bvh], ribs: &[Bvh]) -> Field {
    let side = if p.side.is_empty() { "" } else { &p.side };
    let alias = classify::patch_alias(&p.name);
    let mine: Vec<&(String, bool, String, Bvh)> = patches
        .iter()
        .filter(|q| (q.0 == p.name || alias.contains(&q.0.as_str())) && (side.is_empty() || !q.2.ends_with(".l") && !q.2.ends_with(".r") || q.2.ends_with(&format!(".{side}"))))
        .collect();
    let adj = geom::Adj::new(p.pos.len(), &p.tri);
    let (comp, nc) = geom::components(&adj);
    let mut ends = [HashSet::default(), HashSet::default()];
    let joint_of = |b: &str| -> Option<usize> {
        let (n, s) = b.rsplit_once('.').filter(|x| x.1.len() == 1).unwrap_or((b, ""));
        // The little bones under its ball go with the big toe
        let j = if n.starts_with("Sesamoid") { Some(format!("tp1.{s}")) } else { rig::bone_joint(n, s) };
        rg.idx.get(&j.or_else(|| rig::cartilage_rib(n).map(|r| format!("rib{r}.{s}")))?).copied()
    };
    // Which end each patch belongs to: as the source says, unless we know better
    let known = classify::ends(&p.name, side);
    let axial: Vec<usize> = rig::SPINE.iter().copied().chain(["skull", "pelvis"]).map(|n| rg.idx[n]).collect();
    let spine = known.as_ref().is_some_and(|k| k.0[0] == "spine");
    let end = |q: &(String, bool, String, Bvh)| -> Option<usize> {
        let Some((o, e)) = &known else { return Some(!q.1 as usize) };
        let j = joint_of(&q.2)?;
        let n = &rg.joints[j].name;
        if o.contains(n) || spine && axial.contains(&j) { Some(0) } else if e.contains(n) { Some(1) } else { None }
    };
    let mine: Vec<(usize, &(String, bool, String, Bvh))> = mine.into_iter().filter_map(|q| Some((end(q)?, q))).collect();
    for (k, q) in mine.iter().filter(|(k, q)| q.1 != (*k == 0)) {
        println!("{}: the attachment to {} is coloured as the wrong end ({k})", p.name, q.2);
    }
    let mut near: Vec<[f32; 2]> = (0..p.pos.len())
        .map(|i| {
            let mut d = [0.03f32; 2];
            for (k, q) in &mine {
                d[*k] = d[*k].min(q.3.distance(p.pos[i].into(), d[*k]));
            }
            d
        })
        .collect();
    for (k, q) in &mine {
        if let Some(j) = joint_of(&q.2) {
            // Midline bones list both sides; only count patches this muscle actually reaches.
            if p.pos.iter().step_by(3).any(|v| q.3.distance((*v).into(), 0.006) < 0.006) {
                ends[*k].insert(j);
            }
        }
    }
    if let Some((o, e)) = &known {
        for (k, v) in [(0, o), (1, e)] {
            ends[k].extend(v.iter().filter_map(|n| rg.idx.get(n)));
        }
        if spine {
            for (i, q) in p.pos.iter().enumerate().filter(|(_, q)| q.x.abs() < 0.007) {
                let b = axial.iter().map(|&j| (jb[j].distance((*q).into(), 0.02), j)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                if b.0 < 0.018 {
                    near[i][0] = 0.0;
                    ends[0].insert(b.1);
                }
            }
        }
    }
    let nv = p.pos.len();
    let mut t = vec![0f32; nv];
    let mut len = 0f32;
    let mut corner = vec![[Vec2::ZERO; 3]; p.tri.len()];
    for c in 0..nc as u32 {
        let vs: Vec<u32> = (0..nv as u32).filter(|&i| comp[i as usize] == c).collect();
        if vs.len() < 8 {
            continue;
        }
        let pick = |k: usize| -> Vec<u32> {
            for r in [0.0025f32, 0.005, 0.009] {
                let s: Vec<u32> = vs.iter().copied().filter(|&i| near[i as usize][k] < r && near[i as usize][k] <= near[i as usize][1 - k]).collect();
                if s.len() >= 4.max(vs.len() / 400) {
                    return s;
                }
            }
            vec![]
        };
        let left = Vec3::new(if side == "r" { -1.0 } else { 1.0 }, 1.0, 1.0);
        let place = |i: u32| p.pos[i as usize] * left;
        let shown = grain::ends(&p.name, &place, &p.mask, &vs, &pick, ribs, &|q| jb[rg.idx["larynx"]].distance((q * left).into(), 0.01));
        let [mut s0, mut s1] = shown.unwrap_or_else(|| [pick(0), pick(1)]);
        if s0.is_empty() || s1.is_empty() {
            // No patch: use the two geodesic extremes, or the point farthest from the known end.
            let far = |src: &[u32]| {
                let d = geom::dijkstra(&p.pos, &adj, src);
                let m = vs.iter().map(|&i| d[i as usize]).filter(|v| *v < 1e3).fold(0.0, f32::max);
                let v: Vec<u32> = vs.iter().copied().filter(|&i| d[i as usize] < 1e3 && d[i as usize] > m * 0.95).collect();
                v
            };
            match (s0.is_empty(), s1.is_empty()) {
                (false, true) => s1 = far(&s0),
                (true, false) => s0 = far(&s1),
                _ => {
                    let a = far(&vs[..1]);
                    let b = far(&a[..1]);
                    // Unless we know which way it lies, the origin is the end nearer the trunk's core
                    let way = classify::ORIGIN.iter().find(|o| o.0 == p.name).map(|o| Vec3::from(o.1));
                    let core = |s: &[u32]| {
                        let m = s.iter().map(|&i| place(i)).sum::<Vec3>() / s.len() as f32;
                        way.map_or(m.x.abs() + (m.y - 1.1).abs(), |w| -m.dot(w))
                    };
                    let a = far(&b[..1]);
                    if core(&a) <= core(&b) { (s0, s1) = (a, b) } else { (s0, s1) = (b, a) }
                }
            }
        }
        let set: HashSet<u32> = s1.iter().copied().collect();
        s0.retain(|i| !set.contains(i));
        if s0.is_empty() || s1.is_empty() {
            continue;
        }
        let tri: Vec<(usize, [u32; 3])> = p.tri.iter().enumerate().filter(|(_, t)| comp[t[0] as usize] == c).map(|(i, t)| (i, *t)).collect();
        let mut local = HashMap::default();
        for (i, &v) in vs.iter().enumerate() {
            local.insert(v, i as u32);
        }
        let lp: Vec<Vec3> = vs.iter().map(|&i| p.pos[i as usize]).collect();
        let lt: Vec<[u32; 3]> = tri.iter().map(|(_, t)| t.map(|i| local[&i])).collect();
        let la = geom::Adj::new(lp.len(), &lt);
        let m = |s: &[u32]| s.iter().map(|i| local[i]).collect::<Vec<_>>();
        const REPEAT: Vec2 = Vec2::new(0.016, 0.055);
        let mut f = geom::fibre(&lp, &lt, &la, &m(&s0), &m(&s1), REPEAT);
        if grain::slants(&p.name) {
            let u = grain::across(&lp.iter().map(|q| *q * left).collect::<Vec<_>>(), &f.t, f.length);
            f.corner.iter_mut().zip(&lt).for_each(|(c, t)| (0..3).for_each(|k| c[k].x = u[t[k] as usize] / REPEAT.x));
        }
        for (i, &v) in vs.iter().enumerate() {
            t[v as usize] = f.t[i];
        }
        for (k, (i, _)) in tri.iter().enumerate() {
            corner[*i] = f.corner[k];
        }
        len = len.max(f.length);
        // Fill in bones for ends that had no patch
        for (k, s) in [(0, &s0), (1, &s1)] {
            if ends[k].is_empty() || nc > 1 && mine.is_empty() {
                for &i in s.iter().step_by((s.len() / 24).max(1)) {
                    let q: Vec3A = p.pos[i as usize].into();
                    let b = (0..jb.len()).map(|j| (jb[j].distance(q, 0.05), j)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                    if b.0 < 0.02 {
                        ends[k].insert(b.1);
                    }
                }
            }
        }
    }
    // Split vertices only along the cut where the across-fibre coordinate jumps.
    let mut low = vec![f32::MAX; nc.max(1)];
    for (t, c) in p.tri.iter().zip(&corner) {
        let k = comp[t[0] as usize] as usize;
        low[k] = c.iter().map(|q| q.x).fold(low[k], f32::min);
    }
    let mut ids: Vec<Vec<u32>> = vec![vec![]; nv];
    let (mut uv, mut src): (Vec<Vec2>, Vec<u32>) = (vec![], vec![]);
    let tri = p
        .tri
        .iter()
        .zip(&corner)
        .map(|(t, c)| {
            let base = low[comp[t[0] as usize] as usize].floor();
            std::array::from_fn(|k| {
                let u = Vec2::new(c[k].x - base, c[k].y);
                let here = &mut ids[t[k] as usize];
                here.iter().copied().find(|&i| (uv[i as usize].x - u.x).abs() < 0.11).unwrap_or_else(|| {
                    uv.push(u);
                    src.push(t[k]);
                    here.push(uv.len() as u32 - 1);
                    uv.len() as u32 - 1
                })
            })
        })
        .collect();
    let t = src.iter().map(|&s| t[s as usize]).collect();
    let e = ends.map(|s| {
        let mut v: Vec<usize> = s.into_iter().collect();
        v.sort_unstable();
        v
    });
    (t, uv, src, tri, len, e)
}

fn idw(ds: &[(usize, f32)], p: f32) -> Vec<(usize, f32)> {
    let mut v: Vec<(usize, f32)> = ds.iter().map(|&(j, d)| (j, 1.0 / (d * d + 2.0e-6).powf(p * 0.5))).collect();
    let s: f32 = v.iter().map(|x| x.1).sum();
    v.iter_mut().for_each(|x| x.1 /= s);
    v
}

pub fn top4(mut v: Vec<(usize, f32)>) -> Skin {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(4);
    let s: f32 = v.iter().map(|x| x.1).sum::<f32>().max(1e-9);
    let mut k = Skin::default();
    for (i, (j, w)) in v.into_iter().enumerate() {
        k.j[i] = j as u8;
        k.w[i] = w / s;
    }
    k
}

/// The four that matter, for a surface that runs from the trunk to a limb: ribs and vertebrae stand in for
/// each other, but none of the limb's share may be lost, or the surface would step.
pub fn few(mut v: Vec<(usize, f32)>, rg: &rig::Rig) -> Skin {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (mut limb, mut trunk): (Vec<_>, Vec<_>) = v.into_iter().partition(|x| !matches!(classify::zone(&rg.joints[x.0].name).1, 0 | 10));
    limb.truncate(if trunk.is_empty() { 4 } else { 3 });
    let all: f32 = trunk.iter().map(|x| x.1).sum();
    trunk.truncate(4 - limb.len());
    let kept: f32 = trunk.iter().map(|x| x.1).sum::<f32>().max(1e-9);
    trunk.iter_mut().for_each(|x| x.1 *= all / kept);
    limb.extend(trunk);
    top4(limb)
}

/// Joints able to move a point, judged by distance and anatomical neighbourhood, out of those in `zones`.
fn auto(q: Vec3, zones: &[std::ops::RangeInclusive<i32>], rg: &rig::Rig, jb: &[Bvh]) -> Vec<(usize, f32)> {
    let mut ds: Vec<(usize, f32)> = (0..jb.len())
        .filter(|&j| {
            let n = &rg.joints[j].name;
            // A point well to one side is never carried by the opposite limb.
            n != "diaphragm" && zones.iter().any(|z| z.contains(&classify::zone(n).1)) && !(q.x > 0.012 && n.ends_with(".r") && classify::zone(n).1 > 0) && !(q.x < -0.012 && n.ends_with(".l") && classify::zone(n).1 > 0)
        })
        .map(|j| (j, jb[j].bound(q.into())))
        .filter(|x| x.1 < 0.30)
        .collect();
    // Exact distances only for joints whose bounding box is close enough to matter
    ds.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut lim = 0.30f32;
    for x in &mut ds {
        if x.1 > lim {
            x.1 = f32::MAX;
            continue;
        }
        x.1 = jb[x.0].distance(q.into(), lim);
        lim = lim.min(x.1 * 4.0 + 0.031);
    }
    ds.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (j0, d0) = ds[0];
    let n0 = &rg.joints[j0].name;
    ds.retain(|&(j, d)| d < d0 * 4.0 + 0.03 && classify::compatible(n0, &rg.joints[j].name));
    ds
}

/// All zones of `classify::zone`
const EVERY: [std::ops::RangeInclusive<i32>; 1] = [0..=15];

pub fn weights(p: &mut Part, t: &[f32], rg: &rig::Rig, jb: &[Bvh]) {
    if !p.skin.is_empty() {
        return;
    }
    let k = SYS[p.sys];
    if k == "patch" {
        let (n, s) = p.bone.rsplit_once('.').filter(|x| x.1.len() == 1).unwrap_or((&p.bone, ""));
        let j = rig::bone_joint(n, s).or_else(|| rig::cartilage_rib(n).map(|r| format!("rib{r}.{s}"))).unwrap();
        p.skin = vec![top4(vec![(rg.idx[&j], 1.0)]); p.pos.len()];
        return;
    }
    if !p.lines.is_empty() {
        let head = matches!(k, "nerve" | "artery" | "vein") && p.lines.iter().flatten().all(|q| q.p.y > 1.62);
        for l in &mut p.lines {
            // Lymph vessels under the skin come with the movement of the fascia they lie on
            let given = |k: &Skin| k.j.iter().zip(k.w).filter(|x| x.1 > 0.0).map(|(&j, w)| (j as usize, w)).collect::<Vec<_>>();
            let mut w: Vec<Vec<(usize, f32)>> = l.iter().map(|q| if head { vec![(rg.idx["skull"], 1.0)] } else if q.skin.w[0] > 0.0 { given(&q.skin) } else { idw(&auto(q.p, &EVERY, rg, jb), 3.0) }).collect();
            for _ in 0..3 {
                let old = w.clone();
                for i in 0..w.len() {
                    let mut m: BTreeMap<usize, f32> = BTreeMap::new();
                    for (o, f) in [(i.saturating_sub(1), 0.25), (i, 0.5), ((i + 1).min(old.len() - 1), 0.25)] {
                        for &(j, x) in &old[o] {
                            *m.entry(j).or_default() += x * f;
                        }
                    }
                    w[i] = m.into_iter().collect();
                }
            }
            for (q, w) in l.iter_mut().zip(w) {
                q.skin = top4(w);
            }
        }
        return;
    }
    let b = classify::bind(k, &p.name, &p.side, &p.path, rg);
    let dist = |q: Vec3, js: &[usize]| js.iter().map(|&j| (j, jb[j].distance(q.into(), 0.4))).collect::<Vec<_>>();
    let mut iters = 4;
    let w: Vec<Vec<(usize, f32)>> = match b {
        Bind::Rigid(j) => {
            p.skin = vec![top4(vec![(j, 1.0)]); p.pos.len()];
            return;
        }
        Bind::Near(js) => {
            let mut js: Vec<usize> = if js.is_empty() {
                let mut s: HashSet<usize> = p.ends.iter().flatten().copied().collect();
                // Bones bridged between origin and insertion, e.g. the femur under the hamstrings
                for &a in &p.ends[0] {
                    for &b in &p.ends[1] {
                        s.extend(chain(rg, a, b).into_iter().filter(|&j| classify::zone(&rg.joints[j].name).1 >= 2));
                    }
                }
                s.into_iter().collect()
            } else {
                js
            };
            js.sort_unstable();
            if js.is_empty() {
                p.pos.iter().map(|q| idw(&auto(*q, &EVERY, rg, jb), 3.0)).collect()
            } else {
                p.pos.iter().map(|q| idw(&dist(*q, &js), 3.0)).collect()
            }
        }
        Bind::Track(tr) => {
            track(p, t, &tr, rg, jb);
            return;
        }
        Bind::Strap(tr, a, b) => {
            // How far along each point is, from its distance to either bone
            let far = |j: usize, q: Vec3| jb[j].distance(q.into(), 0.4);
            let f: Vec<f32> = p.pos.iter().map(|q| far(a, *q) / (far(a, *q) + far(b, *q)).max(1e-6)).collect();
            let (lo, hi) = f.iter().fold((f32::MAX, f32::MIN), |m, x| (m.0.min(*x), m.1.max(*x)));
            let f: Vec<f32> = f.iter().map(|x| (x - lo) / (hi - lo).max(1e-6)).collect();
            p.ends = [vec![a], vec![b]];
            track(p, &f, &tr, rg, jb);
            return;
        }
        Bind::Hug(by) => p
            .pos
            .iter()
            .zip(t)
            .map(|(q, &t)| {
                let f = smooth(0.0, by, t);
                let mut m: BTreeMap<usize, f32> = BTreeMap::new();
                for (js, f) in [(&p.ends[0], 1.0 - f), (&p.ends[1], f)] {
                    let mut d = dist(*q, js);
                    d.sort_by(|a, b| a.1.total_cmp(&b.1));
                    d.truncate(2);
                    for (j, x) in idw(&d, 3.0) {
                        *m.entry(j).or_default() += x * f;
                    }
                }
                m.into_iter().collect()
            })
            .collect(),
        Bind::Diaphragm => {
            let dj = rg.idx["diaphragm"];
            let mut js: Vec<usize> = (7..=12).flat_map(|i| [rg.idx[&format!("rib{i}.l")], rg.idx[&format!("rib{i}.r")]]).collect();
            js.extend(["sternum", "L1", "L2", "L3", "T12"].map(|n| rg.idx[n]));
            iters = 12;
            p.pos
                .iter()
                .zip(t)
                .map(|(q, &t)| {
                    let mut w = idw(&dist(*q, &js), 3.0);
                    let near = dist(*q, &js).iter().map(|x| x.1).fold(1.0, f32::min);
                    // Its rim stays with the ribs and the spine, even where it lies well inside them
                    let f = ((near - 0.004) / 0.03).clamp(0.0, 1.0) * smooth(0.0, 0.35, t);
                    w.iter_mut().for_each(|x| x.1 *= 1.0 - f);
                    w.push((dj, f));
                    w
                })
                .collect()
        }
        Bind::Auto => {
            // The hand hangs beside the hip, closer to its skin than the bones below
            let group = |w: &str| k == "skin" && p.path.iter().any(|x| x == w);
            let z: &[_] = if group("Regions of upper limb") { &[0..=8] } else if group("Regions of lower limb") { &[10..=15] } else if k == "skin" { &[0..=2, 10..=11] } else { &EVERY };
            p.pos.iter().map(|q| idw(&auto(*q, z, rg, jb), 3.0)).collect()
        }
    };
    p.skin = even(&p.pos, &p.tri, &w, iters).into_iter().map(top4).collect();
}

/// Smooth weights over the surface so neighbouring vertices never tear apart
pub fn even(pos: &[Vec3], tri: &[[u32; 3]], w: &[Vec<(usize, f32)>], iters: usize) -> Vec<Vec<(usize, f32)>> {
    let mut js: Vec<usize> = w.iter().flatten().map(|x| x.0).collect();
    js.sort_unstable();
    js.dedup();
    let n = js.len();
    let mut m = vec![0f32; pos.len() * n];
    for (i, w) in w.iter().enumerate() {
        for &(j, x) in w {
            m[i * n + js.binary_search(&j).unwrap()] += x;
        }
    }
    let q = |v: Vec3| ((v.x * 1e5).round() as i32, (v.y * 1e5).round() as i32, (v.z * 1e5).round() as i32);
    let mut rep: HashMap<(i32, i32, i32), u32> = HashMap::default();
    let id: Vec<u32> = (0..pos.len()).map(|i| *rep.entry(q(pos[i])).or_insert(i as u32)).collect();
    let tri: Vec<[u32; 3]> = tri.iter().map(|t| t.map(|i| id[i as usize])).collect();
    let adj = geom::Adj::new(pos.len(), &tri);
    for _ in 0..iters {
        let old = m.clone();
        for i in 0..pos.len() {
            let nb = adj.of(i);
            if nb.is_empty() {
                continue;
            }
            for c in 0..n {
                let a = nb.iter().map(|&j| old[j as usize * n + c]).sum::<f32>() / nb.len() as f32;
                m[i * n + c] = 0.5 * old[i * n + c] + 0.5 * a;
            }
        }
    }
    (0..pos.len()).map(|i| js.iter().enumerate().map(|(c, &j)| (j, m[id[i] as usize * n + c])).collect()).collect()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Lay a muscle on its track: stations evenly spaced from origin to insertion carry the belly, and the
/// bones themselves carry the fibres that grow from them.
fn track(p: &mut Part, t: &[f32], tr: &classify::Track, rg: &rig::Rig, jb: &[Bvh]) {
    const B: usize = 40;
    let own = |n: &str| rg.idx[&if p.side == "r" { n.replace(".l", ".r") } else { n.to_string() }];
    // Middle of the muscle at every step from origin to insertion
    let mut acc = vec![(Vec3::ZERO, 0f32, 0f32); B + 1];
    for i in 0..p.pos.len() {
        let x = t[i] * B as f32;
        let a = (x.floor() as usize).min(B - 1);
        for (k, f) in [(a, 1.0 - (x - a as f32)), (a + 1, x - a as f32)] {
            acc[k].0 += p.pos[i] * f;
            acc[k].1 += p.mask[i] * f;
            acc[k].2 += f;
        }
    }
    let known: Vec<usize> = (0..=B).filter(|&k| acc[k].2 > 1e-3).collect();
    let mut mid: Vec<(Vec3, f32)> = (0..=B)
        .map(|k| {
            let at = |i: usize| (acc[i].0 / acc[i].2, acc[i].1 / acc[i].2);
            let hi = known.iter().copied().find(|&i| i >= k).unwrap_or(*known.last().unwrap());
            let lo = known.iter().copied().rev().find(|&i| i <= k).unwrap_or(known[0]);
            let f = if hi > lo { (k - lo) as f32 / (hi - lo) as f32 } else { 0.0 };
            (at(lo).0.lerp(at(hi).0, f), at(lo).1 + (at(hi).1 - at(lo).1) * f)
        })
        .collect();
    for _ in 0..6 {
        let old = mid.clone();
        for k in 1..B {
            mid[k] = ((old[k - 1].0 + old[k + 1].0) * 0.25 + old[k].0 * 0.5, (old[k - 1].1 + old[k + 1].1) * 0.25 + old[k].1 * 0.5);
        }
    }
    let mut dist = vec![0f32; B + 1];
    for k in 1..=B {
        dist[k] = dist[k - 1] + mid[k].0.distance(mid[k - 1].0);
    }
    let len = dist[B];
    // Share of the way, from the fibre field, and the middle at a share of the way
    let way = |t: f32| {
        let x = t.clamp(0.0, 1.0) * B as f32;
        let a = (x.floor() as usize).min(B - 1);
        (dist[a] + (dist[a + 1] - dist[a]) * (x - a as f32)) / len
    };
    let at = |f: f32| {
        let d = f.clamp(0.0, 1.0) * len;
        let a = dist.iter().rposition(|x| *x <= d).unwrap().min(B - 1);
        let u = (d - dist[a]) / (dist[a + 1] - dist[a]).max(1e-9);
        (mid[a].0.lerp(mid[a + 1].0, u), mid[a].1 + (mid[a + 1].1 - mid[a].1) * u)
    };
    let grip = |js: &[usize], q: Vec3| {
        let mut d: Vec<(usize, f32)> = js.iter().map(|&j| (j, jb[j].distance(q.into(), 0.4))).collect();
        d.sort_by(|a, b| a.1.total_cmp(&b.1));
        d.truncate(2);
        idw(&d, 3.0)
    };
    let end = |k: usize| {
        let js = &p.ends[k];
        assert!(!js.is_empty(), "{}: nothing at end {k}", p.name);
        let mut m: BTreeMap<usize, f32> = BTreeMap::new();
        for i in (0..p.pos.len()).filter(|&i| (t[i] - k as f32).abs() < 0.03) {
            for (j, x) in grip(js, p.pos[i]) {
                *m.entry(j).or_default() += x;
            }
        }
        top4(m.into_iter().collect())
    };
    let one = |j: usize| top4(vec![(j, 1.0)]);
    // Pins with their share of the way
    let mut pins: Vec<(f32, Vec3, Skin)> = vec![match tr.above {
        Some((b, h)) => (-h / len, at(0.0).0 + (at(0.0).0 - at(1.0).0).normalize() * h, one(own(b))),
        None => (0.0, at(0.0).0, end(0)),
    }];
    pins.extend(tr.via.iter().map(|(b, f)| (*f, at(*f).0, one(own(b)))));
    pins.push((1.0, at(1.0).0, if tr.onto.is_empty() { end(1) } else { Skin::default() }));
    let f: Vec<f32> = t.iter().map(|t| way(*t)).collect();
    // Shape of the muscle at a share of the way: its broadest direction, its size there and across it
    let shape = |f0: f32| {
        let dir = (at(f0 + 0.05).0 - at(f0 - 0.05).0).normalize_or(Vec3::Y);
        let mut m = [[0f32; 3]; 3];
        let mut n = 0f32;
        for i in (0..f.len()).filter(|&i| (f[i] - f0).abs() < 0.045) {
            let d = (p.pos[i] - at(f[i]).0).reject_from(dir).to_array();
            for (a, r) in m.iter_mut().enumerate() {
                for (b, x) in r.iter_mut().enumerate() {
                    *x += d[a] * d[b];
                }
            }
            n += 1.0;
        }
        let by = |v: Vec3| Vec3::from_array(std::array::from_fn(|a| Vec3::from(m[a]).dot(v))) / n.max(1.0);
        let x = dir.any_orthonormal_vector();
        let mut v = (0..12).map(|k| (k as f32 * std::f32::consts::PI / 12.0).sin_cos()).map(|(s, c)| x * c + dir.cross(x) * s).max_by(|a, b| a.dot(by(*a)).total_cmp(&b.dot(by(*b)))).unwrap();
        for _ in 0..12 {
            v = by(v).normalize_or(v);
        }
        (v, v.dot(by(v)).max(0.0).sqrt(), dir.cross(v).dot(by(dir.cross(v))).max(0.0).sqrt())
    };
    let mut wide: Vec<Vec3> = vec![];
    for k in 0..STOPS {
        let (v, a, b) = shape(k as f32 / (STOPS - 1) as f32);
        let v = v * smooth(0.35, 0.8, 1.0 - b / a.max(1e-6));
        wide.push(if wide.last().is_some_and(|l: &Vec3| l.dot(v) < 0.0) { -v } else { v });
    }
    for _ in 0..3 {
        let old = wide.clone();
        for k in 0..STOPS {
            wide[k] = old[k] * 0.5 + (old[k.saturating_sub(1)] + old[(k + 1).min(STOPS - 1)]) * 0.25;
        }
    }
    let stops: Vec<(Vec3, f32, Vec3)> = (0..STOPS)
        .map(|k| {
            let (c, m) = at(k as f32 / (STOPS - 1) as f32);
            (c, (1.0 - m).clamp(0.04, 1.0), wide[k])
        })
        .collect();
    let broad: Vec<f32> = pins.iter().map(|q| shape(q.0.clamp(0.03, 0.97)).1.max(0.002)).collect();
    let leg = |f: f32| pins[1..].iter().position(|q| f <= q.0 + 1e-6).unwrap();
    let round = match tr.round {
        classify::Round::Nothing => None,
        classify::Round::Joint(_) | classify::Round::Shoulder | classify::Round::Hip | classify::Round::Knuckle => {
            let (b, on, shut) = match tr.round {
                classify::Round::Joint(b) => (b, b, Vec3::ZERO),
                classify::Round::Hip => ("femur.l", "pelvis", Vec3::new(0.0, 0.7, 0.7)),
                classify::Round::Knuckle => ("pp3.l", "mc3.l", Vec3::new(0.2, 0.76, 0.62)),
                _ => ("humerus.l", "scapula.l", Vec3::new(-0.82, 0.0, -0.57)),
            };
            let o = Vec3::from(rg.joints[own(b)].pivot);
            let (f, r) = (0..=60).map(|k| k as f32 / 60.0).map(|f| (f, at(f).0.distance(o))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let shoulder = matches!(tr.round, classify::Round::Shoulder);
            Some(Over { pin: if shoulder { pins.len() - 2 } else { leg(f) }, on: own(on), o, axes: Vec3::ONE, r, shut, clear: if shoulder { 0.043 } else { r * 1.1 } })
        }
        classify::Round::Chest => {
            let (axes, o) = CHEST;
            let r = (0..=60).map(|k| ((at(k as f32 / 60.0).0 - o) / axes).length()).fold(f32::MAX, f32::min);
            Some(Over { pin: 0, on: own("T6"), o, axes, r, shut: Vec3::ZERO, clear: 0.0 })
        }
    };

    let zone = (0.03 / len).clamp(0.06, 0.25);
    let bones: Vec<Vec<(usize, f32)>> = p
        .pos
        .iter()
        .zip(&f)
        .map(|(q, &f)| {
            let k = if tr.above.is_some() { 1 } else if !tr.onto.is_empty() { 0 } else { (f > 0.5) as usize };
            grip(&p.ends[k], *q)
        })
        .collect();
    let bones = even(&p.pos, &p.tri, &bones, 4);
    let blade = p.name.contains("trapezius").then(|| p.ends[1].iter().copied().find(|&j| rg.joints[j].name.starts_with("scapula")).unwrap());
    p.skin = bones
        .into_iter()
        .zip(&f)
        .zip(&p.pos)
        .map(|((mut b, &f), q)| {
            let free = (if tr.above.is_some() { 1.0 } else { smooth(0.0, zone, f) }) * if tr.onto.is_empty() { smooth(0.0, zone, 1.0 - f) } else { 1.0 };
            b.sort_by(|a, b| b.1.total_cmp(&a.1));
            b.truncate(2);
            let s = b.iter().map(|x| x.1).sum::<f32>().max(1e-9);
            let x = f * (STOPS - 1) as f32;
            let k = (x.floor() as usize).min(STOPS - 2);
            let mut w: Vec<(usize, f32)> = b.iter().map(|&(j, x)| (j, x / s * (1.0 - free))).collect();
            w.extend([(STOP + k, free * (1.0 - (x - k as f32))), (STOP + k + 1, free * (x - k as f32))]);
            if let Some(b) = blade {
                // Where it nears its hold on the shoulder blade it lies on it and rides along; the rest
                // slides over it
                let on = smooth(0.030, 0.006, jb[b].distance((*q).into(), 0.04)) * smooth(0.45, 0.85, f);
                w.iter_mut().for_each(|x| x.1 *= 1.0 - on);
                match w.iter_mut().find(|x| x.0 == b) {
                    Some(x) => x.1 += on,
                    None => w.push((b, on)),
                }
            }
            top4(w)
        })
        .collect();
    p.run = Some(Run { broad, on: pins.iter().map(|q| q.0).collect(), pins: pins.into_iter().map(|q| (q.1, q.2)).collect(), stops, round, onto: None, way: f, sheet: None });
}

/// Give the strips of a sheet one grid of frames between them, five rows down each of three strips, so
/// that every point follows the strips on either side of it and the sheet stays whole
fn sheets(parts: &mut [Part]) {
    for i in 0..parts.len() {
        let Some((col, names)) = classify::sheet(&parts[i].name).filter(|_| parts[i].run.is_some()) else { continue };
        let all = names.map(|n| parts.iter().position(|q| q.name == n && q.side == parts[i].side && q.run.is_some()).unwrap_or_else(|| panic!("{}: no {n}", parts[i].name)));
        let line: [Vec<Vec3>; 3] = all.map(|k| parts[k].run.as_ref().unwrap().stops.iter().map(|s| s.0).collect());
        let row = |f: f32| {
            let x = f.clamp(0.0, 1.0) * (STOPS - 1) as f32;
            let r = ROWS[1..].iter().position(|&k| x <= k as f32).unwrap_or(3);
            (r, ((x - ROWS[r] as f32) / (ROWS[r + 1] - ROWS[r]) as f32).clamp(0.0, 1.0))
        };
        let p = &mut parts[i];
        let run = p.run.as_mut().unwrap();
        run.sheet = Some((col, all));
        p.skin = p
            .pos
            .iter()
            .zip(&run.way)
            .map(|(q, &f)| {
                let x = f * (STOPS - 1) as f32;
                let k = (x.floor() as usize).min(STOPS - 2);
                let c: [Vec3; 3] = std::array::from_fn(|s| line[s][k].lerp(line[s][k + 1], x - k as f32));
                // Where the point lies across the strips, from the middle of the first to that of the last
                let (_, across) = (0..2)
                    .map(|s| {
                        let d = c[s + 1] - c[s];
                        let u = ((*q - c[s]).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                        (q.distance(c[s] + d * u), s as f32 + u)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap();
                let s = (across.floor() as usize).min(1);
                let ((r, v), u) = (row(f), across - s as f32);
                let at = |s: usize, r: usize| STOP + s * ROWS.len() + r;
                top4(vec![(at(s, r), (1.0 - u) * (1.0 - v)), (at(s, r + 1), (1.0 - u) * v), (at(s + 1, r), u * (1.0 - v)), (at(s + 1, r + 1), u * v)])
            })
            .collect();
        p.centre = (0..STOPS)
            .map(|k| {
                let (r, v) = row(k as f32 / (STOPS - 1) as f32);
                (line[col][k], top4(vec![(STOP + col * ROWS.len() + r, 1.0 - v), (STOP + col * ROWS.len() + r + 1, v)]))
            })
            .collect();
    }
}

fn chain(rg: &rig::Rig, a: usize, b: usize) -> Vec<usize> {
    let up = |mut j: usize| {
        let mut v = vec![j];
        while rg.joints[j].parent >= 0 {
            j = rg.joints[j].parent as usize;
            v.push(j);
        }
        v
    };
    let (x, y) = (up(a), up(b));
    let common = x.iter().find(|j| y.contains(j)).copied().unwrap();
    x.iter().take_while(|&&j| j != common).chain(y.iter().take_while(|&&j| j != common)).chain([&common]).copied().collect()
}

/// Give a muscle whose surface follows the bones a track to read its length along
fn ruler(p: &mut Part, t: &[f32], rg: &rig::Rig, jb: &[Bvh]) {
    let Some((tr, fibres)) = classify::ruler(&p.name).filter(|_| p.run.is_none() && !t.is_empty()) else { return };
    let mut ends = p.ends.clone();
    let keep: Vec<usize> = match fibres {
        classify::Fibres::All => (0..p.pos.len()).collect(),
        classify::Fibres::Front => {
            const B: usize = 12;
            let bin = |t: f32| ((t * B as f32) as usize).min(B - 1);
            let mut mid = [(0f32, 0f32); B];
            for (q, &t) in p.pos.iter().zip(t) {
                mid[bin(t)].0 += q.z;
                mid[bin(t)].1 += 1.0;
            }
            (0..p.pos.len()).filter(|&i| p.pos[i].z * mid[bin(t[i])].1 >= mid[bin(t[i])].0).collect()
        }
        classify::Fibres::To(b) => {
            // Every vertex goes with the end it can reach along the surface, or, where the tendons of
            // several fingers share one belly, with the nearest of them
            let to = rg.idx[b];
            ends[1] = vec![to];
            let far = |i: usize, j: usize| jb[j].distance(p.pos[i].into(), 0.1);
            let own = |i: usize| p.ends[1].iter().all(|&j| far(i, to) <= far(i, j) + 1e-5);
            let piece = pieces(p);
            let mut many: BTreeMap<u32, [usize; 2]> = BTreeMap::new();
            for i in (0..p.pos.len()).filter(|&i| t[i] > 0.9) {
                many.entry(piece[i]).or_default()[own(i) as usize] += 1;
            }
            let best = *many.iter().max_by(|a, b| (a.1[1] as f32 / (a.1[0] + a.1[1]) as f32).total_cmp(&(b.1[1] as f32 / (b.1[0] + b.1[1]) as f32))).unwrap().0;
            let whole = many.len() == 1;
            (0..p.pos.len()).filter(|&i| piece[i] == best && (!whole || t[i] < 0.7 || own(i))).collect()
        }
    };
    let mut q = Part { name: p.name.clone(), side: p.side.clone(), ends, pos: keep.iter().map(|&i| p.pos[i]).collect(), mask: keep.iter().map(|&i| p.mask[i]).collect(), ..Default::default() };
    track(&mut q, &keep.iter().map(|&i| t[i]).collect::<Vec<_>>(), &tr, rg, jb);
    p.run = q.run;
}

/// Which connected piece of the surface each vertex belongs to
fn pieces(p: &Part) -> Vec<u32> {
    let q = |v: Vec3| (v * 1e5).round().as_ivec3();
    let mut rep = HashMap::default();
    let mut up: Vec<u32> = (0..p.pos.len()).map(|i| *rep.entry(q(p.pos[i])).or_insert(i as u32)).collect();
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    for t in &p.tri {
        let a = root(&mut up, t[0]);
        for &v in &t[1..] {
            let b = root(&mut up, v);
            up[b as usize] = a;
        }
    }
    (0..p.pos.len() as u32).map(|i| root(&mut up, i)).collect()
}

/// Belly centreline as 13 stations from origin to insertion, each carrying skin weights,
/// so the runtime can measure the muscle's real length in any pose.
fn centreline(p: &mut Part, t: &[f32]) {
    if t.is_empty() || p.mat != mat::MUSCLE {
        return;
    }
    if p.name.contains("abdominal oblique") {
        // The fibres that turn the trunk slant from the side to the midline: down from the ribs in the
        // outer sheet, up from the hip bone in the inner one. The wall itself carries the line.
        let own: Vec<Vec3> = p.pos.iter().zip(t).filter(|x| *x.1 < 0.08).map(|x| *x.0).collect();
        let a = own.iter().sum::<Vec3>() / own.len() as f32;
        let b = Vec3::new(0.0, a.y + a.x.abs() * if p.name.contains("Internal") { 1.5 } else { -1.7 }, 0.0);
        p.centre = (0..4)
            .map(|k| {
                let q = a.lerp(b, k as f32 / 3.0);
                let off = |i: usize| (p.pos[i] - q).truncate().length() - p.pos[i].z * 0.1;
                let i = (0..p.pos.len()).min_by(|&i, &j| off(i).total_cmp(&off(j))).unwrap();
                (p.pos[i], p.skin[i])
            })
            .collect();
        p.flesh = [0.0, 3.0];
        return;
    }
    if let Some(r) = &p.run {
        p.flesh = fleshy(&r.stops.iter().map(|s| s.1).collect::<Vec<_>>());
        p.centre = r.stops.iter().enumerate().map(|(k, s)| (s.0, top4(vec![(STOP + k, 1.0)]))).collect();
        return;
    }
    const N: usize = 13;
    let mut acc = vec![(Vec3::ZERO, 0f32, BTreeMap::<usize, f32>::new()); N];
    let mut red = vec![0f32; N];
    let left = Vec3::new(if p.side == "r" { -1.0 } else { 1.0 }, 1.0, 1.0);
    let mut line: Vec<usize> = (0..p.pos.len()).filter(|&i| grain::line(&p.name, p.pos[i] * left, t[i])).collect();
    if grain::slips(&p.name) {
        // One slip stands for all: the one in the middle
        let piece = pieces(p);
        let mut high: BTreeMap<u32, (f32, f32)> = BTreeMap::new();
        for &i in &line {
            let h = high.entry(piece[i]).or_default();
            *h = (h.0 + p.pos[i].y, h.1 + 1.0);
        }
        let mut high: Vec<(f32, u32)> = high.into_iter().map(|(k, h)| (h.0 / h.1, k)).collect();
        high.sort_by(|a, b| a.0.total_cmp(&b.0));
        let one = high[high.len() / 2].1;
        line.retain(|&i| piece[i] == one);
    }
    for i in line {
        let x = t[i] * (N - 1) as f32;
        let a = (x.floor() as usize).min(N - 2);
        for (k, f) in [(a, 1.0 - (x - a as f32)), (a + 1, x - a as f32)] {
            let f = f.max(0.0).powi(2);
            acc[k].0 += p.pos[i] * f;
            acc[k].1 += f;
            red[k] += (1.0 - p.mask[i]) * f;
            for c in 0..4 {
                *acc[k].2.entry(p.skin[i].j[c] as usize).or_default() += p.skin[i].w[c] * f;
            }
        }
    }
    p.flesh = fleshy(&acc.iter().zip(&red).filter(|a| a.0.1 > 1e-4).map(|(a, r)| r / a.1).collect::<Vec<_>>());
    p.centre = acc.into_iter().filter(|a| a.1 > 1e-4).map(|(s, w, m)| (s / w, top4(m.into_iter().collect()))).collect();
    if grain::slips(&p.name) {
        // So short a line of so few points zigzags, and would measure much too long: a plain bow through them
        let n = p.centre.len() as f32 - 1.0;
        let basis = |k: usize| {
            let u = k as f32 / n;
            Vec3::new(1.0, u, u * u)
        };
        let (mut m, mut r) = (glam::Mat3::ZERO, glam::Mat3::ZERO);
        for (k, c) in p.centre.iter().enumerate() {
            let b = basis(k);
            m += glam::Mat3::from_cols(b * b.x, b * b.y, b * b.z);
            r += glam::Mat3::from_cols(b * c.0.x, b * c.0.y, b * c.0.z);
        }
        let bow = m.inverse() * r;
        p.centre.iter_mut().enumerate().for_each(|(k, c)| c.0 = bow.transpose() * basis(k));
    }
}

/// The longest stretch of stations that is more flesh than tendon, or all of them if none is
fn fleshy(g: &[f32]) -> [f32; 2] {
    let n = g.len();
    let mut best = [0.0, n as f32 - 1.0];
    let mut most = 0.0;
    let mut k = 0;
    while k < n {
        if g[k] < 0.5 {
            k += 1;
            continue;
        }
        let a = k;
        while k + 1 < n && g[k + 1] >= 0.5 {
            k += 1;
        }
        // Between stations, where the share passes one half
        let from = if a > 0 { a as f32 - (g[a] - 0.5) / (g[a] - g[a - 1]) } else { 0.0 };
        let to = if k + 1 < n { k as f32 + (g[k] - 0.5) / (g[k] - g[k + 1]) } else { k as f32 };
        if to - from > most {
            (most, best) = (to - from, [from, to]);
        }
        k += 1;
    }
    best
}

/// Fasten muscles that end in a tendon to the nearest station of it
fn join(parts: &mut [Part]) {
    for i in 0..parts.len() {
        let Some(name) = classify::track(&parts[i].name).map(|t| t.onto).filter(|n| !n.is_empty() && parts[i].run.is_some()) else { continue };
        let end = parts[i].run.as_ref().unwrap().pins.last().unwrap().0;
        let k = parts.iter().position(|q| q.name == name && q.side == parts[i].side && q.run.is_some()).unwrap_or_else(|| panic!("{}: no {name}", parts[i].name));
        let s = parts[k].run.as_ref().unwrap().stops.iter().enumerate().min_by(|a, b| a.1.0.distance(end).total_cmp(&b.1.0.distance(end))).unwrap().0;
        let r = parts[i].run.as_mut().unwrap();
        r.onto = Some((k, s));
        r.pins.last_mut().unwrap().1 = top4(vec![(STOP + s, 1.0)]);
    }
}

/// Carry the centreline of muscles that end in a shared tendon on to the bone, so that moving the
/// far joint changes their measured length.
fn tails(parts: &mut [Part]) {
    for (name, into) in classify::TAILS {
        for i in 0..parts.len() {
            if parts[i].name != name || parts[i].centre.is_empty() {
                continue;
            }
            // An attachment area bears the name of its muscle
            let Some(q) = parts.iter().find(|q| q.name == into && q.side == parts[i].side && q.sys != sys("patch")) else { panic!("{name}: no {into}") };
            let end = parts[i].centre.last().unwrap().0;
            let more: Vec<(Vec3, Skin)> = if let Some(r) = &q.run {
                vec![*r.pins.last().unwrap()]
            } else if q.centre.len() > 2 {
                let k = (0..q.centre.len()).min_by(|&a, &b| q.centre[a].0.distance(end).total_cmp(&q.centre[b].0.distance(end))).unwrap();
                q.centre[(k + 1).min(q.centre.len() - 1)..].to_vec()
            } else {
                // The far tip of the tendon: forward on the foot, otherwise down
                let far = |v: &Vec3| if into.contains("digitorum") { v.z } else { -v.y };
                let top = q.pos.iter().map(far).fold(f32::MIN, f32::max);
                let tip: Vec<usize> = (0..q.pos.len()).filter(|&k| far(&q.pos[k]) > top - 0.012).collect();
                let mut m: BTreeMap<usize, f32> = BTreeMap::new();
                for &k in &tip {
                    for c in 0..4 {
                        *m.entry(q.skin[k].j[c] as usize).or_default() += q.skin[k].w[c];
                    }
                }
                vec![(tip.iter().map(|&k| q.pos[k]).sum::<Vec3>() / tip.len() as f32, top4(m.into_iter().collect()))]
            };
            parts[i].centre.extend(more);
        }
    }
}

/// Let the corners that share a place, as they do along the seams of a texture, become one
fn seamless(p: &Part, idx: &[u32]) -> Vec<u32> {
    let mut at: HashMap<[u32; 3], Vec<u32>> = HashMap::default();
    let one: Vec<u32> = idx
        .iter()
        .map(|&v| {
            let here = at.entry(p.pos[v as usize].to_array().map(f32::to_bits)).or_default();
            // Not across a sharp edge
            here.iter().copied().find(|&o| p.nrm[o as usize].dot(p.nrm[v as usize]) > 0.8).unwrap_or_else(|| {
                here.push(v);
                v
            })
        })
        .collect();
    one.chunks_exact(3).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).flatten().copied().collect()
}

/// How much it counts, against its place in the man, where a corner lies in the woman
const HER_SHARE: f32 = 0.6;
/// How far a level of detail may stray from the full surface in her, against what is asked of it
const HER_LIMIT: f32 = 1.8;

/// Simplify a surface that is shown in two shapes: `pos` and, unless empty, `her`. Nine attributes a corner.
fn simplify(idx: &[u32], pos: &[[f32; 3]], attr: &[f32], weights: &[f32; 9], lock: &mut [bool], least: usize, e: f32, her: &[Vec3]) -> Vec<u32> {
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(pos.as_ptr().cast(), pos.len() * 12) };
    let va = meshopt::VertexDataAdapter::new(bytes, 12, 0).unwrap();
    let mut used = idx.to_vec();
    used.sort_unstable();
    used.dedup();
    loop {
        let out = meshopt::simplify_with_attributes_and_locks(idx, &va, attr, weights, 36, lock, least, e, meshopt::SimplifyOptions::ErrorAbsolute, None);
        if her.is_empty() || out.is_empty() || out.len() == idx.len() {
            return out;
        }
        // The error is an average over the triangles around. Where the two shapes differ most, as in a
        // fold of the skin, that lets single corners stray far in her: those stay.
        let mesh = |at: &dyn Fn(u32) -> Vec3A| Bvh::new(out.chunks(3).map(|c| [at(c[0]), at(c[1]), at(c[2])]).collect());
        let (his, hers) = (mesh(&|v| Vec3A::from(pos[v as usize])), mesh(&|v| her[v as usize].into()));
        let stray: Vec<u32> = used
            .par_iter()
            .copied()
            .filter(|&v| {
                let d = hers.closest_point(her[v as usize].into(), 0.05).0;
                !lock[v as usize] && d > HER_LIMIT * e && d > 1.5 * his.closest_point(pos[v as usize].into(), 0.05).0
            })
            .collect();
        if stray.is_empty() {
            return out;
        }
        stray.iter().for_each(|&v| lock[v as usize] = true);
    }
}

fn extent<'a>(p: impl Iterator<Item = &'a [f32; 3]>) -> f32 {
    let (lo, hi) = p.fold((Vec3::MAX, Vec3::MIN), |b, q| (b.0.min((*q).into()), b.1.max((*q).into())));
    (hi - lo).max_element().max(1e-6)
}

fn lods(p: &mut Part, her: Option<&woman::Woman>) {
    let uv = !p.uv.is_empty();
    let mut prev: Vec<u32> = p.tri.iter().flatten().copied().collect();
    for l in 0..3 {
        let e = LOD_ERR[l] * if p.sys == sys("patch") { 0.7 } else { 1.0 };
        let nw = [0.00004, 0.0003, 0.0009][l];
        // From afar the texture is a blur, so nothing needs to be kept for it
        let far = l == 2;
        let uw = if far { 0.0 } else { nw * 0.12 };
        let from = if far { seamless(p, &prev) } else { prev.clone() };
        // Only corners in use: a spare one in the same place would pass for a seam
        let mut own = from.clone();
        own.sort_unstable();
        own.dedup();
        let idx: Vec<u32> = from.iter().map(|v| own.binary_search(v).unwrap() as u32).collect();
        let pos: Vec<[f32; 3]> = own.iter().map(|&v| p.pos[v as usize].to_array()).collect();
        let attr: Vec<f32> = own
            .iter()
            .flat_map(|&v| {
                let (n, t) = (p.nrm[v as usize], if uv { p.uv[v as usize] } else { Vec2::ZERO });
                let d = her.map_or(Vec3::ZERO, |w| w.shift(p, v));
                [n.x, n.y, n.z, p.mask[v as usize], t.x, t.y, d.x, d.y, d.z]
            })
            .collect();
        let dw = HER_SHARE / extent(pos.iter());
        let mut lock: Vec<bool> = own.iter().map(|&v| !p.seam.is_empty() && p.seam[v as usize]).collect();
        let hers: Vec<Vec3> = her.filter(|_| p.sex == 0).map_or(vec![], |w| own.iter().map(|&v| w.place(p, v)).collect());
        let out = simplify(&idx, &pos, &attr, &[nw, nw, nw, nw * 1.2, uw, uw, dw, dw, dw], &mut lock, 48, e, &hers);
        if out.len() >= 24 {
            prev = out.iter().map(|&v| own[v as usize]).collect();
        }
        p.lod[l] = meshopt::optimize_vertex_cache(&prev, p.pos.len());
    }
}

/// Simplify all regions of a continuous surface together, so no gaps open along their seams.
fn lods_joined(parts: &mut [Part], s: usize, her: Option<&woman::Woman>) {
    let ids: Vec<usize> = (0..parts.len()).filter(|&i| parts[i].sys == s && !parts[i].tri.is_empty() && parts[i].sex != woman::HERS).collect();
    let (mut pos, mut attr, mut idx, mut owner): (Vec<[f32; 3]>, Vec<f32>, Vec<u32>, Vec<(u32, u32)>) = Default::default();
    for (n, &i) in ids.iter().enumerate() {
        let (p, base) = (&parts[i], pos.len() as u32);
        for k in 0..p.pos.len() {
            pos.push(p.pos[k].to_array());
            attr.extend(p.nrm[k].to_array());
            attr.push(p.mask[k]);
            attr.extend(p.uv.get(k).copied().unwrap_or_default().to_array());
            attr.extend(her.map_or(Vec3::ZERO, |w| w.shift(p, k as u32)).to_array());
            owner.push((n as u32, k as u32));
        }
        // Walls follow from the borders that are left
        let wall = |t: &[u32; 3]| !p.column.is_empty() && p.flat[t[0] as usize];
        idx.extend(p.tri.iter().filter(|t| !wall(t)).flatten().map(|v| v + base));
    }
    let hers: Vec<Vec3> = if her.is_none() { vec![] } else { pos.iter().zip(attr.chunks(9)).map(|(p, a)| Vec3::from(*p) + Vec3::from_slice(&a[6..])).collect() };
    let lock: Vec<bool> = pos.iter().map(|p| her.is_some_and(|w| (s == sys("skin") || s == sys("fat")) && w.on_edge((*p).into()))).collect();
    // The fascia is smooth to begin with, and its texture runs on evenly
    let film = s == sys("fascia") || s == sys("fat");
    let dw = HER_SHARE / extent(pos.iter());
    for l in 0..3 {
        let nw = [0.00004, 0.0003, 0.0009][l];
        let (e, uw) = (LOD_ERR[l] * if film && l == 0 { 2.0 } else { 1.0 }, nw * if film { 0.12 } else { 1.2 });
        idx = simplify(&idx, &pos, &attr, &[nw, nw, nw, nw * 1.2, uw, uw, dw, dw, dw], &mut lock.clone(), 0, e, &hers);
        let mut out: Vec<Vec<u32>> = vec![vec![]; ids.len()];
        for t in idx.chunks_exact(3) {
            out[owner[t[0] as usize].0 as usize].extend(t.iter().map(|&v| owner[v as usize].1));
        }
        for (n, o) in out.into_iter().enumerate() {
            let p = &mut parts[ids[n]];
            if p.name.contains("Hairs") || p.name.contains("lashes") {
                // Hairs stay whole up close and give way to the painted brow further off
                p.lod[l] = if l < 2 { p.tri.iter().flatten().copied().collect() } else { vec![] };
                continue;
            }
            let o = if p.column.is_empty() { o } else { fat::walled(o, &p.column, l) };
            p.lod[l] = if o.is_empty() { vec![] } else { meshopt::optimize_vertex_cache(&o, p.pos.len()) };
        }
    }
}

/// Where a surface that is smooth in him has a sharp fold in her, as where neighbours go by different fields
fn folded(parts: &[Part], w: &woman::Woman) {
    let mut sum: Vec<(usize, &str, Vec3)> = parts
        .par_iter()
        .filter(|p| !p.tri.is_empty() && p.sex == 0)
        .filter_map(|p| {
            let place: Vec<Vec3> = (0..p.pos.len() as u32).map(|v| w.place(p, v)).collect();
            let mut side: HashMap<(woman::Key, woman::Key), [Vec3; 2]> = HashMap::default();
            let (mut n, mut at) = (0, Vec3::ZERO);
            for t in &p.tri {
                let face = |q: &[Vec3]| (q[t[1] as usize] - q[t[0] as usize]).cross(q[t[2] as usize] - q[t[0] as usize]);
                let (his, hers) = (face(&p.pos), face(&place));
                if his.length() < 1e-9 || hers.length() < 1e-10 {
                    continue;
                }
                let own = [his.normalize(), hers.normalize()];
                for k in 0..3 {
                    let (a, b) = (woman::key(p.pos[t[k] as usize]), woman::key(p.pos[t[(k + 1) % 3] as usize]));
                    if let Some(o) = side.insert((a.min(b), a.max(b)), own) {
                        if o[0].dot(own[0]) > 0.5 && o[1].dot(own[1]) < -0.2 {
                            n += 1;
                            at = place[t[k] as usize];
                        }
                    }
                }
            }
            (n > 0).then_some((n, p.name.as_str(), at))
        })
        .collect();
    sum.sort_by(|a, b| b.0.cmp(&a.0));
    println!("  folded in her: {} edges", sum.iter().map(|x| x.0).sum::<usize>());
    sum.iter().take(25).for_each(|x| println!("    {} {} near {:.3}", x.0, x.1, x.2));
}

/// How far the levels of detail stray from the full surface, in him and in her: half of all corners, one
/// in a hundred, one in a thousand and the worst, in millimetres
fn stray(parts: &[Part], her: Option<&woman::Woman>) {
    for (s, key) in SYS.iter().enumerate() {
        for (who, w) in [("him", None), ("her", her)] {
            let of: Vec<&Part> = parts.iter().filter(|p| p.sys == s && !p.tri.is_empty() && p.sex != if w.is_some() { woman::HIS } else { woman::HERS }).collect();
            let at = |p: &Part, v: u32| w.map_or(p.pos[v as usize], |w| w.place(p, v));
            for l in 0..3 {
                let mesh = |of: &[&Part]| Bvh::new(of.iter().flat_map(|q| q.lod[l].chunks(3).map(|c| [c[0], c[1], c[2]].map(|v| at(q, v).into()))).collect());
                // Next to its border a region of skin may give way to its neighbour
                let whole = (s == sys("skin")).then(|| mesh(&of));
                let mut d: Vec<(f32, Vec3, &str)> = of
                    .par_iter()
                    .filter(|p| !p.lod[l].is_empty())
                    .flat_map_iter(|p| {
                        let own = whole.is_none().then(|| mesh(&[p]));
                        let to = whole.as_ref().or(own.as_ref()).unwrap();
                        let step = (p.pos.len() / 3000).max(1);
                        (0..p.pos.len() as u32).step_by(step).map(|v| (to.closest_point(at(p, v).into(), 0.05).0 * 1e3, at(p, v), p.name.as_str())).collect::<Vec<_>>()
                    })
                    .collect();
                if d.is_empty() {
                    continue;
                }
                d.sort_by(|a, b| a.0.total_cmp(&b.0));
                let q = |k: f32| d[((d.len() - 1) as f32 * k) as usize].0;
                let worst = d.last().unwrap();
                println!("{key:7} {who} {l}: {:.3} {:.3} {:.3} {:.3} {} {:.3}", q(0.5), q(0.99), q(0.999), worst.0, worst.2, worst.1);
            }
        }
    }
}

pub fn hemi(i: usize, n: usize) -> Vec3 {
    let u = (i as f32 + 0.5) / n as f32;
    let a = i as f32 * 2.399_963_2;
    let r = u.sqrt();
    Vec3::new(r * a.cos(), r * a.sin(), (1.0 - u).sqrt())
}

/// Which muscle a part belongs to, by the list that the app has its muscles from, and the side to look at some of them
/// from: a yaw, from the front round by the left, and a pitch, in degrees
fn muscle_of() -> (HashMap<&'static str, usize>, HashMap<usize, [f32; 3]>) {
    let list = [include_str!("../../../data/muscles-axial.txt"), include_str!("../../../data/muscles-upper.txt"), include_str!("../../../data/muscles-lower.txt")];
    let (mut of, mut from, mut n) = (HashMap::default(), HashMap::default(), 0);
    for l in list.iter().flat_map(|t| t.lines()) {
        n += l.starts_with("= ") as usize;
        if let Some(names) = l.strip_prefix("parts:") {
            names.split(';').for_each(|name| _ = of.insert(name.trim(), n));
        } else if let Some(way) = l.strip_prefix("look:") {
            let [(ys, yc), (ps, pc)] = std::array::from_fn(|k| way.split_whitespace().nth(k).unwrap().parse::<f32>().unwrap().to_radians().sin_cos());
            from.insert(n, [ys * pc, ps, yc * pc]);
        }
    }
    (of, from)
}

/// For each muscle: which muscles lie between it and the skin (`over`), how many on average (`cover`), or how much
/// of it they hide even from where it is most exposed (`view`) if that is more. For an organ, `cover` is how much
/// of it other organs hide even from there. Some tendons of the source run through the capsule that they should
/// lie on; `veil` names what hides them.
fn layering(parts: &mut [Part], bones: &Bvh, her_bones: Option<&Bvh>, her: Option<&woman::Woman>) {
    let mx = Vec3::new(-1.0, 1.0, 1.0);
    let mut skin = vec![];
    let mut all = vec![];
    let mut own = vec![];
    let mut eyes = vec![];
    let (mut bands, mut whose_band) = (vec![], vec![]);
    for (i, p) in parts.iter().enumerate() {
        let push = |out: &mut Vec<[Vec3A; 3]>, l: usize| {
            for c in p.lod[l].chunks(3) {
                let q = [c[0], c[1], c[2]].map(|i| p.pos[i as usize]);
                out.push(q.map(|v| v.into()));
                if p.mirrored {
                    out.push(q.map(|v| (v * mx).into()));
                }
            }
        };
        if p.sex == woman::HERS {
            continue;
        } else if p.name == "Sclera" || p.name == "Cornea" {
            push(&mut eyes, 2);
        } else if p.sys == sys("skin") {
            push(&mut skin, 2);
        } else if p.sys == sys("muscle") {
            push(&mut all, 2);
            own.resize(all.len(), i);
        } else if p.sys == sys("joint") && !p.name.contains(" disc") && p.name != "Pubic symphysis" {
            push(&mut bands, 0);
            whose_band.resize(bands.len(), i);
        }
    }
    let (skin, all, bands, eyes) = (Bvh::new(skin), Bvh::new(all), Bvh::new(bands), Bvh::new(eyes));
    // Capsules and ligaments right in front of a muscle, seen from the nearest skin
    let veil = |p: &Part| -> Vec<usize> {
        let (mut hits, mut buf): (BTreeMap<usize, f32>, _) = (BTreeMap::new(), vec![]);
        let step = (p.tri.len() / 6000).max(1);
        for t in p.tri.iter().step_by(step) {
            let [a, b, c] = t.map(|i| p.pos[i as usize]);
            let (q, n) = ((a + b + c) / 3.0, (b - a).cross(c - a) * 0.5);
            let (d, at) = skin.closest_point(q.into(), 0.3);
            let dir = (Vec3::from(at) - q).normalize_or_zero();
            if dir.dot(n) <= 0.15 * n.length() {
                continue;
            }
            bands.crossings((q + dir * 0.0002).into(), dir.into(), d.min(0.012), &mut buf);
            let mut s: Vec<usize> = buf.iter().map(|&t| whose_band[t as usize]).collect();
            s.sort_unstable();
            s.dedup();
            s.into_iter().for_each(|o| *hits.entry(o).or_default() += n.length() * step as f32);
        }
        hits.into_iter().filter(|x| x.1 > 0.00006).map(|x| x.0).collect()
    };
    // Organs in him and in her, and whose each triangle is. The omentum is folded away for what lies under it.
    let organs = [None, her].map(|w| {
        let (mut t, mut whose) = (vec![], vec![]);
        for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.sys == sys("organ") && p.name != "Greater omentum" && p.sex != if w.is_some() { woman::HIS } else { woman::HERS }) {
            for c in p.lod[2].chunks(3) {
                let q = [c[0], c[1], c[2]].map(|i| w.map_or(p.pos[i as usize], |w| w.place(p, i)));
                t.push(q.map(|v| v.into()));
                if p.mirrored {
                    t.push(q.map(|v| (v * mx).into()));
                }
            }
            // The small bowel is a line with a width
            for l in p.lines.iter().filter(|_| p.mat == mat::GUT) {
                let l: Vec<flow::Pt> = l.iter().map(|q| flow::Pt { p: w.map_or(q.p, |w| w.thread(p, q)), ..*q }).collect();
                t.extend(flow::hull(&l, 8).into_iter().map(|t| t.map(Vec3A::from)));
            }
            whose.resize(t.len(), i);
        }
        (Bvh::new(t), whose)
    });
    let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
    let some = |p: &Part, n: usize| (0..p.pos.len()).step_by((p.pos.len() / n).max(1)).map(|i| (p.pos[i], p.nrm[i])).collect::<Vec<(Vec3, Vec3)>>();
    // From where most of some points on a part are in view, and how much of them others hide even from there.
    // `muscle`: the parts that belong to it, the ligaments that turn to glass in front of it, and what a point is
    // still worth behind another muscle.
    let look = |p: &Part, pts: &[(Vec3, Vec3)], muscle: Option<(&[usize], &[usize], f32)>| {
        let mut best = (f32::MIN, 0.0, Vec3::Z);
        let mut buf = vec![];
        let bones = if p.sex == woman::HERS { her_bones.unwrap() } else { bones };
        let (round, whose) = &organs[(p.sex == woman::HERS) as usize];
        let organ = p.sys == sys("organ");
        let aside = pts.iter().map(|x| x.0.x).sum::<f32>() / pts.len() as f32;
        // The trunk may stand before an arm, and one leg before the other
        let far = if muscle.is_some() { 1.5 } else { 0.4 };
        for a in 0..32 {
            // The muscles of the sole show only from below
            for el in if muscle.is_some() { &[-56f32, -32.0, -8.0, 8.0, 24.0, 40.0][..] } else { &[-8.0, 8.0, 24.0] } {
                let (a, el) = (a as f32 / 32.0 * std::f32::consts::TAU, el.to_radians());
                let d = Vec3::new(a.sin() * el.cos(), el.sin(), a.cos() * el.cos());
                let (mut s, mut hidden) = (0.0, 0.0);
                for (q, nn) in pts {
                    let c = nn.dot(d);
                    if c > 0.0 && !bones.occluded((*q + *nn * 0.002).into(), d.into(), far) {
                        s += c;
                        if organ {
                            round.crossings((*q + *nn * 0.0008).into(), d.into(), 0.4, &mut buf);
                            hidden += if buf.iter().any(|&t| names[whose[t as usize]] != p.name) { c } else { 0.0 };
                        } else if let Some((kin, clear, _)) = muscle {
                            // Membranes and ligaments hide as well as bone
                            bands.crossings((*q + *nn * 0.0008).into(), d.into(), far, &mut buf);
                            if buf.iter().any(|&t| !clear.contains(&whose_band[t as usize])) {
                                s -= c;
                                continue;
                            }
                            all.crossings((*q + *nn * 0.0008).into(), d.into(), far, &mut buf);
                            let behind = buf.iter().any(|&t| !kin.contains(&own[t as usize])) || eyes.occluded((*q + *nn * 0.0008).into(), d.into(), 0.1);
                            hidden += if behind { c } else { 0.0 };
                        }
                    }
                }
                // Prefer calm, near-frontal or near-dorsal angles when it costs little. An open belly is looked
                // into from the front, and what lies to one side from that side.
                let turn = if organ { 0.3 * a.cos() + 0.15 * a.sin() * (aside * 50.0).clamp(-1.0, 1.0) } else { 0.06 * a.cos().abs() };
                // A look from far below or above has to be worth it
                let tilt = match (el.to_degrees() - 8.0).abs() { x if x < 20.0 => 0.05 * x / 16.0, x if x < 50.0 => 0.2, _ => 0.3 };
                let clear = (s - muscle.map_or(0.8, |m| 1.0 - m.2) * hidden) * (1.0 + turn - tilt);
                if clear > best.0 {
                    best = (clear, hidden / s.max(1e-6), d);
                }
            }
        }
        (best.1, best.2.to_array())
    };
    // Around a muscle that lies deep, the app turns the others to glass; one near the skin stays among them
    let worth = |above: f32| if above > 0.3 { 0.5 } else { 0.1 };
    let veils: Vec<Vec<usize>> = parts.par_iter().map(|p| if p.sys == sys("muscle") && !p.tri.is_empty() && p.sex != woman::HERS { veil(p) } else { vec![] }).collect();
    let res: Vec<(f32, Vec<(usize, f32)>, [f32; 3])> = parts
        .par_iter()
        .enumerate()
        .map(|(me, p)| {
            if p.pos.is_empty() {
                return (0.0, vec![], [0.0, 0.0, 1.0]);
            }
            let pts = some(p, 400);
            let mut hits: BTreeMap<usize, f32> = BTreeMap::new();
            let mut n = 0f32;
            let mut buf = vec![];
            if matches!(SYS[p.sys], "muscle" | "bone" | "joint") {
                for (q, nn) in &pts {
                    let (d, at) = skin.closest_point((*q).into(), 0.3);
                    let dir = (Vec3::from(at) - *q).normalize_or(*nn);
                    if dir.dot(*nn) < 0.15 {
                        continue;
                    }
                    n += 1.0;
                    all.crossings((*q + *nn * 0.0008).into(), dir.into(), d, &mut buf);
                    let mut s: Vec<usize> = buf.iter().map(|&t| own[t as usize]).filter(|&o| o != me).collect();
                    s.sort_unstable();
                    s.dedup();
                    for o in s {
                        *hits.entry(o).or_default() += 1.0;
                    }
                }
            }
            let mut over: Vec<(usize, f32)> = hits.into_iter().map(|(o, c)| (o, c / n.max(1.0))).filter(|x| x.1 > 0.08).collect();
            over.sort_by(|a, b| b.1.total_cmp(&a.1));
            let above = over.iter().map(|x| x.1).sum::<f32>();
            let (hidden, view) = look(p, &pts, (p.sys == sys("muscle")).then_some((&[me], &veils[me], worth(above))));
            let cover = if p.sys == sys("organ") { hidden } else { above };
            (cover, over.into_iter().take(8).collect(), view)
        })
        .collect();
    // An organ that was cut is looked at as a whole as well. Its first piece keeps that view.
    let mut cut: BTreeMap<(&str, u8), Vec<usize>> = BTreeMap::new();
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| !p.piece.is_empty() && p.side != "r" && !p.pos.is_empty()) {
        cut.entry((&p.name, p.sex)).or_default().push(i);
    }
    let cut: Vec<Vec<usize>> = cut.into_values().filter(|x| x.len() > 1).collect();
    let whole: Vec<_> = cut.par_iter().map(|c| look(&parts[c[0]], &c.iter().flat_map(|&i| some(&parts[i], 800 / c.len())).collect::<Vec<_>>(), None)).collect();
    // A muscle is looked at as a whole, however many heads it has
    let (of, from) = muscle_of();
    let mut heads: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| matches!(SYS[p.sys], "muscle" | "deep") && p.side != "r" && !p.tri.is_empty()) {
        if let Some(&m) = of.get(p.name.as_str()) {
            heads.entry(m).or_default().push(i);
        }
    }
    let heads: Vec<Vec<usize>> = heads.into_values().collect();
    let seen: Vec<_> = heads
        .par_iter()
        .map(|h| {
            let area = |i: usize| parts[i].tri.iter().map(|t| { let [a, b, c] = t.map(|k| parts[i].pos[k as usize]); (b - a).cross(c - a).length() }).sum::<f32>();
            let area: Vec<f32> = h.iter().map(|&i| area(i)).collect();
            let all: f32 = area.iter().sum();
            // The biggest head has most to say in how deep a muscle lies
            let size = |i: usize| parts[i].pos.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), q| (l.min(*q), h.max(*q)));
            let size: Vec<f32> = h.iter().map(|&i| size(i)).map(|(l, h)| l.distance_squared(h)).collect();
            let above = h.iter().zip(&size).map(|(&i, w)| res[i].0 * w).sum::<f32>() / size.iter().sum::<f32>();
            // As many points on each as it has of the surface
            let pts: Vec<_> = h.iter().zip(&area).flat_map(|(&i, a)| some(&parts[i], (600.0 * a / all) as usize + 1)).collect();
            let clear: Vec<usize> = h.iter().flat_map(|&i| veils[i].iter().copied()).collect();
            let (hidden, view) = look(&parts[h[0]], &pts, Some((h, &clear, worth(above))));
            // Where several sides are much the same, a look at the pictures decides
            (hidden.max(above), from.get(&of[parts[h[0]].name.as_str()]).copied().unwrap_or(view))
        })
        .collect();
    for ((p, r), v) in parts.iter_mut().zip(res).zip(veils) {
        (p.cover, p.over, p.view) = r;
        p.veil = v;
    }
    for (h, w) in heads.iter().zip(seen) {
        h.iter().for_each(|&i| (parts[i].cover, parts[i].view) = w);
    }
    for (c, w) in cut.iter().zip(whole) {
        parts[c[0]].whole = Some(w);
    }
}

/// A direction folded onto a square, -1..1
fn oct(n: Vec3) -> [f32; 2] {
    let s = n.x.abs() + n.y.abs() + n.z.abs();
    let mut p = Vec2::new(n.x, n.y) / s;
    if n.z < 0.0 {
        p = Vec2::new((1.0 - p.y.abs()) * if p.x >= 0.0 { 1.0 } else { -1.0 }, (1.0 - p.x.abs()) * if p.y >= 0.0 { 1.0 } else { -1.0 });
    }
    p.to_array()
}

/// A stream with one entry per vertex, in the denser of the mesh library's two formats
fn squeeze<T>(v: &[T]) -> Vec<u8> {
    let n = std::mem::size_of::<T>();
    unsafe {
        let mut out = vec![0; meshopt::ffi::meshopt_encodeVertexBufferBound(v.len(), n)];
        let len = meshopt::ffi::meshopt_encodeVertexBufferLevel(out.as_mut_ptr(), out.len(), v.as_ptr().cast(), v.len(), n, 3, 1);
        assert!(len > 0);
        out.truncate(len);
        out
    }
}

/// A list of vertices
fn sequence(v: &[u32]) -> Vec<u8> {
    unsafe {
        let mut out = vec![0; meshopt::ffi::meshopt_encodeIndexSequenceBound(v.len(), v.iter().max().map_or(1, |m| *m as usize + 1))];
        let len = meshopt::ffi::meshopt_encodeIndexSequence(out.as_mut_ptr(), out.len(), v.as_ptr(), v.len());
        assert!(len > 0);
        out.truncate(len);
        out
    }
}

fn w8(w: [f32; 4]) -> [u8; 4] {
    let mut q = w.map(|x| (x * 255.0).round() as i32);
    q[0] += 255 - q.iter().sum::<i32>();
    q.map(|x| x.clamp(0, 255) as u8)
}

/// A name that changes with the contents, so a browser never pairs a cached pack with a newer index
fn stamped(name: &str, bytes: &[u8]) -> String {
    let mut c = flate2::Crc::new();
    c.update(bytes);
    format!("{name}.{:08x}.bin", c.sum())
}

fn write(out: &str, parts: &[Part], mirror_id: &[i32], rg: &rig::Rig, her: Option<&woman::Woman>) {
    std::fs::create_dir_all(out).unwrap();
    for f in std::fs::read_dir(out).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().ends_with(".bin")) {
        std::fs::remove_file(f.path()).unwrap();
    }
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for p in parts {
        for v in p.pos.iter().chain(p.lines.iter().flatten().map(|q| &q.p)) {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    // The midline must land exactly on a step of the 16-bit grid, or the two halves show a hairline gap
    let step = (hi.x.max(-lo.x) + 0.002) / 32767.0;
    lo.x = -32767.0 * step;
    hi.x = 32768.0 * step;
    let ext = hi - lo;
    let qp = |v: Vec3| ((v - lo) / ext * 65535.0).round().clamp(Vec3::ZERO, Vec3::splat(65535.0)).to_array().map(|x| x as u16);

    let nl = parts.len();
    let gz = |b: &[u8]| {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::best());
        e.write_all(b).unwrap();
        e.finish().unwrap()
    };
    let mut man_sys = vec![];
    let mut corners: Vec<[usize; 3]> = vec![[0; 3]; nl];
    let mut total = [0usize; 3];
    // What only she has comes in packs of its own, fetched when she is shown
    for s in 0..=SYS.len() {
        let ids: Vec<usize> = (0..nl).filter(|&i| if parts[i].sex == woman::HERS { s == SYS.len() } else { parts[i].sys == s } && !parts[i].tri.is_empty()).collect();
        let key = SYS.get(s).copied().unwrap_or("woman");
        if ids.is_empty() {
            continue;
        }
        // new vertex order per part: coarse level first
        let order: Vec<(Vec<u32>, [usize; 4])> = ids
            .par_iter()
            .map(|&i| {
                let p = &parts[i];
                let mut seen = vec![false; p.pos.len()];
                let mut o = vec![];
                let mut cut = [0; 4];
                for (k, l) in [2usize, 1, 0].into_iter().enumerate() {
                    for &v in &p.lod[l] {
                        if !seen[v as usize] {
                            seen[v as usize] = true;
                            o.push(v);
                        }
                    }
                    cut[k + 1] = o.len();
                }
                (o, cut)
            })
            .collect();
        let mut remap: Vec<Vec<u32>> = ids.iter().map(|&i| vec![u32::MAX; parts[i].pos.len()]).collect();
        let mut base = 0usize;
        let mut levels = vec![];
        for k in 0..3 {
            let l = 2 - k;
            let (mut a, mut b, mut c, mut d): (Vec<[u16; 4]>, Vec<[u8; 8]>, Vec<[u16; 4]>, Vec<[u8; 4]>) = Default::default();
            for (n, &i) in ids.iter().enumerate() {
                let p = &parts[i];
                let (o, cut) = &order[n];
                for &v in &o[cut[k]..cut[k + 1]] {
                    let v = v as usize;
                    remap[n][v] = (base + a.len()) as u32;
                    let q = qp(p.pos[v]);
                    a.push([q[0], q[1], q[2], i as u16]);
                    let sk = p.skin[v];
                    let w = w8(sk.w);
                    b.push([sk.j[0], sk.j[1], sk.j[2], sk.j[3], w[0], w[1], w[2], w[3]]);
                    // An even number of steps, so that a normal along an axis stays there
                    let steps = if k == 0 { 1022.0 } else { 4094.0 };
                    let nn = oct(p.nrm[v]).map(|x| ((x + 1.0) * 0.5 * steps).round() as u16);
                    let uv = if p.uv.is_empty() { [0.0; 2] } else { p.uv[v].to_array() };
                    let uv = if p.mat == mat::SKIN {
                        // Skin has no texture: how much this is lip and nail, and above them how far the normal
                        // in her is from this one, half way up its range where they are the same
                        let hers = oct(p.hers.get(v).copied().unwrap_or(p.nrm[v]));
                        [0, 1].map(|k| {
                            let here = (nn[k] as f32 / steps * 2047.0 + 0.25).floor() as i32;
                            let off = ((hers[k] + 1.0) * 1023.0).round() as i32 - here + 1024;
                            (off & 2047) as u16 * 32 + (uv[k].clamp(0.0, 1.0) * 31.0).round() as u16
                        })
                    } else {
                        uv.map(|x| (x * 1024.0).round().clamp(0.0, 65535.0) as u16)
                    };
                    c.push([nn[0], nn[1], uv[0], uv[1]]);
                    let un = |x: f32| (x.clamp(0.0, 1.0) * 63.0).round() as u8;
                    d.push([un(p.ao[v][0]), un(p.ao[v][1]), un(p.mask[v]), un(p.thick[v] / 0.05)]);
                }
            }
            // Corners are numbered in the order of their first use. One bit for each says whether it comes
            // with this level, where the new ones stand in that very order, or is on a list of older ones.
            let mut seen: HashMap<u32, u32> = HashMap::default();
            let (mut ix, mut old, mut new) = (vec![], vec![], vec![]);
            for (n, &i) in ids.iter().enumerate() {
                corners[i][l] = parts[i].lod[l].len();
                for &v in &parts[i].lod[l] {
                    let v = remap[n][v as usize];
                    let count = seen.len();
                    ix.push(*seen.entry(v).or_insert_with(|| {
                        if count % 8 == 0 {
                            new.push(0u8);
                        }
                        if v as usize >= base {
                            assert_eq!(v as usize, base + count - old.len());
                            new[count / 8] |= 1 << (count % 8);
                        } else {
                            old.push(v);
                        }
                        count as u32
                    }));
                }
            }
            let nv = a.len();
            base += nv;
            let enc = [squeeze(&a), squeeze(&b), squeeze(&c), squeeze(&d), meshopt::encode_index_buffer(&ix, seen.len()).unwrap(), sequence(&old), new];
            let bytes: Vec<u8> = enc.concat();
            let z = gz(&bytes);
            let file = stamped(&format!("{key}.{l}"), &z);
            std::fs::write(format!("{out}/{file}"), &z).unwrap();
            total[l] += z.len();
            levels.push(json!({"file": file, "bytes": z.len(), "verts": nv, "old": old.len(), "indices": ix.len(), "sizes": enc.iter().map(|e| e.len()).collect::<Vec<_>>()}));
        }
        println!("{:8} parts {:5}  verts {:?}  tris {:?}  kB {:?}", key, ids.len(), levels.iter().map(|l| l["verts"].as_u64().unwrap()).collect::<Vec<_>>(), levels.iter().map(|l| l["indices"].as_u64().unwrap() / 3).collect::<Vec<_>>(), levels.iter().map(|l| l["bytes"].as_u64().unwrap() / 1000).collect::<Vec<_>>());
        man_sys.push(json!({"key": key, "levels": levels}));
    }

    // ---- Centrelines ----
    let (mut a, mut b): (Vec<[u16; 4]>, Vec<[u8; 8]>) = Default::default();
    let mut tau: Vec<[u16; 2]> = vec![];
    let mut up: Vec<u32> = vec![];
    let mut lines = vec![];
    let (tmax, rmax) = parts.iter().flat_map(|p| p.lines.iter().flatten()).fold((0f32, 0f32), |m, q| (m.0.max(q.tau), m.1.max(q.r)));
    for (i, p) in parts.iter().enumerate() {
        for l in &p.lines {
            lines.push(json!([i, l.len()]));
            for q in l {
                let v = qp(q.p);
                a.push([v[0], v[1], v[2], (q.r / rmax * 65535.0) as u16]);
                let w = w8(q.skin.w);
                b.push([q.skin.j[0], q.skin.j[1], q.skin.j[2], q.skin.j[3], w[0], w[1], w[2], w[3]]);
                tau.push([(q.tau / tmax * 65535.0) as u16, (q.cover * 65535.0).round() as u16]);
                up.push(if q.up < 0 { 0 } else { (a.len() as i32 - 1 - q.up) as u32 });
            }
        }
    }
    let enc = [squeeze(&a), squeeze(&b), squeeze(&tau), squeeze(&up)];
    let z = gz(&enc.concat());
    let lines_file = stamped("lines", &z);
    std::fs::write(format!("{out}/{lines_file}"), &z).unwrap();
    println!("centrelines {} points, {} kB", a.len(), z.len() / 1000);

    // ---- Manifest ----
    let mut groups: Vec<Vec<String>> = vec![];
    let mut gi: HashMap<Vec<String>, usize> = HashMap::default();
    let r4 = |x: f32| (x as f64 * 1e4).round() / 1e4;
    let r3 = |x: f32| (x as f64 * 1e3).round() / 1e3;
    let v3 = |v: Vec3| json!([r4(v.x), r4(v.y), r4(v.z)]);
    let passed = lymph::passed(parts, her);
    println!("nodes on {} points of the lymph vessels", passed.values().flatten().map(|v| v.len()).sum::<usize>());
    for p in parts.iter().enumerate().filter(|(i, p)| p.sys == sys("lymph") && p.name.contains("ode") && !p.tri.is_empty() && !passed.contains_key(i)).map(|x| x.1) {
        println!("  no vessel through {} {}", p.name, p.side);
    }
    let ps: Vec<Value> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let g = *gi.entry(p.path.clone()).or_insert_with(|| {
                groups.push(p.path.clone());
                groups.len() - 1
            });
            let (mut l, mut h) = (Vec3::MAX, Vec3::MIN);
            for v in p.pos.iter().chain(p.lines.iter().flatten().map(|q| &q.p)) {
                l = l.min(*v);
                h = h.max(*v);
            }
            let mut o = json!({"n": p.name, "s": SYS[p.sys], "m": p.mat, "g": g, "c": v3((l + h) * 0.5), "h": v3((h - l) * 0.5)});
            if !p.side.is_empty() {
                o["d"] = json!(p.side);
            }
            if p.mirrored {
                o["x"] = json!(mirror_id[i]);
            }
            if !p.tri.is_empty() {
                o["r"] = json!(corners[i]);
                o["v"] = json!(p.view.map(r3));
            }
            if !p.piece.is_empty() {
                o["z"] = json!(p.piece);
            }
            if p.sex > 0 {
                o["w"] = json!(p.sex);
            }
            if !p.lines.is_empty() {
                o["f"] = json!(if flow::flows(p) || p.name == flow::TWIG { flow::group(p) as i32 } else { -1 });
            }
            if threads::holds(p) {
                o["t"] = json!(1);
            }
            if let Some([own, other]) = passed.get(&i) {
                o["y"] = if other.is_empty() { json!([own]) } else { json!([own, other]) };
            }
            if p.cover > 0.0 {
                o["k"] = json!(r3(p.cover));
            }
            if !p.veil.is_empty() {
                o["j"] = json!(p.veil);
            }
            if let Some((cover, view)) = p.whole {
                o["a"] = json!([r3(cover), view.map(r3)]);
            }
            if !p.over.is_empty() {
                o["o"] = json!(p.over.iter().map(|x| json!([x.0, r3(x.1)])).collect::<Vec<_>>());
            }
            if let Some(r) = &p.run {
                o["u"] = json!(r.pins.iter().map(|(c, s)| json!([r4(c.x), r4(c.y), r4(c.z), s.j, s.w.map(r3)])).collect::<Vec<_>>());
                o["uf"] = json!(r.on.iter().map(|x| r4(*x)).collect::<Vec<_>>());
                o["ub"] = json!(r.broad.iter().map(|x| r4(*x)).collect::<Vec<_>>());
                o["us"] = json!(r.stops.iter().map(|(c, g, w)| json!([r4(c.x), r4(c.y), r4(c.z), r3(*g), r3(w.x), r3(w.y), r3(w.z)])).collect::<Vec<_>>());
                if let Some(v) = r.round {
                    o["uw"] = json!({ "pin": v.pin, "on": v.on, "o": v.o.to_array().map(r4), "axes": v.axes.to_array().map(r4), "r": r4(v.r), "shut": v.shut.to_array().map(r4), "clear": r4(v.clear) });
                }
                if let Some((col, all)) = r.sheet {
                    o["ug"] = json!([col, all]);
                }
                if let Some(t) = r.onto {
                    o["uo"] = json!(t.0);
                }
            }
            if p.sys == sys("patch") {
                o["p"] = json!(p.patch);
                o["b"] = json!(p.bone);
            }
            if p.mat == mat::MUSCLE && !p.centre.is_empty() {
                o["e"] = json!(p.ends);
                o["l"] = json!(r4(p.length));
                o["qg"] = json!(p.flesh.map(|x| (x as f64 * 1e2).round() / 1e2));
                o["q"] = json!(p.centre.iter().map(|(c, s)| json!([r4(c.x), r4(c.y), r4(c.z), s.j, s.w.map(r3)])).collect::<Vec<_>>());
            }
            o
        })
        .collect();
    // The shoulder blade slides on the ribs with the two ends of its inner edge
    let blade = &parts.iter().find(|p| p.name == "Scapula").unwrap().pos;
    let far = |d: Vec3| blade.iter().copied().max_by(|a, b| a.dot(d).total_cmp(&b.dot(d))).unwrap();
    let edge = [far(Vec3::new(-1.0, 1.0, 0.0)), far(-Vec3::Y)];
    let glides: Vec<Value> = [("l", 1.0), ("r", -1.0)]
        .iter()
        .map(|(s, m)| json!({ "j": rg.idx[&format!("scapula.{s}")], "on": rg.idx["T6"], "o": CHEST.1.to_array().map(r4), "axes": CHEST.0.to_array().map(r4), "p": edge.map(|p| (p * Vec3::new(*m, 1.0, 1.0)).to_array().map(r4)) }))
        .collect();
    let shape = her.map(|w| {
        let (raw, mut o) = w.pack(parts);
        let z = gz(&raw);
        let file = stamped("shape", &z);
        std::fs::write(format!("{out}/{file}"), &z).unwrap();
        println!("fields {} kB", z.len() / 1000);
        (o["file"], o["bytes"]) = (json!(file), json!(z.len()));
        o
    });
    let m = json!({
        "shape": shape, "glides": glides, "lo": lo.to_array(), "hi": hi.to_array(), "count": nl + mirror_id.iter().filter(|x| **x >= 0).count(), "systems": man_sys, "parts": ps, "groups": groups,
        "joints": rg.joints, "dofs": rg.dofs,
        "lines": {"file": lines_file, "points": a.len(), "sizes": enc.iter().map(|e| e.len()).collect::<Vec<_>>(), "list": lines, "tauMax": tmax, "rMax": rmax},
        "lodError": LOD_ERR,
    });
    let s = serde_json::to_vec(&m).unwrap();
    std::fs::write(format!("{out}/atlas.json"), &s).unwrap();
    println!("manifest {} kB ({} gz) | packs kB by level fine..coarse {:?}", s.len() / 1000, gz(&s).len() / 1000, total.map(|t| t / 1000));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A coarse ball becomes round, and what lay on it lies on it again
    #[test]
    fn rounds() {
        let (nu, nv) = (12u32, 8u32);
        let mut p = Part::default();
        for j in 0..=nv {
            for i in 0..if j % nv == 0 { 1 } else { nu } {
                let (a, b) = (i as f32 / nu as f32 * std::f32::consts::TAU, j as f32 / nv as f32 * std::f32::consts::PI);
                p.pos.push(Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin()) * 0.01);
            }
        }
        let at = |i: u32, j: u32| if j == 0 { 0 } else if j == nv { 1 + (nv - 1) * nu } else { 1 + (j - 1) * nu + i % nu };
        for j in 0..nv {
            for i in 0..nu {
                let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                if j > 0 {
                    p.tri.push([q[0], q[1], q[2]]);
                }
                if j < nv - 1 {
                    p.tri.push([q[0], q[2], q[3]]);
                }
            }
        }
        p.nrm = p.pos.iter().map(|q| q.normalize()).collect();
        p.mask = vec![0.0; p.pos.len()];
        let mut top = p.clone();
        top.tri.retain(|t| t.iter().all(|&i| p.pos[i as usize].y > 0.003));
        // How far a face lies below the ball, at worst
        let low = |p: &Part| p.tri.iter().map(|t| 0.01 - (t.iter().map(|&i| p.pos[i as usize]).sum::<Vec3>() / 3.0).length()).fold(0.0, f32::max);
        let before = low(&p);
        round(&mut p);
        assert!(before > 0.0004 && low(&p) < 0.00012, "{before} {}", low(&p));
        let mut edges: HashMap<[u32; 2], i32> = HashMap::default();
        p.tri.iter().for_each(|t| (0..3).for_each(|k| *edges.entry([t[k], t[(k + 1) % 3]]).or_default() += 1));
        assert!(edges.iter().all(|(e, n)| *n == 1 && edges.contains_key(&[e[1], e[0]])), "an open edge");

        // Looking inwards, as some do at first
        top.tri.iter_mut().for_each(|t| t.swap(0, 1));
        settle(&mut top, &Ground::new(&p, 1.0), true);
        let high = |t: &[u32; 3]| (t.iter().map(|&i| top.pos[i as usize]).sum::<Vec3>() / 3.0).length() - 0.01;
        assert!(top.tri.iter().all(|t| (0.0001..0.00025).contains(&high(t))), "not on it");
    }
}
