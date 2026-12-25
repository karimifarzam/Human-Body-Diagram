//! The skin as one surface. Its regions arrive one by one, but they have to move as one piece, and to stay
//! smooth where the skin folds onto itself.
use crate::{Part, Skin, fascia, few, geom, rig::Rig, classify, woman::{Key, key}};
use glam::{Quat, Vec3};
use std::collections::HashMap;

pub struct Cover {
    /// the parts it is made of, and for each of their corners the one of the whole
    pub of: Vec<(usize, Vec<u32>)>,
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub tri: Vec<[u32; 3]>,
    /// which of these parts each triangle belongs to
    pub from: Vec<u32>,
    pub skin: Vec<Skin>,
    pub adj: geom::Adj,
}

/// Skin that has none of the skin's own layers below it
pub fn bare(name: &str) -> bool {
    ["Hairs", "lashes"].iter().any(|w| name.contains(w))
}

impl Cover {
    pub fn new(parts: &[Part], s: usize) -> Cover {
        let ids = (0..parts.len()).filter(|&i| parts[i].sys == s && !parts[i].skin.is_empty() && !bare(&parts[i].name));
        let (mut id, mut pos, mut sum, mut tri, mut from): (HashMap<Key, u32>, Vec<Vec3>, Vec<Vec3>, Vec<[u32; 3]>, Vec<u32>) = Default::default();
        let mut of = vec![];
        for (n, i) in ids.enumerate() {
            let p = &parts[i];
            let own: Vec<u32> = p
                .pos
                .iter()
                .map(|q| {
                    *id.entry(key(*q)).or_insert_with(|| {
                        pos.push(*q);
                        sum.push(Vec3::ZERO);
                        pos.len() as u32 - 1
                    })
                })
                .collect();
            own.iter().zip(&p.nrm).for_each(|(&v, n)| sum[v as usize] += *n);
            tri.extend(p.tri.iter().map(|t| t.map(|v| own[v as usize])));
            from.resize(tri.len(), n as u32);
            of.push((i, own));
        }
        let nrm = sum.iter().map(|n| n.normalize_or(Vec3::Y)).collect();
        let adj = geom::Adj::new(pos.len(), &tri);
        Cover { of, nrm, from, skin: vec![], adj, pos, tri }
    }

    /// Give all regions one common hold on the bones, and smooth the folds of armpit and buttock
    pub fn settle(&mut self, parts: &mut [Part], rg: &Rig) {
        let n = self.pos.len();
        let (mut w, mut k): (Vec<Vec<(usize, f32)>>, Vec<f32>) = (vec![vec![]; n], vec![0.0; n]);
        for (i, own) in &self.of {
            for (s, &v) in parts[*i].skin.iter().zip(own) {
                k[v as usize] += 1.0;
                for (&j, x) in s.j.iter().zip(s.w).filter(|x| x.1 > 0.0) {
                    match w[v as usize].iter_mut().find(|q| q.0 == j as usize) {
                        Some(q) => q.1 += x,
                        None => w[v as usize].push((j as usize, x)),
                    }
                }
            }
        }
        w.iter_mut().zip(&k).for_each(|(w, n)| w.iter_mut().for_each(|x| x.1 /= n));
        // Between the legs the skin belongs to the pelvis, and on the midline to neither side
        let mut still: Vec<bool> = self.pos.iter().map(|p| p.x == 0.0).collect();
        for (t, &f) in self.tri.iter().zip(&self.from) {
            if ["Urogenital region", "Anal region"].contains(&parts[self.of[f as usize].0].name.as_str()) {
                for &v in t {
                    still[v as usize] = true;
                    w[v as usize] = vec![(rg.idx["pelvis"], 1.0)];
                }
            }
        }
        let w: Vec<_> = self.pos.iter().zip(w).map(|(p, w)| fascia::centred(*p, w, rg)).collect();
        let big: Vec<f32> = self.pos.iter().map(|p| fascia::near_big_joint(*p, rg)).collect();
        let rate = |a: f32, b: f32| big.iter().zip(&still).map(|(x, s)| if *s { 0.0 } else { a + b * x }).collect::<Vec<_>>();
        let w = fascia::spread(&self.adj, w, &rate(0.25, 0.55), 5);
        let w = fascia::spread(&self.adj, w, &rate(0.0, 0.8), 30);
        // The way from the perineum to the thigh is short, so there it takes more
        let near: Vec<u32> = (0..n as u32).filter(|&v| still[v as usize] && self.pos[v as usize].y < 0.90 && self.pos[v as usize].y > 0.70).collect();
        let far = geom::dijkstra(&self.pos, &self.adj, &near);
        let w = fascia::spread(&self.adj, w, &far.iter().zip(&still).map(|(d, s)| if *s { 0.0 } else { 0.8 * fascia::step(0.085, 0.045, *d) }).collect::<Vec<_>>(), 160);
        // The arm raised to the side
        self.unfold(parts, &w, rg, "humerus.l", 2..=8, Quat::from_rotation_z(1.4), &["Anterior region of arm", "Posterior region of arm", "Medial bicipital groove"], &["Lateral region of thorax", "Axillary region"], (0.013, 0.040));
        self.skin = w.into_iter().map(|w| few(w, rg)).collect();
        for (i, own) in &self.of {
            let p = &mut parts[*i];
            p.skin = own.iter().map(|&v| self.skin[v as usize]).collect();
            p.pos = own.iter().map(|&v| self.pos[v as usize]).collect();
            p.nrm = own.iter().map(|&v| self.nrm[v as usize]).collect();
        }
    }

