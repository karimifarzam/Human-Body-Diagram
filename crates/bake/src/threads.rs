//! What runs in the fat: the vessels and nerves under the skin. The source has them dip under the fascia here
//! and there, and stop short of the surface. Here each comes up to where it is seen once the skin is off, over a
//! stretch of its way instead of point by point, and keeps hold of what it joins.
use crate::steady::HashMap;
use crate::{
    Part, SYS,
    bvh::Bvh,
    classify::sys,
    cover::Cover,
    fascia::{Sheet, step},
    fat::{Fat, by_skin},
    flow,
    lymph::Solid,
    rig::Rig,
    woman::Source,
};
use glam::{Vec3, Vec3A};
use rayon::prelude::*;

/// Whether a vessel or nerve runs in the fat for most of its way, so that it is seen once the skin is off.
/// Those of the parts between the legs, which have no fat around them, are left out.
pub fn holds(p: &Part) -> bool {
    let steps = || p.lines.iter().flat_map(|l| l.windows(2)).map(|w| (w[0].p.distance(w[1].p), w[0].cover.min(w[1].cover)));
    let (all, some) = steps().fold((0.0, 0.0), |(a, s), (d, c)| (a + d, s + d * step(0.4, 0.6, c)));
    some > 0.5 * all && !(p.name.contains("penis") || p.name.contains("pudendal"))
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

/// These lie right under the skin, however deep the source has them
const HIGH: [&str; 5] = ["Dorsal venous arch of foot", "Dorsal metatarsal veins", "Dorsal digital veins of foot", "Dorsal venous network of hand", "Dorsal digital veins of hand"];

/// Points on the way are no further apart than this
const STEP: f32 = 0.004;
/// How steeply a vessel climbs into the fat
const SLOPE: f32 = 0.7;
/// Deeper than this under the fascia it never belongs into the fat, and beyond the second nothing is asked at all
const DEEP: f32 = 0.016;
const FAR: f32 = 0.026;
/// Dips shorter than twice the first are bridged, and visits to the fat shorter than twice the second left out
const BRIDGE: f32 = 0.012;
const VISIT: f32 = 0.006;

/// One line of a vessel or nerve in short steps
struct Way {
    of: (usize, usize),
    pt: Vec<flow::Pt>,
    /// how far along it each point is
    at: Vec<f32>,
    /// how far each is moved, and how much it goes by the field for the skin
    shift: Vec<Vec3>,
    share: Vec<f32>,
    /// in a lymph node, and there it stays
    firm: Vec<bool>,
}

/// Where a point would lie in the fat, how much it goes by the field for the skin there, and how sure that is
struct Aim {
    to: Vec3,
    share: f32,
    much: f32,
    /// it is up there already
    high: bool,
}

struct Bed<'a> {
    fat: &'a Fat,
    cover: &'a Cover,
    sheet: &'a Sheet,
    /// small lumps that vessels lead to and that stay in place
    nodes: Solid,
}

