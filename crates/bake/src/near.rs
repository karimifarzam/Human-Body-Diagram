//! Which vessels, nerves and organs lie within a centimetre of each structure, in him and in her. This is for the
//! command-line tool, which has the names and the lines but no surfaces to measure on.
use crate::steady::{HashMap, HashSet};
use crate::{Part, SYS, flow, woman::{HERS, HIS, Woman}};
use glam::{IVec3, Vec3};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How far away still counts, and how far apart the places on a surface are that it is measured between
const REACH: f32 = 0.010;
const GRAIN: f32 = 0.0015;
/// How many are kept
const MOST: usize = 24;
const FLIP: Vec3 = Vec3::new(-1.0, 1.0, 1.0);

/// What can be close to something
fn counts(p: &Part) -> bool {
    matches!(SYS[p.sys], "artery" | "vein" | "nerve" | "organ" | "heart") && p.name != flow::TWIG && !p.name.starts_with("Pleura") && !p.name.contains("omentum")
}

/// What it is asked for. Vessels and nerves have their lines in the tool already.
fn asked(p: &Part) -> bool {
    matches!(SYS[p.sys], "organ" | "heart" | "lymph" | "joint" | "bone" | "muscle" | "brain") && !p.pos.is_empty()
}

fn cell(p: Vec3, size: f32) -> IVec3 {
    (p / size).floor().as_ivec3()
}

/// Places all over a part as it lies in one of the bodies
fn places(p: &Part, w: Option<&Woman>, grain: f32) -> Vec<Vec3> {
    let mut seen = HashSet::default();
    let mut out: Vec<Vec3> = vec![];
    let mut put = |q: Vec3| {
        if seen.insert(cell(q, grain)) {
            out.push(q);
        }
    };
    (0..p.pos.len() as u32).for_each(|i| put(w.map_or(p.pos[i as usize], |w| w.place(p, i))));
    for l in &p.lines {
        let at: Vec<(Vec3, f32)> = l.iter().map(|q| (w.map_or(q.p, |w| w.thread(p, q)), q.r)).collect();
        for s in at.windows(2) {
            let ((a, ra), (b, rb)) = (s[0], s[1]);
            let (u, v) = (b - a).normalize_or(Vec3::Y).any_orthonormal_pair();
            let n = (a.distance(b) / grain).ceil().max(1.0) as usize;
            for k in 0..=n {
                let f = k as f32 / n as f32;
                let (c, r) = (a.lerp(b, f), ra + (rb - ra) * f);
                let round = (r * std::f32::consts::TAU / grain).ceil().max(3.0) as usize;
                for j in 0..round {
                    let t = j as f32 / round as f32 * std::f32::consts::TAU;
                    put(c + (u * t.cos() + v * t.sin()) * r);
                }
            }
        }
    }
    out
}

/// For him and for her: what is asked for, and then what is near to it with the distance in millimetres. The right
/// one of a pair has an entry of its own, under the number of the mirror image, where it differs from the left.
pub fn list(parts: &[Part], mirror: &[i32], her: Option<&Woman>) -> Value {
    let mut out = vec![];
    for w in [None].into_iter().chain(her.map(Some)) {
        let here = |p: &Part| p.sex != if w.is_some() { HIS } else { HERS };
        let mut grid: HashMap<IVec3, Vec<(Vec3, u32)>> = HashMap::default();
        let found: Vec<(usize, Vec<Vec3>)> = parts.par_iter().enumerate().filter(|(_, p)| here(p) && counts(p)).map(|(i, p)| (i, places(p, w, GRAIN))).collect();
        for (i, at) in &found {
            for q in at {
                grid.entry(cell(*q, REACH)).or_default().push((*q, *i as u32));
                if parts[*i].mirrored {
                    grid.entry(cell(*q * FLIP, REACH)).or_default().push((*q * FLIP, *i as u32));
                }
            }
        }
        let around = |me: usize, at: &[Vec3]| {
            // Bones and muscles are large, so for them only what lies against them says something
            let reach = if matches!(SYS[parts[me].sys], "bone" | "muscle") { 0.5 * REACH } else { REACH };
            let mut least: HashMap<u32, f32> = HashMap::default();
            for p in at {
                let c = cell(*p, REACH);
                for d in 0..27 {
                    for (q, i) in grid.get(&(c + IVec3::new(d % 3 - 1, d / 3 % 3 - 1, d / 9 - 1))).into_iter().flatten().filter(|x| x.1 as usize != me) {
                        let d = p.distance_squared(*q);
                        if d < reach * reach {
                            let l = least.entry(*i).or_insert(f32::MAX);
                            *l = l.min(d);
                        }
                    }
                }
            }
            let mut all: Vec<(u32, u32)> = least.into_iter().map(|(i, d)| (i, (d.sqrt() * 1e3 - 0.4).max(0.0).round() as u32)).collect();
            all.sort_by_key(|x| (x.1, x.0));
            all.truncate(MOST);
            all
        };
        let near: BTreeMap<i32, Vec<(u32, u32)>> = parts
            .par_iter()
            .enumerate()
            .filter(|(_, p)| here(p) && asked(p))
            .flat_map_iter(|(i, p)| {
                let at = places(p, w, if matches!(SYS[p.sys], "bone" | "muscle") { 2.0 * GRAIN } else { GRAIN });
                let left = around(i, &at);
                let right = p.mirrored.then(|| around(i, &at.iter().map(|q| *q * FLIP).collect::<Vec<_>>())).filter(|r| *r != left);
                let mut own = vec![(i as i32, left)];
                own.extend(right.map(|r| (mirror[i], r)));
                own
            })
            .filter(|x| !x.1.is_empty())
            .collect();
        println!("  near {}: {} structures with {} neighbours", if w.is_some() { "her" } else { "him" }, near.len(), near.values().map(|x| x.len()).sum::<usize>());
        out.push(json!(near.into_iter().map(|(i, x)| json!([i, x.into_iter().flat_map(|(q, mm)| [q, mm]).collect::<Vec<_>>()])).collect::<Vec<_>>()));
    }
    json!(out)
}
