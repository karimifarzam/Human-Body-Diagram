//! Where the fibres start and end in muscles whose attachment areas do not say enough: broad sheets, fans, and the
//! strips between the ribs.
use crate::steady::HashMap;
use crate::bvh::Bvh;
use glam::Vec3;

/// Fibres between the ribs slant: on the way from origin to insertion they come forward by this share of its length.
/// In the outer layer the origin is the rib above, in the inner ones the rib below, so that the two cross.
const SLANT: f32 = 1.0;

pub fn slants(name: &str) -> bool {
    name.contains("intercostal muscles")
}

/// Muscles that are a row of small ones
pub fn slips(name: &str) -> bool {
    slants(name) || ["Multifidus", "Rotatores", "nterspinales", "ntertransversarii", "costarum"].iter().any(|w| name.contains(w))
}

/// How far round the trunk a point lies: nothing in front, a quarter turn at the side
pub fn round(q: Vec3) -> f32 {
    q.x.atan2(q.z)
}

/// The two ends of one connected piece `vs` of a muscle, or nothing if its attachment areas will do. `given` are the
/// ends they lead to, `ribs` the twelve ribs of the left side with their cartilages, and `larynx` tells the distance
/// from its cartilages. Everything is seen as on the left.
pub fn ends(name: &str, at: &dyn Fn(u32) -> Vec3, mask: &[f32], vs: &[u32], given: &dyn Fn(usize) -> Vec<u32>, ribs: &[Bvh], larynx: &dyn Fn(Vec3) -> f32) -> Option<[Vec<u32>; 2]> {
    let of = |f: &dyn Fn(Vec3) -> bool| -> Vec<u32> { vs.iter().copied().filter(|&i| f(at(i))).collect() };
    // What lies furthest in one direction, to some depth
    let tip = |way: Vec3, deep: f32| {
        let way = way.normalize();
        let top = vs.iter().map(|&i| at(i).dot(way)).fold(f32::MIN, f32::max);
        of(&|q| q.dot(way) > top - deep)
    };
    // The same in every slice
    let edge = |slice: &dyn Fn(Vec3) -> f32, out: &dyn Fn(Vec3) -> f32, deep: f32| {
        let mut top: HashMap<i32, f32> = HashMap::default();
        for &i in vs {
            let t = top.entry(slice(at(i)).floor() as i32).or_insert(f32::MIN);
            *t = t.max(out(at(i)));
        }
        of(&|q| out(q) > top[&(slice(q).floor() as i32)] - deep)
    };
    let seam = || tip(Vec3::NEG_X, 0.0025);
    Some(match name {
        // Straight up from the pubis to the ribs
        "Rectus abdominis muscle" => [tip(Vec3::NEG_Y, 0.012), edge(&|q| q.x / 0.008, &|q| q.y, 0.010)],
        // Level round the trunk, from the back to the midline
        "Transversus abdominis muscle" => [edge(&|q| q.y / 0.010, &round, 0.06), edge(&|q| q.y / 0.010, &|q| -round(q), 0.06)],
        "Diaphragm" => [given(0), vs.iter().copied().filter(|&i| mask[i as usize] > 0.6).collect()],
        // A fan from the chin into the tongue
        "Genioglossus muscle" => {
            let chin = tip(Vec3::new(0.0, -1.0, 1.0), 0.005);
            let from = chin.iter().map(|&i| at(i)).sum::<Vec3>() / chin.len() as f32;
            let way = move |q: Vec3| (q.y - from.y).atan2(from.z - q.z).to_degrees() / 8.0;
            let far = edge(&way, &move |q| q.distance(from), 0.003);
            [chin, far.into_iter().filter(|&i| at(i).distance(from) > 0.015).collect()]
        }
        "Hyoglossus muscle" => [tip(Vec3::NEG_Y, 0.004), tip(Vec3::Y, 0.004)],
        // Round the throat to the seam at its back
        "Superior pharyngeal constrictor" => [edge(&|q| q.y / 0.003, &|q| q.z, 0.002), seam()],
        "Middle pharyngeal constrictor" => [tip(Vec3::Z, 0.005), seam()],
        "Inferior pharyngeal constrictor" => [of(&|q| larynx(q) < 0.003 && q.x > 0.006), seam()],
        "Deep head of flexor pollicis brevis" => [tip(Vec3::new(-1.0, 0.7, 0.0), 0.005), tip(Vec3::new(1.0, -0.7, 0.0), 0.005)],
        _ if slants(name) => {
            let near = |r: usize, q: Vec3| ribs[r].distance(q.into(), 0.006);
            let hold = |r: usize| -> (Vec<u32>, Vec<u32>) {
                let d = |i: u32| (near(r, at(i)), near(r + 1, at(i)));
                (vs.iter().copied().filter(|&i| d(i).0 < 0.004 && d(i).0 < d(i).1).collect(), vs.iter().copied().filter(|&i| d(i).1 < 0.004 && d(i).1 < d(i).0).collect())
            };
            let (above, below) = (0..11).map(hold).max_by_key(|h| h.0.len().min(h.1.len())).unwrap();
            if above.is_empty() || below.is_empty() {
                return None;
            }
            if name.starts_with("External") { [above, below] } else { [below, above] }
        }
        _ => return None,
    })
}

/// Coordinate across the fibres of a strip between two ribs, in metres: how far back a point lies along the strip, so
/// moved that it stays the same on a line that slants forward. `t` is the share of the way from rib to rib, `wide` the
/// distance between them.
pub fn across(q: &[Vec3], t: &[f32], wide: f32) -> Vec<f32> {
    const STEP: f32 = 0.07;
    let mut mid: std::collections::BTreeMap<i32, (Vec3, f32, f32)> = Default::default();
    for &q in q {
        let m = mid.entry((round(q) / STEP).floor() as i32).or_default();
        *m = (m.0 + q, m.1 + round(q), m.2 + 1.0);
    }
    let mid: Vec<(Vec3, f32)> = mid.values().map(|m| (m.0 / m.2, m.1 / m.2)).collect();
    let mut far = vec![0.0];
    for m in mid.windows(2) {
        far.push(far.last().unwrap() + m[0].0.distance(m[1].0));
    }
    let along = |a: f32| {
        if mid.len() < 2 {
            return a * 0.13;
        }
        let k = mid.iter().rposition(|m| m.1 <= a).unwrap_or(0).min(mid.len() - 2);
        far[k] + (far[k + 1] - far[k]) * (a - mid[k].1) / (mid[k + 1].1 - mid[k].1).max(1e-6)
    };
    q.iter().zip(t).map(|(&q, &t)| along(round(q)) + SLANT * wide * t).collect()
}

/// Points of a muscle, given by their place and their share of the way, that stand for all of it when it is a dome or a
/// row of strips: those along one line at its side
pub fn line(name: &str, q: Vec3, t: f32) -> bool {
    let a = round(q).to_degrees();
    match name {
        "Diaphragm" => (60.0..100.0).contains(&a),
        // A strip is about two centimetres wide, thirteen from the middle of the chest
        _ if slants(name) => (a - (78.0 - (t - 0.5) * 8.0 * SLANT)).abs() < 6.0,
        _ => true,
    }
}