impl Bed<'_> {
    /// `sure`: how certain it is by its name that it belongs into the fat, even where it lies under the fascia, and
    /// if not deeper than this
    fn aim(&self, p: Vec3, r: f32, sure: f32, deep: f32) -> Aim {
        let m = Vec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
        let q = p * m;
        let h = self.sheet.over(q);
        let none = Aim { to: p, share: 0.0, much: 0.0, high: false };
        if h < -FAR {
            return none;
        }
        let on = self.sheet.fine.near(q, 0.1).unwrap().at;
        let Some((_, at, t)) = self.fat.skin.closest(on.into(), 0.08) else { return none };
        let at = Vec3::from(at);
        // outside the skin, as around an ear
        if h > 0.0 {
            let near = self.fat.skin.closest(q.into(), 0.08).unwrap();
            if (q - Vec3::from(near.1)).dot(self.cover.nrm[self.cover.tri[near.2 as usize][0] as usize]) > 0.0 {
                return Aim { to: p, share: 1.0, much: 1.0, high: true };
            }
        }
        let room = on.distance(at).max(1e-4);
        let up = (at - on) / room;
        // Half of it looks out of the fat
        let top = self.fat.top.nearest((on + up * 1e-5).into(), up.into(), room + 0.0005).map_or_else(|| self.cover.tri[t as usize].iter().map(|&v| self.fat.high[v as usize]).sum::<f32>() / 3.0, |h| h.t);
        let want = top + 0.35 * r + 0.0001;
        if h > want {
            return Aim { to: p, share: by_skin(h / room), much: 1.0, high: true };
        }
        let calm = step(0.004, 0.016, self.nodes.bvh.distance(q.into(), 0.02));
        let much = if h < 0.0002 && sure == 0.0 || h < -deep { 0.0 } else { calm * step(0.10, 0.45, h / room).max(sure * step(-deep, 0.010 - deep, h)) };
        let to = on + up * want;
        Aim { to: to * m, share: by_skin((self.sheet.over(to) / room).max(0.0)), much, high: false }
    }

    fn way(&self, p: &Part, of: (usize, usize), ends: &Bvh, meets: &dyn Fn(&flow::Pt) -> bool, her: Option<&Source>) -> Way {
        let l = &p.lines[of.1];
        let mut pt: Vec<flow::Pt> = vec![];
        for (a, b) in l.iter().zip(&l[1..]) {
            let n = (a.p.distance(b.p) / STEP).ceil().max(1.0) as usize;
            pt.push(*a);
            pt.extend((1..n).map(|k| k as f32 / n as f32).map(|f| flow::Pt { p: a.p.lerp(b.p, f), r: a.r + (b.r - a.r) * f, skin: flow::blend(&a.skin, &b.skin, f), ..*a }));
        }
        pt.push(l[l.len() - 1]);
        let n = pt.len();
        if SYS[p.sys] == "lymph" && n > 2 {
            calm(&mut pt);
        }
        let mut at = vec![0.0; n];
        (1..n).for_each(|i| at[i] = at[i - 1] + pt[i].p.distance(pt[i - 1].p));
        // Where it joins a deep vessel it stays with that, unless it goes on in another one under the skin
        let mut far = vec![1f32; n];
        for e in [0, n - 1] {
            if ends.distance(pt[e].p.into(), 0.004) < 0.0035 + pt[e].r && !meets(&pt[e]) {
                (0..n).for_each(|i| far[i] = far[i].min(step(0.0, 0.025, (at[i] - at[e]).abs())));
            }
        }
        let run = RUNS.iter().find(|r| p.name.starts_with(r.0) && r.2 > r.1);
        let sure = |i: usize| run.map_or(0.0, |r| far[i] * step(r.1 - 0.02, r.1 + 0.01, pt[i].p.y) * step(r.2 + 0.02, r.2 - 0.02, pt[i].p.y));
        let deep = if HIGH.contains(&p.name.as_str()) { FAR } else { DEEP };
        let aim: Vec<Aim> = (0..n).map(|i| self.aim(pt[i].p, pt[i].r, sure(i), deep)).collect();
        let firm: Vec<bool> = pt.iter().map(|q| SYS[p.sys] == "lymph" && self.nodes.out(q.p) < 0.0004).collect();
        let mut way = Way { of, at, shift: vec![Vec3::ZERO; n], share: vec![0.0; n], firm, pt };
        if aim.iter().all(|a| a.much == 0.0) {
            return way;
        }
        let around = |v: &[f32], reach: f32, f: fn(f32, f32) -> f32| -> Vec<f32> {
            let near = |i: usize, j: &usize| (way.at[*j] - way.at[i]).abs() <= reach;
            (0..n).map(|i| (0..=i).rev().take_while(|j| near(i, j)).chain((i..n).take_while(|j| near(i, j))).map(|j| v[j]).reduce(f).unwrap()).collect()
        };
        let much: Vec<f32> = aim.iter().map(|a| a.much).collect();
        let much = around(&around(&much, BRIDGE, f32::max), BRIDGE, f32::min);
        let much = around(&around(&much, VISIT, f32::min), VISIT, f32::max);
        let much: Vec<f32> = (0..n).map(|i| if way.firm[i] { 0.0 } else if aim[i].high { 1.0 } else { much[i] }).collect();
        // It climbs at a slant, in her as well, where the two fields can lie far apart
        let slant = |v: &mut [f32], wide: &dyn Fn(usize) -> f32| {
            for i in 1..n {
                v[i] = v[i].min(v[i - 1] + SLOPE * (way.at[i] - way.at[i - 1]) / wide(i));
            }
            for i in (1..n).rev() {
                v[i - 1] = v[i - 1].min(v[i] + SLOPE * (way.at[i] - way.at[i - 1]) / wide(i));
            }
        };
        let full: Vec<f32> = aim.iter().zip(&way.pt).map(|(a, q)| a.to.distance(q.p)).collect();
        let mut rise: Vec<f32> = (0..n).map(|i| much[i] * full[i]).collect();
        slant(&mut rise, &|_| 1.0);
        let mut share: Vec<f32> = (0..n).map(|i| much[i] * aim[i].share).collect();
        slant(&mut share, &|i| her.map_or(0.004, |w| w.apart(way.pt[i].p).max(0.004)));
        let mut shift: Vec<Vec3> = (0..n).map(|i| (aim[i].to - way.pt[i].p) * (rise[i] / full[i].max(1e-6))).collect();
        for _ in 0..4 {
            let old = shift.clone();
            (1..n - 1).filter(|&i| !way.firm[i]).for_each(|i| shift[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.5));
        }
        // What is up all the way lies exactly on the surface again
        for i in 0..n {
            if !aim[i].high && much[i] > 0.98 && rise[i] > 0.98 * full[i] {
                let a = self.aim(way.pt[i].p + shift[i], way.pt[i].r, 1.0, DEEP);
                if a.share > 0.0 {
                    shift[i] = a.to - way.pt[i].p;
                }
            }
        }
        (way.shift, way.share) = (shift, share);
        way
    }
}

