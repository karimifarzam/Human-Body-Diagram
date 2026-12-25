//! Vessel and nerve graph: distance from the heart or the motor cortex along the tree.
//!
//! The source atlas stores every vessel and nerve as a loose centreline. Here the loose ends
//! are joined to their nearest neighbours (smallest gap first, as in Kruskal's algorithm).
//! A search from the heart, the neck or the brain, along the way of least resistance for blood
//! and lymph and the shortest way for signals, then gives each point its distance and its
//! upstream neighbour, so the client can animate a pulse or trace one signal to its source.
use crate::{Part, Skin, bvh::Bvh, classify::{mat, sys}, rig::Rig, woman::{HERS, HIS, Woman}};
use glam::{Vec2, Vec3, Vec3A};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default, Clone, Copy)]
pub struct Pt {
    pub p: Vec3,
    pub r: f32,
    pub skin: Skin,
    /// how much it goes by the woman's skin rather than by what lies inside her, see `fat.rs`
    pub cover: f32,
    /// metres from the heart (blood vessels), the motor cortex (nerves) or the end of the duct (lymph)
    pub tau: f32,
    /// upstream point, as an index into the concatenation of all lines (-1 at a root)
    pub up: i32,
    /// what it cost to get here, see `solve`
    pub spent: f64,
}

/// Groups in which signals travel; blood and lymph run in the others
pub const NERVES: std::ops::Range<usize> = 5..7;
pub const LYMPH: usize = 7;
/// Closer than this, one end lies inside the other vessel
const TOUCH: f32 = 0.0004;
pub const GROUPS: [&str; 8] = ["artery", "pulmonary artery", "vein", "pulmonary vein", "portal vein", "nerve", "sympathetic", "lymph"];

/// Whether something travels along the lines of this part
pub fn flows(p: &Part) -> bool {
    !p.lines.is_empty() && p.name != TWIG && ["artery", "vein", "nerve", "lymph"].iter().any(|s| sys(s) == p.sys)
}