    /// Where skin lies on skin, the crease between the two is ragged, which shows as soon as a joint opens
    /// it. So it is opened here, smoothed, and folded back.
    fn unfold(&mut self, parts: &[Part], w: &[Vec<(usize, f32)>], rg: &Rig, joint: &str, zones: std::ops::RangeInclusive<i32>, turn: Quat, limb: &[&str], trunk: &[&str], reach: (f32, f32)) {
        let c = Vec3::from(rg.joints[rg.idx[joint]].pivot);
        let mut side = vec![0u8; self.pos.len()];
        for (t, &f) in self.tri.iter().zip(&self.from) {
            let name = parts[self.of[f as usize].0].name.as_str();
            t.iter().for_each(|&v| side[v as usize] |= limb.contains(&name) as u8 | (trunk.contains(&name) as u8) << 1);
        }
        let seam: Vec<u32> = (0..self.pos.len()).filter(|&v| side[v] == 3).map(|v| v as u32).collect();
        assert!(!seam.is_empty(), "no fold at {joint}");
        let far = geom::dijkstra(&self.pos, &self.adj, &seam);
        let much: Vec<f32> = far.iter().map(|d| fascia::step(reach.1, reach.0, *d)).collect();
        // Turned the way the shader blends the turns of the bones
        let by: Vec<Quat> = w
            .iter()
            .map(|w| {
                let s: f32 = w.iter().filter(|x| zones.contains(&classify::zone(&rg.joints[x.0].name).1)).map(|x| x.1).sum();
                (Quat::IDENTITY * (1.0 - s) + turn * s).normalize()
            })
            .collect();
        let mut open: Vec<Vec3> = self.pos.iter().zip(&by).map(|(p, q)| *q * (*p - c)).collect();
        let at: Vec<usize> = (0..open.len()).filter(|&i| much[i] > 0.0).collect();
        for _ in 0..40 {
            let next: Vec<Vec3> = at
                .iter()
                .map(|&i| {
                    let nb = self.adj.of(i);
                    let m = nb.iter().map(|&j| open[j as usize]).sum::<Vec3>() / nb.len().max(1) as f32;
                    let q = open[i].lerp(m, 0.6 * much[i]);
                    // Folded again, both ends of the crease are in plain sight
                    let from = by[i] * (self.pos[i] - c);
                    from + (q - from).clamp_length_max(0.006)
                })
                .collect();
            at.iter().zip(next).for_each(|(&i, p)| open[i] = p);
        }
        let nrm = geom::normals(&open, &self.tri);
        let mut most = 0f32;
        for &i in &at {
            let p = by[i].inverse() * open[i] + c;
            most = most.max(p.distance(self.pos[i]));
            self.pos[i] = p;
            self.nrm[i] = self.nrm[i].lerp(by[i].inverse() * nrm[i], much[i].sqrt()).normalize_or(self.nrm[i]);
        }
        println!("  fold at {joint}: {} corners along it, {} smoothed by up to {:.1} mm", seam.len(), at.len(), most * 1e3);
    }
}