/// Lymph vessels were traced over the body in steps, which leaves small jags
fn calm(pt: &mut [flow::Pt]) {
    let was: Vec<Vec3> = pt.iter().map(|q| q.p).collect();
    let mut now = was.clone();
    for _ in 0..4 {
        let old = now.clone();
        for i in 1..now.len() - 1 {
            let q = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.5);
            now[i] = was[i] + (q - was[i]).clamp_length_max(0.0012);
        }
    }
    pt.iter_mut().zip(now).for_each(|(q, p)| q.p = p);
}

/// An end that runs past what it joins and turns back goes there straight
fn unhook(pt: &mut Vec<flow::Pt>) {
    for _ in 0..2 {
        while pt.len() > 3 {
            let n = pt.len();
            let (u, v) = (pt[n - 1].p - pt[n - 2].p, pt[n - 2].p - pt[n - 3].p);
            if u.length() > 0.006 || u.dot(v) > -0.15 * u.length() * v.length() {
                break;
            }
            pt.remove(n - 2);
        }
        pt.reverse();
    }
}

impl Way {
    /// Moves one end to where it should be, and what follows less and less
    fn pull(&mut self, e: usize, shift: Vec3, share: f32) {
        if self.firm[e] {
            return;
        }
        let (d, s) = (shift - self.shift[e], share - self.share[e]);
        let all = self.at[self.at.len() - 1];
        let reach = (d.length() / SLOPE * 1.5).max(0.016).min(all).max(1e-6);
        for i in (0..self.at.len()).filter(|&i| !self.firm[i]) {
            let f = 1.0 - step(0.0, reach, (self.at[i] - self.at[e]).abs());
            self.shift[i] += d * f;
            self.share[i] = (self.share[i] + s * f).clamp(0.0, 1.0);
        }
    }
}

