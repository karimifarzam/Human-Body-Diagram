//! The skin as one surface. Its regions arrive one by one, but they have to move as one piece, and to stay
//! smooth where the skin folds onto itself.
use crate::steady::HashMap;
use crate::{
    Part, Skin,
    bvh::Bvh,
    classify, fascia, few, flow, geom,
    rig::Rig,
    woman::{Key, key},
};
use glam::{DVec3, Quat, Vec2, Vec3};
use rayon::prelude::*;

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
    /// the way over the skin from the crease of the armpit, how far each place turns when the arm is raised, and about where
    pub far: Vec<f32>,
    by: Vec<Quat>,
    pivot: Vec3,
    /// room under the skin when the fold is open, up to a hand's breadth
    pub wide: Vec<f32>,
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
        Cover { of, nrm, from, skin: vec![], adj, pos, tri, far: vec![], by: vec![], pivot: Vec3::ZERO, wide: vec![] }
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
        self.unfold(parts, &w, rg, "humerus.l", 2..=8, Quat::from_rotation_z(1.4), &["Anterior region of arm", "Posterior region of arm", "Medial bicipital groove"], &["Lateral region of thorax"], (0.013, 0.040));
        self.mend(Vec3::new(0.122, 0.958, 0.069), 0.024);
        self.width();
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
        self.pivot = c;
        let mut side = vec![0u8; self.pos.len()];
        for (t, &f) in self.tri.iter().zip(&self.from) {
            let name = parts[self.of[f as usize].0].name.as_str();
            t.iter().for_each(|&v| side[v as usize] |= limb.contains(&name) as u8 | (trunk.contains(&name) as u8) << 1);
        }
        let seam: Vec<u32> = (0..self.pos.len()).filter(|&v| side[v] == 3).map(|v| v as u32).collect();
        assert!(!seam.is_empty(), "no fold at {joint}");
        let far = geom::dijkstra(&self.pos, &self.adj, &seam);
        self.far = far.clone();
        let much: Vec<f32> = far.iter().map(|d| fascia::step(reach.1, reach.0, *d)).collect();
        // Turned the way the shader blends the turns of the bones
        let by: Vec<Quat> = w
            .iter()
            .map(|w| {
                let s: f32 = w.iter().filter(|x| zones.contains(&classify::zone(&rg.joints[x.0].name).1)).map(|x| x.1).sum();
                (Quat::IDENTITY * (1.0 - s) + turn * s).normalize()
            })
            .collect();
        self.by = by.clone();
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

    /// The source has a small dent over the point of the hip bone, shaped like a V. The skin within `reach` of it is
    /// made anew, as the surface that bends least from its surroundings on one side to those on the other.
    fn mend(&mut self, at: Vec3, reach: f32) {
        let n = self.pos.len();
        let free: Vec<usize> = (0..n).filter(|&i| self.pos[i].distance(at) < reach).collect();
        assert!(!free.is_empty(), "no skin at {at}");
        let mut rows: Vec<usize> = free.iter().flat_map(|&i| self.adj.of(i).iter().map(|&j| j as usize).chain([i])).collect();
        rows.sort_unstable();
        rows.dedup();
        // How far each corner is from the middle of its neighbours, and what that pulls at
        let bend = |x: &[DVec3], y: &mut [DVec3]| rows.iter().for_each(|&i| y[i] = self.adj.of(i).iter().map(|&j| x[j as usize]).sum::<DVec3>() / self.adj.of(i).len() as f64 - x[i]);
        let pull = |y: &[DVec3]| free.iter().map(|&i| self.adj.of(i).iter().map(|&j| y[j as usize] / self.adj.of(j as usize).len() as f64).sum::<DVec3>() - y[i]).collect::<Vec<_>>();
        let dot = |a: &[DVec3], b: &[DVec3]| a.iter().zip(b).map(|(a, b)| a.dot(*b)).sum::<f64>();
        // Conjugate gradients
        let mut x: Vec<DVec3> = self.pos.iter().map(|p| p.as_dvec3()).collect();
        let (mut y, mut step) = (vec![DVec3::ZERO; n], vec![DVec3::ZERO; n]);
        bend(&x, &mut y);
        let mut left: Vec<DVec3> = pull(&y).into_iter().map(|v| -v).collect();
        let mut way = left.clone();
        let first = dot(&left, &left);
        let mut now = first;
        for _ in 0..5000 {
            if now < first * 1e-18 {
                break;
            }
            free.iter().zip(&way).for_each(|(&i, d)| step[i] = *d);
            bend(&step, &mut y);
            let q = pull(&y);
            let k = now / dot(&way, &q);
            free.iter().zip(&way).for_each(|(&i, d)| x[i] += *d * k);
            left.iter_mut().zip(&q).for_each(|(r, q)| *r -= *q * k);
            let next = dot(&left, &left);
            way.iter_mut().zip(&left).for_each(|(d, r)| *d = *r + *d * (next / now));
            now = next;
        }
        let most = free.iter().map(|&i| x[i].as_vec3().distance(self.pos[i])).fold(0.0, f32::max);
        free.iter().for_each(|&i| self.pos[i] = x[i].as_vec3());
        let nrm = geom::normals(&self.pos, &self.tri);
        rows.iter().for_each(|&i| self.nrm[i] = nrm[i]);
        println!("  dent at the hip bone: {} corners moved by up to {:.1} mm", free.len(), most * 1e3);
    }

    /// How much room there is under the skin when that fold is open, where it is little: the fold behind the
    /// armpit then has skin on both sides and next to nothing in between
    fn width(&mut self) {
        let open: Vec<Vec3> = self.pos.iter().zip(&self.by).map(|(p, q)| *q * (*p - self.pivot)).collect();
        let near: Vec<&[u32; 3]> = self.tri.iter().filter(|t| self.far[t[0] as usize] < 0.16).collect();
        let skin = Bvh::new(near.iter().map(|t| t.map(|v| open[v as usize].into())).collect());
        let mut wide: Vec<f32> = (0..open.len())
            .into_par_iter()
            .map(|i| {
                if self.far[i] > 0.12 {
                    return 0.1;
                }
                let n = self.by[i] * self.nrm[i];
                // straight down and a little to all sides
                let (u, v) = n.any_orthonormal_pair();
                [Vec3::ZERO, u, -u, v, -v]
                    .iter()
                    .map(|s| {
                        let d = (-n + *s * 0.45).normalize();
                        skin.nearest((open[i] + d * 0.0005).into(), d.into(), 0.1).map_or(0.1, |h| h.t)
                    })
                    .fold(0.1, f32::min)
            })
            .collect();
        geom::smooth(&mut wide, &self.adj, 2);
        self.wide = wide;
    }

    /// A surface that lies under the skin corner by corner, smoothed along that fold as it is with the arm raised.
    /// It stays `least` below the skin, and does not come through on the other side.
    pub fn ease(&self, v: &mut [Vec3], least: &[f32]) {
        let mut open: Vec<Vec3> = v.iter().zip(&self.by).map(|(p, q)| *q * (*p - self.pivot)).collect();
        let much: Vec<f32> = self.far.iter().map(|d| fascia::step(0.055, 0.020, *d)).collect();
        let at: Vec<usize> = (0..v.len()).filter(|&i| much[i] > 0.0 || self.wide[i] < 0.03).collect();
        for _ in 0..30 {
            let next: Vec<Vec3> = at
                .iter()
                .map(|&i| {
                    let nb = self.adj.of(i);
                    let m = nb.iter().map(|&j| open[j as usize]).sum::<Vec3>() / nb.len().max(1) as f32;
                    let (top, n) = (self.by[i] * (self.pos[i] - self.pivot), self.by[i] * self.nrm[i]);
                    let q = open[i].lerp(m, 0.6 * much[i]);
                    let most = 0.3 * self.wide[i];
                    let deep = -(q - top).dot(n);
                    q + n * (deep - deep.max(least[i]).min(most))
                })
                .collect();
            at.iter().zip(next).for_each(|(&i, p)| open[i] = p);
        }
        at.iter().for_each(|&i| v[i] = self.by[i].inverse() * open[i] + self.pivot);
    }

    /// Along that fold the fascia opens the way the skin does, or it would hang between arm and chest in shreds.
    /// So there it is made anew: the skin let down to where the fascia lies, with the looks the fascia has there.
    pub fn lend(&self, parts: &mut [Part]) {
        const OUT: f32 = 0.055;
        // The fascia as it is, near the fold
        let mut old: Vec<(u32, [u32; 3])> = vec![];
        for (i, p) in parts.iter().enumerate().filter(|(_, p)| crate::SYS[p.sys] == "fascia") {
            old.extend(p.tri.iter().map(|t| (i as u32, *t)));
        }
        let near: Vec<usize> = (0..self.tri.len()).filter(|&t| self.tri[t].iter().any(|&v| self.far[v as usize] < OUT + 0.04)).collect();
        let skin = Bvh::new(near.iter().map(|&t| self.tri[t].map(|v| self.pos[v as usize].into())).collect());
        old.retain(|(i, t)| skin.bound(parts[*i as usize].pos[t[0] as usize].into()) < 0.03);
        let sheet = Bvh::new(old.iter().map(|(i, t)| t.map(|v| parts[*i as usize].pos[v as usize].into())).collect());

        // Where a place of the fascia lies on the way over the skin from the crease. On the other side of the fold it does not count.
        let far = |p: Vec3, n: Vec3| -> Option<(usize, f32)> {
            let face = |t: u32| self.tri[near[t as usize]].iter().map(|&v| self.nrm[v as usize]).sum::<Vec3>() / 3.0;
            let h = [0.0, 0.003, 0.007, 0.012].iter().filter_map(|d| skin.closest((p + n * *d).into(), 0.03).map(|h| (h.0 + d, h.2))).filter(|h| face(h.1).dot(n) > 0.4).min_by(|a, b| a.0.total_cmp(&b.0))?;
            let t = near[h.1 as usize];
            Some((t, self.tri[t].iter().map(|&v| self.far[v as usize]).sum::<f32>() / 3.0))
        };

        // ---- What the fascia is like below each corner of the skin ----
        #[derive(Clone, Copy)]
        struct Look {
            part: u32,
            uv: Vec2,
            /// how deep it lies, and its two looks
            v: [f32; 3],
            /// the place on it that is closest
            at: Option<Vec3>,
        }
        let mut look: Vec<Option<Look>> = (0..self.pos.len())
            .into_par_iter()
            .map(|v| {
                if self.far[v] > OUT + 0.02 {
                    return None;
                }
                let (q, n) = (self.pos[v], self.nrm[v]);
                [0.0, 0.002, 0.005, 0.009].iter().filter_map(|d| sheet.closest((q - n * *d).into(), 0.02)).find_map(|h| {
                    let (i, t) = old[h.2 as usize];
                    let (p, t, at) = (&parts[i as usize], t.map(|k| k as usize), Vec3::from(h.1));
                    if (p.nrm[t[0]] + p.nrm[t[1]] + p.nrm[t[2]]).dot(n) < 1.5 {
                        return None;
                    }
                    let w = t.map(|k| 1.0 / (p.pos[k].distance(at) + 1e-5));
                    let s = w.iter().sum::<f32>();
                    let mix = |f: &dyn Fn(usize) -> f32| (0..3).map(|k| f(t[k]) * w[k]).sum::<f32>() / s;
                    Some(Look { part: i, uv: Vec2::new(mix(&|k| p.uv[k].x), mix(&|k| p.uv[k].y)), v: [q.distance(at), mix(&|k| p.mask[k]), mix(&|k| p.dense[k])], at: Some(at) })
                })
            })
            .collect();
        // Down in the crease, where there is none, it goes on from beside it
        let open: Vec<Vec3> = self.pos.iter().zip(&self.by).map(|(p, q)| *q * (*p - self.pivot)).collect();
        loop {
            let new: Vec<(usize, Look)> = (0..look.len())
                .filter(|&v| look[v].is_none() && self.far[v] < OUT + 0.02)
                .filter_map(|v| {
                    let j = self.adj.of(v).iter().map(|&j| j as usize).find(|&j| look[j].is_some())?;
                    let l = look[j].unwrap();
                    let d = open[v] - open[j];
                    Some((v, Look { uv: l.uv + Vec2::new((d.y - 0.4 * d.z) / 0.045, (d.x + 0.3 * d.y) / 0.18), at: None, ..l }))
                })
                .collect();
            if new.is_empty() {
                break;
            }
            new.into_iter().for_each(|(v, l)| look[v] = Some(l));
        }
        for c in 0..3 {
            let mut x: Vec<f32> = look.iter().map(|l| l.map_or(0.0, |l| l.v[c])).collect();
            for _ in 0..10 {
                let was = x.clone();
                (0..x.len()).filter(|&v| look[v].is_some()).for_each(|v| {
                    let nb: Vec<f32> = self.adj.of(v).iter().filter(|&&j| look[j as usize].is_some()).map(|&j| was[j as usize]).collect();
                    // At its edge it has to meet the sheet as that is
                    let much = 0.5 * fascia::step(OUT - 0.002, OUT - 0.022, self.far[v]);
                    x[v] = (1.0 - much) * was[v] + much * nb.iter().sum::<f32>() / nb.len().max(1) as f32;
                });
            }
            look.iter_mut().zip(x).for_each(|(l, x)| l.iter_mut().for_each(|l| l.v[c] = x));
        }

        // ---- In with the new ----
        let place = |v: usize| {
            let l = look[v].unwrap();
            let q = self.pos[v] - self.nrm[v] * (l.v[0] + 0.0002).min(0.42 * self.wide[v]);
            // Its edge lies on the sheet itself
            l.at.map_or(q, |at| q.lerp(at - self.nrm[v] * 0.0002, fascia::step(OUT - 0.024, OUT - 0.006, self.far[v])))
        };
        let new: Vec<&[u32; 3]> = self.tri.iter().filter(|t| t.iter().all(|&v| self.far[v as usize] < OUT && look[v as usize].is_some())).collect();
        let strip = Bvh::new(new.iter().map(|t| t.map(|v| place(v as usize).into())).collect());
        // Its outermost row of faces lies double with the old
        let mut edge: HashMap<(u32, u32), i32> = HashMap::default();
        for t in &new {
            (0..3).for_each(|k| *edge.entry((t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))).or_default() += 1);
        }
        let rim: crate::steady::HashSet<u32> = edge.iter().filter(|e| *e.1 == 1).flat_map(|e| [e.0.0, e.0.1]).collect();
        // ---- and out with the old, where the new covers it or it would tear ----
        let mut gone = 0;
        for p in parts.iter_mut().filter(|p| crate::SYS[p.sys] == "fascia") {
            let at: Vec<Option<(usize, f32)>> = (0..p.pos.len()).into_par_iter().map(|i| if skin.bound(p.pos[i].into()) < 0.03 { far(p.pos[i], p.nrm[i]) } else { None }).collect();
            let (all, pos, nrm) = (p.tri.len(), &p.pos, &p.nrm);
            let covered = |i: usize| {
                strip.closest(pos[i].into(), 0.010).is_some_and(|h| {
                    let n = new[h.2 as usize].iter().map(|&v| self.nrm[v as usize]).sum::<Vec3>().normalize_or_zero();
                    let d = pos[i] - Vec3::from(h.1);
                    // over or under it, not beside its edge
                    n.dot(nrm[i]) > 0.3 && d.distance(n * d.dot(n)) < 0.0005 + 0.25 * d.length() && !new[h.2 as usize].iter().any(|v| rim.contains(v))
                })
            };
            // What faces no skin and lies between the folds, and what the opening fold draws out
            let deep = |i: usize| match at[i] {
                Some(a) => a.1 < OUT - 0.017,
                None => skin.closest(pos[i].into(), 0.02).is_some_and(|h| self.tri[near[h.2 as usize]].iter().all(|&v| self.far[v as usize] < OUT - 0.017)),
            };
            let out: Vec<u8> = (0..pos.len()).into_par_iter().map(|i| if skin.bound(pos[i].into()) > 0.03 { 0 } else { covered(i) as u8 | (deep(i) as u8) << 1 }).collect();
            p.tri.retain(|t| {
                let k = t.map(|i| out[i as usize]);
                !(k.iter().any(|k| k & 2 != 0) || k.iter().all(|k| k & 1 != 0))
            });
            gone += all - p.tri.len();
            // From there on outward it takes over its own movement bit by bit
            for i in 0..p.pos.len() {
                let Some((t, d)) = at[i] else { continue };
                let much = fascia::step(OUT + 0.035, OUT, d);
                if much > 0.0 {
                    let c = self.tri[t].map(|v| v as usize);
                    let w = c.map(|v| 1.0 / (self.pos[v].distance(p.pos[i]) + 1e-5));
                    let over = flow::blend(&flow::blend(&self.skin[c[0]], &self.skin[c[1]], w[1] / (w[0] + w[1])), &self.skin[c[2]], w[2] / (w[0] + w[1] + w[2]));
                    p.skin[i] = flow::blend(&p.skin[i], &over, much);
                }
            }
        }
        let mut to: HashMap<(u32, u32, i32), u32> = HashMap::default();
        for t in &new {
            let l = t.map(|v| look[v as usize].unwrap());
            let p = &mut parts[l[0].part as usize];
            let q: [u32; 3] = std::array::from_fn(|k| {
                // Across the seam of the texture its coordinate jumps by whole steps
                let turn = if l[k].part == l[0].part { (l[0].uv.x - l[k].uv.x).round() as i32 } else { 0 };
                *to.entry((t[k], l[0].part, turn)).or_insert_with(|| {
                    let v = t[k] as usize;
                    // of a neighbour the place in the texture says nothing here
                    let uv = if l[k].part == l[0].part { l[k].uv } else { l[0].uv };
                    p.pos.push(place(v));
                    p.nrm.push(self.nrm[v]);
                    p.uv.push((uv + Vec2::new(turn as f32, 0.0)).max(Vec2::ZERO));
                    p.mask.push(l[k].v[1]);
                    p.dense.push(l[k].v[2]);
                    p.skin.push(self.skin[v]);
                    p.pos.len() as u32 - 1
                })
            });
            p.tri.push(q);
        }
        // Where the old sheet lies deeper beside the edge, a skirt closes the step
        let mut down: HashMap<(u32, u32), u32> = HashMap::default();
        for t in &new {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if edge[&(a.min(b), a.max(b))] != 1 {
                    continue;
                }
                let part = look[t[0] as usize].unwrap().part;
                let p = &mut parts[part as usize];
                let Some((ia, ib)) = [a, b].map(|v| (-3..=3).find_map(|turn| to.get(&(v, part, turn)).copied())).into_iter().collect::<Option<Vec<u32>>>().map(|v| (v[0], v[1])) else { continue };
                let [ja, jb] = [(a, ia), (b, ib)].map(|(v, i)| {
                    *down.entry((v, part)).or_insert_with(|| {
                        let i = i as usize;
                        p.pos.push(p.pos[i] - self.nrm[v as usize] * 0.007);
                        p.nrm.push(p.nrm[i]);
                        p.uv.push(p.uv[i]);
                        p.mask.push(p.mask[i]);
                        p.dense.push(p.dense[i]);
                        p.skin.push(p.skin[i]);
                        p.pos.len() as u32 - 1
                    })
                });
                p.tri.push([ib, ia, ja]);
                p.tri.push([ib, ja, jb]);
            }
        }
        println!("  fold: {gone} triangles of the fascia made anew as {}", new.len());
    }
}