pub fn group(p: &Part) -> usize {
    let lung = p.name.contains("lung") || p.name.contains("ulmonary");
    if p.sys == sys("artery") {
        lung as usize
    } else if p.sys == sys("lymph") {
        LYMPH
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

/// Drop points that add neither bend nor taper, in her as in him.
pub fn thin(l: &[Pt], tol: f32) -> Vec<Pt> {
    fn go(l: &[Pt], a: usize, b: usize, tol: f32, keep: &mut [bool]) {
        if b <= a + 1 {
            return;
        }
        let d = l[b].p - l[a].p;
        let mut m = (0f32, a);
        for i in a + 1..b {
            let t = ((l[i].p - l[a].p).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let off = |f: fn(&Pt) -> f32| (f(&l[a]) + (f(&l[b]) - f(&l[a])) * t - f(&l[i])).abs();
            let e = (l[a].p + d * t).distance(l[i].p) + 0.7 * off(|q| q.r) + 0.012 * off(|q| q.cover);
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
    /// solved already; others may join it
    done: bool,
}

fn find(u: &mut [usize], mut i: usize) -> usize {
    while u[i] != i {
        u[i] = u[u[i]];
        i = u[i];
    }
    i
}

/// Vessels that lie closest to, or are fed more easily by, another one than they really spring from (arteries)
/// or drain into (veins, lymph)
const SPRINGS: [(&str, &str); 62] = [
    ("Internal thoracic artery", "Left subclavian artery"),
    ("Thyrocervical trunk", "Left subclavian artery"),
    ("First posterior intercostal artery", "Supreme intercostal artery"),
    ("Second posterior intercostal artery", "Supreme intercostal artery"),
    ("Subcostal artery", "Abdominal aorta"),
    ("Lumbar arteries", "Abdominal aorta"),
    ("Buccal artery", "Maxillary artery"),
    ("Artery of pterygoid canal", "Maxillary artery"),
    ("Anterior deep temporal artery", "Maxillary artery"),
    ("Posterior superior alveolar artery", "Maxillary artery"),
    ("Descending palatine artery", "Maxillary artery"),
    ("Posterior septal branches of sphenopalatine artery", "Maxillary artery"),
    ("Posterior lateral nasal branches of sphenopalatine artery.", "Maxillary artery"),
    ("Anterior septal branches of anterior ethmoidal artery", "Anterior ethmoidal artery"),
    ("Posterior ethmoidal artery", "Ophthalmic artery"),
    ("Supra-orbital artery", "Ophthalmic artery"),
    ("Supratrochlear artery", "Ophthalmic artery"),
    ("Ascending pharyngeal artery", "External carotid artery"),
    ("Anterior cerebral artery", "Internal carotid artery"),
    ("Posterior communicating artery", "Internal carotid artery"),
    ("Superior cerebellar artery", "Basilar artery"),
    ("Medial pontine branches of basilar artery", "Basilar artery"),
    ("Posterior interosseous artery", "Common interosseous artery"),
    ("Recurrent interosseous artery", "Posterior interosseous artery"),
    ("Palmar carpal branch of radial artery", "Radial artery"),
    ("Deep palmar arch", "Radial artery"),
    ("Superior gluteal artery", "Posterior division of internal iliac artery"),
    ("Plantar arch", "Lateral plantar artery"),
    ("Common plantar digital arteries", "Plantar metatarsal arteries"),
    ("Dorsal metatarsal arteries", "Arcuate artery"),
    ("Dorsal metatarsal arteries", "Dorsalis pedis artery"),
    ("Straight sinus", "Transverse sinus"),
    ("Sigmoid sinus", "Internal jugular vein"),
    ("Superior gluteal veins", "Internal iliac vein"),
    ("Lateral sacral veins", "Internal iliac vein"),
    ("Inferior gluteal veins", "Internal iliac vein"),
    ("Lateral circumflex femoral veins", "Femoral vein"),
    ("Superficial epigastric vein", "Great saphenous vein"),
    ("Middle colic vein", "Superior mesenteric vein"),
    ("Right gastro-omental vein", "Superior mesenteric vein"),
    ("Intestinal lymphatic trunk", "Cisterna chyli"),
    ("Lymphatic vessels of lung", "Bronchomediastinal lymphatic trunk"),
    ("Parasternal lymphatic vessels", "Bronchomediastinal lymphatic trunk"),
    ("Lymphatic vessels of stomach, liver and spleen", "Intestinal lymphatic trunk"),
    // only in a woman
    ("Uterine artery", "Anterior division of internal iliac artery"),
    ("Vaginal artery", "Anterior division of internal iliac artery"),
    ("Left ovarian artery", "Abdominal aorta"),
    ("Right ovarian artery", "Abdominal aorta"),
    ("Uterine veins", "Internal iliac vein"),
    ("Vaginal veins", "Internal iliac vein"),
    ("Left ovarian vein", "Left renal vein"),
    ("Right ovarian vein", "Inferior vena cava (abdominal part)"),
    ("Medial mammary branches", "Internal thoracic artery"),
    ("Lateral mammary branches", "Lateral thoracic artery"),
    ("Medial mammary veins", "Internal thoracic veins"),
    ("Lateral mammary veins", "Lateral thoracic vein"),
    ("Superficial external pudendal artery", "Femoral artery"),
    ("Deep external pudendal artery", "Femoral artery"),
    ("External pudendal veins", "Great saphenous vein"),
    ("Sigmoid arteries", "Inferior mesenteric artery"),
    ("Sigmoid veins", "Inferior mesenteric vein"),
    ("Lymphatic vessels of breast", "Axillary lymphatic plexus"),
];

/// A point on each of two lines, and the gap between them
type Link = ((usize, usize), (usize, usize), f32);

/// Draw the loose end of a link onto the vessel that it meets
fn pull(lines: &mut [Line], links: &mut [Link], l: usize) {
    let ((a, e), (b, at), gap) = links[l];
    if gap >= 0.010 || lines[a].pts[e].p.distance(lines[b].pts[at].p) <= 1e-4 {
        return;
    }
    let mut q = lines[b].pts[at];
    q.r = q.r.min(lines[a].pts[e].r);
    if e == 0 {
        lines[a].pts.insert(0, q);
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
            if m.0 == (a, e) {
                m.0.1 = n;
            }
        }
    }
}

/// First for all that the man has. Then once more with `her`, for what only a woman has: that joins what the
/// two share, which stays as it is and counts where it lies in her.
pub fn solve(parts: &mut [Part], her: Option<&Woman>) {
    let mut lines: Vec<Line> = vec![];
    for (i, p) in parts.iter().enumerate() {
        if flows(p) && p.sex != if her.is_some() { HIS } else { HERS } {
            let (g, done) = (group(p), her.is_some() && p.sex != HERS);
            let place = |q: &Pt| Pt { p: her.map_or(q.p, |w| w.thread(p, q)), ..*q };
            lines.extend(p.lines.iter().filter(|l| l.len() > 1).map(|l| Line { part: i, group: g, pts: l.iter().map(place).collect(), done }));
        }
    }
    // Links between lines, joining components smallest gap first
    let mut links: Vec<Link> = vec![];
    for g in 0..GROUPS.len() {
        let ids: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].group == g).collect();
        let mut cand = vec![];
        for &a in ids.iter().filter(|&&i| !lines[i].done) {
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
                    // Lymph vessels begin blind and are drawn toward the neck
                    if g != LYMPH || e > 0 || m < TOUCH {
                        cand.push((m.max(0.0), a, e, b, at));
                    }
                }
            }
        }
        cand.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut uf: Vec<usize> = (0..lines.len()).collect();
        if let Some(first) = ids.iter().copied().find(|&i| lines[i].done) {
            ids.iter().filter(|&&i| lines[i].done).for_each(|&i| uf[i] = first);
        }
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
    for l in 0..links.len() {
        pull(&mut lines, &mut links, l);
    }
    let bones = Bvh::new(parts.iter().filter(|p| p.sys == sys("bone")).flat_map(|p| p.tri.iter().map(|t| t.map(|i| Vec3A::from(p.pos[i as usize])))).collect());
    let through = |a: Vec3, b: Vec3| bones.occluded(a.into(), (b - a).normalize_or_zero().into(), a.distance(b));
    // That makes trees, but vessels also run together at their far ends: the cephalic vein comes from the
    // back of the hand and ends in the axillary vein. Join what is still loose, or the way to the heart
    // would lead down one vein and back up another.
    let shallow: Vec<bool> = lines.iter().map(|l| parts[l.part].name.contains("uperficial lymphatic vessels")).collect();
    let shallow = |l: usize| shallow[l];
    for a in 0..lines.len() {
        if NERVES.contains(&lines[a].group) || lines[a].done {
            continue;
        }
        for first in [true, false] {
            let e = if first { 0 } else { lines[a].pts.len() - 1 };
            let Pt { p, r, .. } = lines[a].pts[e];
            let here = |x: &(usize, usize)| x.0 == a && lines[a].pts[x.1].p.distance(p) < 0.003;
            let met: Vec<(usize, usize)> = links.iter().filter_map(|(x, y, _)| if here(x) { Some(*y) } else if here(y) { Some(*x) } else { None }).collect();
            let mut near: Vec<Link> = (0..lines.len())
                .filter(|&b| b != a && lines[b].group == lines[a].group && met.iter().all(|m| m.0 != b))
                .map(|b| {
                    // Lymph passes from the vessels under the skin to the deep ones at a node, not where they lie side by side
                    let side = if shallow(a) == shallow(b) { 0.9 } else { 0.0 };
                    let gap = |k: usize| (lines[b].pts[k].p.distance(p) - lines[b].pts[k].r * side).max(0.0);
                    let k = (0..lines[b].pts.len()).min_by(|&x, &y| gap(x).total_cmp(&gap(y))).unwrap();
                    ((a, e), (b, k), gap(k))
                })
                .collect();
            near.sort_by(|x, y| x.2.total_cmp(&y.2));
            let touching = near.iter().take_while(|n| n.2 < TOUCH).count();
            links.extend(&near[..touching]);
            // Where several spring from one place they meet each other first, and what they spring from may
            // be a little further off
            let lymph = lines[a].group == LYMPH;
            let far = lines[a].pts[if first { lines[a].pts.len() - 1 } else { 0 }].r;
            let source = if lymph { !first && !parts[lines[a].part].name.contains(" duct") } else { r > far * 1.1 };
            let wide = |&(b, k): &(usize, usize), f: f32| lines[b].pts[k].r > r * f;
            let comes_from_elsewhere = |&(b, k): &(usize, usize)| {
                let (l, n) = (&lines[b].pts, lines[b].pts.len() - 1);
                if lymph { k < n } else { k > 1 && k + 1 < n || l[k].r < l[if k <= 1 { n } else { 0 }].r * 0.95 }
            };
            let feeds = |m: &(usize, usize)| wide(m, 0.6) && comes_from_elsewhere(m) || !lymph && wide(m, 1.1);
            let fed = met.iter().chain(near[..touching].iter().map(|n| &n.1)).any(feeds);
            let next = if source && !fed {
                let far_enough = |m: &(usize, usize)| if lymph { comes_from_elsewhere(m) } else { wide(m, 1.1) };
                near[touching..].iter().find(|n| far_enough(&n.1) && !through(p, lines[n.1.0].pts[n.1.1].p)).filter(|n| n.2 < 0.010)
            } else if !lymph && met.is_empty() && touching == 0 {
                near.first().filter(|n| n.2 < 0.004)
            } else {
                None
            };
            if let Some(&l) = next {
                links.push(l);
                // Across a wider gap only the way leads on; nothing is drawn there
                if l.2 < 0.004 {
                    let l = links.len() - 1;
                    pull(&mut lines, &mut links, l);
                }
            }
        }
    }
    let name = |i: usize| parts[lines[i].part].name.as_str();
    for (of, into) in SPRINGS {
        let mut near: Vec<Link> = vec![];
        if !(0..lines.len()).any(|a| name(a) == of && !lines[a].done) {
            continue;
        }
        for a in (0..lines.len()).filter(|&a| name(a) == of && !lines[a].done) {
            let mut best = ((a, 0), (0, 0), f32::MAX);
            for b in (0..lines.len()).filter(|&b| name(b) == into) {
                for (i, p) in lines[a].pts.iter().enumerate() {
                    for (j, q) in lines[b].pts.iter().enumerate() {
                        let gap = (p.p.distance(q.p) - q.r).max(0.0);
                        if gap < best.2 {
                            best = ((a, i), (b, j), gap);
                        }
                    }
                }
            }
            near.push(best);
        }
        // All that touch it, or else the closest
        near.sort_by(|x, y| x.2.total_cmp(&y.2));
        near.retain(|n| n.2 < 0.05);
        near.truncate(near.iter().take_while(|n| n.2 < 0.002).count().max(1));
        if near.is_empty() {
            println!("    {of} and {into} are far apart");
        }
        links.extend(near);
    }
    let mut base = vec![0usize];
    for l in &lines {
        base.push(base.last().unwrap() + l.pts.len());
    }
    let n = *base.last().unwrap();
    // Length of each step and what it costs. A signal takes the shortest way; blood and lymph the one of least
    // resistance, which falls with the fourth power of the radius. So a vessel fills from its wide end even
    // where its narrow one meets a neighbour.
    let mut adj: Vec<Vec<(u32, f32, f64)>> = vec![vec![]; n];
    let cost = |w: f32, r: Option<f32>| w as f64 / r.map_or(1.0, |r| (r as f64 * 1e3).powi(4));
    for (i, l) in lines.iter().enumerate() {
        let wide = !NERVES.contains(&l.group);
        // These even out the pressure between their neighbours and carry little
        let spare = if parts[l.part].name.contains("communicating artery") { 0.1 } else { 1.0 };
        for k in 1..l.pts.len() {
            let (a, b, w) = (base[i] + k - 1, base[i] + k, l.pts[k].p.distance(l.pts[k - 1].p));
            let c = cost(w, wide.then_some((l.pts[k].r + l.pts[k - 1].r) * 0.5 * spare));
            adj[a].push((b as u32, w, c));
            adj[b].push((a as u32, w, c));
        }
    }
    for &((a, e), (b, at), _) in &links {
        let (p, q) = (&lines[a].pts[e], &lines[b].pts[at]);
        let w = p.p.distance(q.p) + 1e-5;
        let c = cost(w, (!NERVES.contains(&lines[a].group)).then_some(p.r.min(q.r)));
        // The wrong way into a vessel is open only if there is no other
        let wrong = |from: usize, to: usize| if name(from) != name(to) && SPRINGS.iter().any(|s| s.0 == name(to)) && !SPRINGS.contains(&(name(to), name(from))) { 1e9 } else { 0.0 };
        adj[base[a] + e].push(((base[b] + at) as u32, w, c + wrong(a, b)));
        adj[base[b] + at].push(((base[a] + e) as u32, w, c + wrong(b, a)));
    }

    // Sources
    let mid = |n: &str| {
        let v: Vec<Vec3> = parts.iter().filter(|p| p.name == n && her.is_none()).flat_map(|p| p.pos.iter().copied()).collect();
        assert!(!v.is_empty() || her.is_some(), "no {n}");
        v.iter().sum::<Vec3>() / v.len().max(1) as f32
    };
    let mut seed: Vec<(usize, f32)> = vec![];
    let mut near = |names: &[&str], c: Vec3, t: f32| {
        for name in names.iter().filter(|_| her.is_none()) {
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
    // Lymph ends where the veins of head and arm meet, so its distance is the way it still has to go
    near(&["Thoracic duct"], Vec3::new(0.031, 1.416, 0.017), 0.0);
    near(&["Right lymphatic duct"], Vec3::new(-0.031, 1.415, 0.017), 0.0);
    let top = parts.iter().filter(|p| p.name == "White matter of spinal cord").flat_map(|p| &p.pos).map(|p| p.y).fold(0.0, f32::max);
    let cns = Bvh::new(
        parts
            .iter()
            .filter(|p| p.sys == sys("brain") && p.mat == mat::BRAIN && p.name != "Spinal ganglion" && !p.name.contains("trunk"))
            .flat_map(|p| p.tri.iter().map(|t| t.map(|i| Vec3A::from(p.pos[i as usize]))))
            .collect(),
    );
    for (i, l) in lines.iter().enumerate().filter(|(_, l)| l.group == 5 && her.is_none()) {
        for k in [0, l.pts.len() - 1] {
            let q = l.pts[k].p;
            if cns.distance(q.into(), 0.004) < 0.004 {
                seed.push((base[i] + k, 0.14 + (top - q.y).max(0.0)));
            }
        }
    }
    let line_of = |g: usize| base.partition_point(|&b| b <= g) - 1;
    let mut tau = vec![f32::MAX; n];
    let mut up = vec![-1i32; n];
    let mut spent = vec![f64::MAX; n];
    // `doors`: the one point where each line may be entered, and from where
    let run = |seed: &[(usize, f32, f64)], doors: &[Option<(usize, usize)>], tau: &mut Vec<f32>, up: &mut Vec<i32>, spent: &mut Vec<f64>| {
        let mut h: BinaryHeap<(Reverse<u64>, usize)> = BinaryHeap::new();
        for &(i, t, c) in seed {
            if c < spent[i] {
                (tau[i], up[i], spent[i]) = (t, -1, c);
            }
            h.push((Reverse(spent[i].to_bits()), i));
        }
        while let Some((Reverse(d), i)) = h.pop() {
            if d > spent[i].to_bits() {
                continue;
            }
            for &(j, w, cost) in &adj[i] {
                let j = j as usize;
                let to = line_of(j);
                if spent[i] + cost < spent[j] && (to == line_of(i) || doors.get(to).is_none_or(|d| d.is_none_or(|d| d == (j, i)))) {
                    (tau[j], up[j], spent[j]) = (tau[i] + w, i as i32, spent[i] + cost);
                    h.push((Reverse(spent[j].to_bits()), j));
                }
            }
        }
    };
    let mut seed: Vec<(usize, f32, f64)> = seed.into_iter().map(|(i, t)| (i, t, t as f64)).collect();
    seed.extend(lines.iter().enumerate().filter(|(_, l)| l.done).flat_map(|(i, l)| { let b = base[i]; l.pts.iter().enumerate().map(move |(k, q)| (b + k, q.tau, q.spent)) }));
    // What is solved already is not to be found again by another way
    let closed: Vec<Option<(usize, usize)>> = lines.iter().map(|l| l.done.then_some((n, n))).collect();
    run(&seed, &closed, &mut tau, &mut up, &mut spent);
    // A vessel that is reached from both ends would be split in the middle. It belongs to the side that
    // feeds, or drains, its widest point.
    let doors: Vec<Option<(usize, usize)>> = (0..lines.len())
        .map(|i| {
            let mut k = (base[i]..base[i + 1]).max_by(|&a, &b| lines[i].pts[a - base[i]].r.total_cmp(&lines[i].pts[b - base[i]].r).then(spent[b].total_cmp(&spent[a]))).unwrap();
            while up[k] >= 0 && line_of(up[k] as usize) == i {
                k = up[k] as usize;
            }
            if lines[i].done { Some((n, n)) } else { (!NERVES.contains(&lines[i].group) && up[k] >= 0).then(|| (k, up[k] as usize)) }
        })
        .collect();
    (tau, up, spent) = (vec![f32::MAX; n], vec![-1; n], vec![f64::MAX; n]);
    run(&seed, &doors, &mut tau, &mut up, &mut spent);
    // Should vessels wait for each other, let those in by any way
    let known: Vec<(usize, f32, f64)> = (0..n).filter(|&i| tau[i] < f32::MAX).map(|i| (i, tau[i], spent[i])).collect();
    let shut: Vec<Option<(usize, usize)>> = (0..lines.len()).map(|i| (tau[base[i]] < f32::MAX).then_some((n, n))).collect();
    run(&known, &shut, &mut tau, &mut up, &mut spent);
    let mut orphans = vec![];
    for i in 0..lines.len() {
        if tau[base[i]] < f32::MAX {
            continue;
        }
        let (part, l) = (&parts[lines[i].part], &lines[i].pts);
        // A vessel of the right side alone may come from one that is stored for the left and mirrored
        let door = [0, l.len() - 1]
            .into_iter()
            .flat_map(|e| (0..n).filter(|&k| tau[k] < f32::MAX).map(move |k| (e, k)))
            .filter(|&(_, k)| part.side == "r" && lines[line_of(k)].group == lines[i].group && parts[lines[line_of(k)].part].mirrored)
            .map(|(e, k)| {
                let q = &lines[line_of(k)].pts[k - base[line_of(k)]];
                ((q.p * Vec3::new(-1.0, 1.0, 1.0)).distance(l[e].p) - q.r * 0.9, e, k)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((gap, e, k)) = door.filter(|d| d.0 < 0.010) {
            println!("    {} on the right springs from {} ({:.1} mm)", part.name, parts[lines[line_of(k)].part].name, gap.max(0.0) * 1e3);
            let t = tau[k] + gap.max(0.0);
            run(&[(base[i] + e, t, t as f64)], &[], &mut tau, &mut up, &mut spent);
            up[base[i] + e] = k as i32;
            continue;
        }
        orphans.push(part.name.clone());
        // Start from the thicker end
        let k = if l[0].r >= l[l.len() - 1].r { 0 } else { l.len() - 1 };
        run(&[(base[i] + k, 0.2, 0.2)], &[], &mut tau, &mut up, &mut spent);
    }
    orphans.sort();
    orphans.dedup();
    println!("  seeds {} unreached: {}", seed.len(), orphans.join("; "));

    // Match skinning where a branch leaves its parent, parents first
    let mut order: Vec<usize> = (0..lines.len()).collect();
    let entry = |i: usize| (base[i]..base[i + 1]).min_by(|&a, &b| tau[a].total_cmp(&tau[b])).unwrap();
    order.retain(|&i| !lines[i].done);
    order.sort_by(|&a, &b| tau[entry(a)].total_cmp(&tau[entry(b)]));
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
    let kept: Vec<Vec<usize>> = parts.iter().map(|p| if her.is_some() && p.sex != HERS || !flows(p) { p.lines.iter().map(|l| l.len()).collect() } else { vec![] }).collect();
    let mine = |p: &Part| flows(p) && if her.is_some() { p.sex == HERS } else { p.sex != HERS };
    for p in parts.iter_mut().filter(|p| mine(p)) {
        p.lines.clear();
    }
    let first: Vec<usize> = {
        // the writer walks parts in order; other curve parts (ducts, bronchi) sit in between
        let mut at = vec![0usize; lines.len()];
        let mut by: Vec<Vec<usize>> = vec![vec![]; parts.len()];
        for (i, l) in lines.iter().enumerate() {
            by[l.part].push(i);
        }
        let mut c = 0;
        for i in 0..parts.len() {
            let mut inner = c;
            for &l in &by[i] {
                at[l] = inner;
                inner += lines[l].pts.len();
            }
            c = inner.max(c + kept[i].iter().sum::<usize>());
        }
        at
    };
    for i in 0..lines.len() {
        if lines[i].done {
            continue;
        }
        let mut l = std::mem::take(&mut lines[i].pts);
        for (k, q) in l.iter_mut().enumerate() {
            (q.tau, q.spent) = (tau[base[i] + k], spent[base[i] + k]);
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
}

pub fn blend(a: &Skin, b: &Skin, f: f32) -> Skin {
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
    // The source leads both vagus nerves down alike, through the arch of the aorta and behind the right
    // subclavian artery. They pass on its left side, and in front.
    for p in parts.iter_mut().filter(|p| p.name == "Vagus nerve (X)") {
        // height, then place to the side and to the front, in centimetres
        let way: &[[f32; 3]] = if p.side == "l" {
            &[[144.0, 1.67, 0.06], [142.0, 1.85, 0.0], [140.5, 2.1, 0.08], [139.4, 2.68, 0.1], [138.4, 3.18, -0.1], [137.8, 3.12, -0.5], [137.2, 2.8, -1.1], [136.6, 2.4, -1.6], [136.0, 1.95, -1.8], [135.5, 1.4, -2.6], [135.04, 0.85, -3.39]]
        } else {
            &[[144.5, 1.8, 0.1], [143.1, 1.97, 0.72], [141.9, 2.17, 1.18], [140.6, 2.2, 1.1], [139.2, 2.0, 0.5], [138.0, 1.82, -0.03]]
        };
        let s = if p.side == "l" { 1.0 } else { -1.0 };
        for l in p.lines.iter_mut().filter(|l| l.len() > 60) {
            for q in l {
                let y = q.p.y * 100.0;
                if let Some(k) = (1..way.len()).find(|&k| y <= way[k - 1][0] && y > way[k][0]) {
                    let g = |i: usize| Vec2::new(way[i][1], way[i][2]);
                    let f = (way[k - 1][0] - y) / (way[k - 1][0] - way[k][0]);
                    let (a, b, c, d) = (g(k.max(2) - 2), g(k - 1), g(k), g((k + 1).min(way.len() - 1)));
                    let v = 0.5 * ((2.0 * b) + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f);
                    q.p = Vec3::new(v.x * 0.01 * s, q.p.y, v.y * 0.01);
                }
            }
        }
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
    // Nerves that surgeons take care not to touch: to the voice, to the skin of the upper arm, to the erectile tissue
    let cm = |v: &[[f32; 3]]| v.iter().map(|p| Vec3::from(*p) * 0.01).collect::<Vec<_>>();
    let voice = [[0.95, 146.9, 0.55], [0.75, 147.5, 0.75]];
    let left = [&[[2.86, 137.3, -1.0], [2.35, 136.75, -1.35], [1.7, 136.7, -1.6], [1.15, 137.1, -1.9], [1.0, 138.3, -1.75], [1.08, 139.3, -1.35], [1.15, 140.5, -0.95], [1.13, 142.0, -0.5], [1.12, 144.0, -0.05], [1.15, 145.5, 0.38]][..], &voice].concat();
    let right = [&[[2.18, 141.4, 1.15], [2.32, 140.95, 0.75], [2.22, 141.2, 0.08], [1.8, 142.0, -0.4], [1.35, 143.3, -0.35], [1.2, 144.5, 0.05], [1.15, 145.6, 0.4]][..], &voice].concat();
    made.push(("Recurrent laryngeal nerve", "l", false, vec![line(&cm(&left), 0.0005)]));
    made.push(("Recurrent laryngeal nerve", "r", false, vec![line(&cm(&right).iter().map(|p| *p * flip(-1.0)).collect::<Vec<_>>(), 0.0005)]));
    let fork = [2.15, 151.2, 0.45];
    made.push(("Superior laryngeal nerve", "l", true, vec![
        line(&cm(&[[2.53, 154.0, -0.02], [2.35, 152.6, 0.1], fork, [2.0, 150.3, 1.0], [1.65, 149.95, 1.8], [1.2, 149.2, 1.6]]), 0.0005),
        line(&cm(&[fork, [2.05, 149.4, 0.75], [1.95, 147.9, 1.0], [1.5, 146.8, 1.3], [1.15, 146.4, 1.35]]), 0.0004),
    ]));
    made.push(("Intercostobrachial nerve", "l", true, vec![
        line(&cm(&[[10.2, 138.6, -0.3], [11.6, 138.2, -0.9], [13.0, 137.0, -1.5], [14.5, 134.6, -2.1], [15.6, 131.4, -2.7], [16.3, 128.2, -3.7], [16.4, 125.0, -5.1], [16.6, 121.8, -6.0]]), 0.0005),
        line(&cm(&[[13.0, 137.0, -1.5], [14.1, 135.9, -1.2], [15.3, 133.3, -0.62]]), 0.0003),
    ]));
    made.push(("Cavernous nerves of penis", "l", true, vec![line(&cm(&[[3.5, 86.2, -4.9], [3.25, 85.0, -4.75], [2.7, 83.9, -4.2], [2.1, 83.0, -3.4], [1.78, 82.2, -2.8], [1.4, 81.1, -2.2], [1.0, 80.3, -1.3], [0.9, 80.35, -0.2], [0.6, 80.9, 0.6]]), 0.0005)]));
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

/// The surface of what is stored as a line with a width, such as the small bowel
pub fn hull(l: &[Pt], sides: usize) -> Vec<[Vec3; 3]> {
    let mut u = Vec3::ZERO;
    let rings: Vec<Vec<Vec3>> = (0..l.len())
        .map(|i| {
            let d = (l[(i + 1).min(l.len() - 1)].p - l[i.saturating_sub(1)].p).normalize_or(Vec3::Y);
            u = (u - d * u.dot(d)).normalize_or(d.any_orthonormal_vector());
            let w = d.cross(u);
            (0..sides).map(|k| (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| l[i].p + (u * c + w * s) * l[i].r).collect()
        })
        .collect();
    rings
        .windows(2)
        .flat_map(|w| (0..sides).map(|k| (k, (k + 1) % sides)).flat_map(|(a, b)| [[w[0][a], w[0][b], w[1][b]], [w[0][a], w[1][b], w[1][a]]]).collect::<Vec<_>>())
        .collect()
}

/// Catmull-Rom through the points, resampled at roughly equal steps.
pub fn smooth_path(v: &[Vec3], step: f32) -> Vec<Vec3> {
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