/// An end of one way, and the place on another that it touches
struct Hold {
    way: usize,
    end: usize,
    on: usize,
    i: usize,
    f: f32,
    /// that is an end as well: they meet half way
    tip: bool,
}

fn holds_of(ways: &[Way], parts: &[Part]) -> Vec<Hold> {
    const H: f32 = 0.008;
    let cell = |s: usize, p: Vec3| (s, (p / H).floor().as_ivec3());
    let mut grid: HashMap<(usize, glam::IVec3), Vec<(usize, usize)>> = HashMap::default();
    for (w, way) in ways.iter().enumerate() {
        way.pt.iter().enumerate().for_each(|(i, q)| grid.entry(cell(parts[way.of.0].sys, q.p)).or_default().push((w, i)));
    }
    let ends: Vec<(usize, usize)> = ways.iter().enumerate().flat_map(|(w, way)| [(w, 0), (w, way.pt.len() - 1)]).collect();
    ends.par_iter()
        .filter_map(|&(w, e)| {
            let q = &ways[w].pt[e];
            let (s, c) = cell(parts[ways[w].of.0].sys, q.p);
            // Several lymph vessels may run into one place on another: they go with that one, not with each other
            let last = if SYS[s] == "lymph" { 0.01 } else { 0.0 };
            let mut best = (f32::MAX, None);
            for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        for &(o, i) in grid.get(&(s, c + glam::IVec3::new(x, y, z))).into_iter().flatten().filter(|n| n.0 != w) {
                            let way = &ways[o];
                            for i in [i.saturating_sub(1), i.min(way.pt.len() - 2)] {
                                let (a, b) = (&way.pt[i], &way.pt[i + 1]);
                                let f = ((q.p - a.p).dot(b.p - a.p) / a.p.distance_squared(b.p).max(1e-12)).clamp(0.0, 1.0);
                                let gap = a.p.lerp(b.p, f).distance(q.p) - (a.r + (b.r - a.r) * f).max(q.r);
                                let along = way.at[i] + (way.at[i + 1] - way.at[i]) * f;
                                let tip = along < 0.003 || way.at[way.at.len() - 1] - along < 0.003;
                                let rank = gap + if tip { last } else { 0.0 };
                                if gap < 0.0015 && rank < best.0 {
                                    best = (rank, Some(Hold { way: w, end: e, on: o, i, f, tip }));
                                }
                            }
                        }
                    }
                }
            }
            best.1
        })
        .collect()
}

/// Brings up what runs in the fat, in all parts at once
pub fn lay(parts: &mut [Part], fat: &Fat, cover: &Cover, sheet: &Sheet, rg: &Rig, her: Option<&Source>) {
    let nodes = parts.iter().filter(|p| p.sys == sys("lymph")).flat_map(|p| {
        let own = p.tri.iter().map(|t| t.map(|i| p.pos[i as usize]));
        let twin = p.tri.iter().filter(|_| p.mirrored).map(|t| [t[0], t[2], t[1]].map(|i| p.pos[i as usize] * Vec3::new(-1.0, 1.0, 1.0)));
        own.chain(twin)
    });
    let nodes = Solid::new(nodes.collect());
    let bed = Bed { fat, cover, sheet, nodes };
    // The vessels and nerves that do not come up into the fat, as thin strips: each joins its own kind
    let deep = ["artery", "vein", "nerve", "lymph"].map(|s| {
        let own = parts.iter().filter(|p| SYS[p.sys] == s && !RUNS.iter().any(|r| p.name.starts_with(r.0)));
        (sys(s), Bvh::new(own.flat_map(|p| p.lines.iter().flat_map(|l| l.windows(2).map(|w| [w[0].p, w[1].p, w[1].p + Vec3::splat(1e-5)].map(Vec3A::from)))).collect()))
    });
    let list: Vec<(usize, usize, usize)> = (0..parts.len()).filter_map(|i| Some((i, deep.iter().position(|d| d.0 == parts[i].sys)?))).flat_map(|(i, d)| (0..parts[i].lines.len()).map(move |l| (i, l, d))).filter(|&(i, l, _)| parts[i].lines[l].len() > 1).collect();
    // Those that do: does another line of them pass here?
    let high: Vec<(usize, usize, usize)> = list.iter().copied().filter(|&(i, ..)| RUNS.iter().any(|r| parts[i].name.starts_with(r.0) && r.2 > r.1)).collect();
    let passes = |(i, l, d): (usize, usize, usize), q: &flow::Pt| {
        high.iter().filter(|h| h.2 == d && (h.0, h.1) != (i, l)).any(|h| {
            parts[h.0].lines[h.1].windows(2).any(|w| {
                let (a, b) = (w[0].p, w[1].p);
                let f = ((q.p - a).dot(b - a) / a.distance_squared(b).max(1e-12)).clamp(0.0, 1.0);
                a.lerp(b, f).distance(q.p) < 0.0015 + q.r
            })
        })
    };
    let mut ways: Vec<Way> = list.par_iter().map(|&k| bed.way(&parts[k.0], (k.0, k.1), &deep[k.2].1, &|q| passes(k, q), her)).collect();

    // A branch follows the vessel it comes from
    let holds = holds_of(&ways, parts);
    for _ in 0..5 {
        let to: Vec<(Vec3, f32)> = holds
            .iter()
            .map(|h| {
                let (a, b) = (&ways[h.way], &ways[h.on]);
                let (s, c) = (b.shift[h.i].lerp(b.shift[h.i + 1], h.f), b.share[h.i] + (b.share[h.i + 1] - b.share[h.i]) * h.f);
                if h.tip { ((s + a.shift[h.end]) * 0.5, (c + a.share[h.end]) * 0.5) } else { (s, c) }
            })
            .collect();
        for (h, (s, c)) in holds.iter().zip(to) {
            if s.distance(ways[h.way].shift[h.end]) > 2e-5 || (c - ways[h.way].share[h.end]).abs() > 0.004 {
                ways[h.way].pull(h.end, s, c);
            }
        }
    }

    let (mut within, mut moved, mut most) = (0, 0, (0f32, 0));
    for w in &ways {
        within += w.share.iter().filter(|s| **s > 0.0).count();
        moved += w.shift.iter().filter(|s| s.length() > 0.0003).count();
        most = w.shift.iter().fold(most, |m, s| if s.length() > m.0 { (s.length(), w.of.0) } else { m });
    }
    println!("  fat: {within} points of vessels and nerves run in it, {moved} of them brought nearer to its surface, most by {:.1} mm ({}); {} ends hold on to another", most.0 * 1e3, parts[most.1].name, holds.len());
    let done: Vec<((usize, usize), Vec<flow::Pt>)> = ways
        .into_par_iter()
        .filter(|w| w.shift.iter().any(|s| s.length() > 3e-5) || w.share.iter().any(|s| *s > 0.004))
        .map(|w| {
            let mut pt: Vec<flow::Pt> = (0..w.pt.len())
                .map(|i| {
                    let (q, c) = (w.pt[i], w.share[i]);
                    let p = q.p + w.shift[i];
                    // It moves with the fascia below, like the fat around it
                    let skin = if c > 0.0 { sheet.carry(p, Vec3::ZERO, rg).map_or(q.skin, |k| flow::blend(&q.skin, &k, c)) } else { q.skin };
                    flow::Pt { p, cover: c, skin, ..q }
                })
                .collect();
            unhook(&mut pt);
            (w.of, flow::thin(&pt, 0.00014))
        })
        .collect();
    for ((i, l), line) in done {
        parts[i].lines[l] = line;
    }
}
