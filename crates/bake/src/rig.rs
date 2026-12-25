//! Joint hierarchy, bone → joint mapping and anatomical degrees of freedom.
//!
//! Frame: +x is the body's left, +y up, +z anterior. Every axis below is written for the
//! left side; the right side is its mirror image (rotation axes are pseudo-vectors, so
//! mirroring in x keeps `x` and negates `y`, `z`).
use crate::steady::HashMap;
use glam::Vec3;
use serde::Serialize;

fn short<S: serde::Serializer, const N: usize>(v: &[f32; N], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(v.iter().map(|x| (*x as f64 * 1e5).round() / 1e5))
}
fn one<S: serde::Serializer>(v: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((*v as f64 * 1e5).round() / 1e5)
}

#[derive(Serialize, Clone)]
pub struct Joint {
    pub name: String,
    pub parent: i32,
    #[serde(serialize_with = "short")]
    pub pivot: [f32; 3],
    /// Joint whose orientation is inherited instead of the parent's (scapula glides on the thorax).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orient: Option<usize>,
}

#[derive(Serialize, Clone)]
pub struct Drive {
    pub j: usize,
    /// Rotation axis (unit) or translation direction
    #[serde(serialize_with = "short")]
    pub a: [f32; 3],
    /// Radians per radian (rotation) or metres per unit (translation)
    #[serde(serialize_with = "one")]
    pub k: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub t: bool,
}

#[derive(Serialize, Clone)]
pub struct Dof {
    pub name: String,
    /// Range in degrees (or 0..1 for translations)
    pub min: f32,
    pub max: f32,
    pub d: Vec<Drive>,
}

#[derive(Serialize, Default, Clone)]
pub struct Rig {
    pub joints: Vec<Joint>,
    pub dofs: Vec<Dof>,
    #[serde(skip)]
    pub idx: HashMap<String, usize>,
}

pub const SPINE: [&str; 24] = [
    "L5", "L4", "L3", "L2", "L1", "T12", "T11", "T10", "T9", "T8", "T7", "T6", "T5", "T4", "T3", "T2", "T1", "C7", "C6", "C5",
    "C4", "C3", "C2", "C1",
];
const ORD: [&str; 12] = [
    "First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth", "Ninth", "Tenth", "Eleventh", "Twelfth",
];
const LORD: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];

/// Joint a bone is rigidly attached to. `None` for costal cartilage, which blends.
pub fn bone_joint(name: &str, side: &str) -> Option<String> {
    let s = |j: &str| Some(if side.is_empty() { j.to_string() } else { format!("{j}.{side}") });
    if let Some(v) = name.strip_prefix("Vertebra ") {
        return Some(v.into());
    }
    match name {
        "Atlas (C1)" => return Some("C1".into()),
        "Axis (C2)" => return Some("C2".into()),
        "Sacrum" | "Coccyx" | "Hip bone" => return Some("pelvis".into()),
        "Mandible" => return Some("jaw".into()),
        "Hyoid bone" => return Some("hyoid".into()),
        "Thyroid cartilage" | "Cricoid cartilage" | "Arytenoid cartilage" | "Corniculate cartilage" => return Some("larynx".into()),
        "Manubrium of sternum" | "Body of sternum" | "Xiphoid process" => return Some("sternum".into()),
        "Clavicle" => return s("clavicle"),
        "Scapula" => return s("scapula"),
        "Humerus" => return s("humerus"),
        "Ulna" => return s("ulna"),
        "Radius" => return s("radius"),
        "Femur" => return s("femur"),
        "Patella" => return s("patella"),
        "Tibia" | "Fibula" => return s("tibia"),
        "Talus" => return s("talus"),
        "Calcaneus" | "Navicular bone" | "Cuboid bone" | "Medial cuneiform bone" | "Intermediate cuneiform bone"
        | "Lateral cuneiform bone" | "Sesamoid bones of foot" => return s("foot"),
        "Scaphoid bone" | "Lunate bone" | "Triquetrum bone" | "Pisiform bone" | "Trapezium bone" | "Trapezoid bone"
        | "Capitate bone" | "Hamate bone" => return s("carpus"),
        _ => {}
    }
    if name.starts_with("Costal cartilage") {
        return None;
    }
    if name.starts_with("Lower ") {
        return Some("jaw".into());
    }
    for (i, o) in ORD.iter().enumerate() {
        if name == format!("{o} rib") {
            return s(&format!("rib{}", i + 1));
        }
        if name == format!("{o} metacarpal bone") {
            return s(&format!("mc{}", i + 1));
        }
        if name == format!("{o} metatarsal bone") {
            return s("foot");
        }
    }
    for (i, o) in LORD.iter().enumerate() {
        for (p, k) in [("Proximal", "pp"), ("Middle", "mp"), ("Distal", "dp")] {
            if name == format!("{p} phalanx of {o} finger of hand") {
                return s(&format!("{k}{}", i + 1));
            }
            if name == format!("{p} phalanx of {o} finger of foot") {
                return s(&format!("{}{}", if p == "Proximal" { "tp" } else { "td" }, i + 1));
            }
        }
    }
    Some("skull".into())
}

/// Rib number of a costal cartilage.
pub fn cartilage_rib(name: &str) -> Option<usize> {
    let r = name.strip_prefix("Costal cartilage of ")?.strip_suffix(" rib")?;
    ORD.iter().position(|o| o.eq_ignore_ascii_case(r)).map(|i| i + 1)
}

pub fn mirror(name: &str) -> String {
    if let Some(b) = name.strip_suffix(".l") { format!("{b}.r") } else { name.to_string() }
}

impl Rig {
    fn joint(&mut self, name: &str, parent: &str, pivot: Vec3) -> usize {
        let p = if parent.is_empty() { -1 } else { self.idx[parent] as i32 };
        let i = self.joints.len();
        self.joints.push(Joint { name: name.into(), parent: p, pivot: pivot.to_array(), orient: None });
        self.idx.insert(name.into(), i);
        i
    }

    fn dof(&mut self, name: &str, min: f32, max: f32, d: &[(&str, Vec3, f32)]) {
        let d = d.iter().map(|(j, a, k)| Drive { j: self.idx[*j], a: a.normalize().to_array(), k: *k, t: false }).collect();
        self.dofs.push(Dof { name: name.into(), min, max, d });
    }

    fn slide(&mut self, name: &str, d: &[(&str, Vec3)]) {
        let d = d.iter().map(|(j, a)| Drive { j: self.idx[*j], a: a.to_array(), k: 1.0, t: true }).collect();
        self.dofs.push(Dof { name: name.into(), min: 0.0, max: 1.0, d });
    }

    /// Duplicate every `.l` joint and DOF on the right.
    fn mirror_right(&mut self) {
        let left: Vec<Joint> = self.joints.iter().filter(|j| j.name.ends_with(".l")).cloned().collect();
        for j in left {
            let parent = mirror(&self.joints[j.parent as usize].name);
            let i = self.joint(&mirror(&j.name), &parent, Vec3::from(j.pivot) * Vec3::new(-1.0, 1.0, 1.0));
            self.joints[i].orient = j.orient;
        }
        let dofs: Vec<Dof> = self.dofs.iter().filter(|d| d.name.ends_with(".l")).cloned().collect();
        for f in dofs {
            let d = f
                .d
                .iter()
                .map(|x| {
                    let a = Vec3::from(x.a);
                    let a = if x.t { a * Vec3::new(-1.0, 1.0, 1.0) } else { a * Vec3::new(1.0, -1.0, -1.0) };
                    Drive { j: self.idx[&mirror(&self.joints[x.j].name)], a: a.to_array(), k: x.k, t: x.t }
                })
                .collect();
            self.dofs.push(Dof { name: mirror(&f.name), min: f.min, max: f.max, d });
        }
    }
}

/// Joint centres measured on the articular cartilage of the bones themselves.
pub struct Fits {
    pub hip: Vec3,
    pub shoulder: Vec3,
    pub elbow: (Vec3, Vec3),
    pub knee: (Vec3, Vec3),
    pub ankle: (Vec3, Vec3),
    pub jaw: Vec3,
}

pub fn build(r: &HashMap<String, (Vec3, Vec3)>, f: &Fits) -> Rig {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    let head = |n: &str| r.get(n).unwrap_or_else(|| panic!("rig bone {n}")).0;
    let tail = |n: &str| r[n].1;
    let mut g = Rig::default();

    g.joint("pelvis", "", head("Hips"));
    for (i, v) in SPINE.iter().enumerate() {
        g.joint(v, if i == 0 { "pelvis" } else { SPINE[i - 1] }, head(v));
    }
    g.joint("skull", "C1", head("Head"));
    g.joint("jaw", "skull", f.jaw);
    g.joint("hyoid", "C3", head("Hyoid"));
    g.joint("larynx", "C5", head("Thyroid cartilage"));
    g.joint("sternum", "T4", head("Sternum"));
    g.joint("diaphragm", "T11", Vec3::new(0.0, 1.20, 0.0));
    for i in 1..=12 {
        let n = format!("Rib{i}-Start.l");
        let p = r.get(&n).map(|b| b.0).unwrap_or_else(|| {
            let t = head(&format!("T{i}"));
            t + Vec3::new(0.022, 0.008, -0.012)
        });
        g.joint(&format!("rib{i}.l"), &format!("T{i}"), p);
    }
    let sc = head("Clavicle-X.l");
    let ac = head("Scapula.l");
    g.joint("clavicle.l", "sternum", sc);
    let sj = g.joint("scapula.l", "clavicle.l", ac);
    g.joints[sj].orient = Some(g.idx["sternum"]);
    g.joint("humerus.l", "scapula.l", f.shoulder);
    g.joint("ulna.l", "humerus.l", f.elbow.0);
    let (rh, us) = (head("Radius.l"), head("Offset.l").lerp(tail("Offset.l"), 1.0));
    g.joint("radius.l", "ulna.l", rh);
    let wrist = head("Distal carpal bones.l");
    g.joint("carpus.l", "radius.l", wrist);
    let fing = ["1st", "2nd", "3rd", "4th", "5th"];
    let ray = |i: usize| -> [Vec3; 5] {
        // base, MCP, PIP, DIP, tip (thumb: CMC, MCP, IP, tip, tip)
        if i == 0 {
            let (a, b) = (head("LeftThumb"), "Proximal phalanx of hand-1st finger.l");
            let c = "Distal phalanx of hand-1st finger.l";
            [a, head(b), head(c), tail(c), tail(c)]
        } else {
            let n = |k: &str| format!("{k} phalanx of hand-{} finger.l", fing[i]);
            let pp = if i == 2 { "LeftFingerBase".to_string() } else { n("Proximal") };
            [head(&format!("Metacarpal bone-{} finger.l", fing[i])), head(&pp), head(&n("Middle")), head(&n("Distal")), tail(&n("Distal"))]
        }
    };
    let rays: Vec<[Vec3; 5]> = (0..5).map(ray).collect();
    // The fingers rest slightly curled, so each ray already lies in its own flexion plane.
    let flex_axis = |p: &[Vec3; 5], i: usize| -> Vec3 {
        let (a, b) = if i == 0 { (p[1] - p[0], p[3] - p[1]) } else { (p[2] - p[1], p[4] - p[2]) };
        let c = a.cross(b);
        if c.length() < 1e-6 { -x } else { c.normalize() }
    };
    for i in 0..5 {
        let p = rays[i];
        let k = i + 1;
        g.joint(&format!("mc{k}.l"), "carpus.l", p[0]);
        g.joint(&format!("pp{k}.l"), &format!("mc{k}.l"), p[1]);
        if i > 0 {
            g.joint(&format!("mp{k}.l"), &format!("pp{k}.l"), p[2]);
            g.joint(&format!("dp{k}.l"), &format!("mp{k}.l"), p[3]);
        } else {
            g.joint("dp1.l", "pp1.l", p[2]);
        }
    }
    g.joint("femur.l", "pelvis", f.hip);
    g.joint("patella.l", "femur.l", f.knee.0);
    g.joint("tibia.l", "femur.l", f.knee.0);
    g.joint("talus.l", "tibia.l", f.ankle.0);
    g.joint("foot.l", "talus.l", head("LeftFoot").lerp(head("Calcaneus.l"), 0.6));
    let toes = ["1st", "2d", "3d", "4t", "5th"];
    let toes2 = ["1st", "2d", "3d", "4th", "5th"];
    for i in 0..5 {
        let pp = if i == 1 { "LeftToeBase".to_string() } else { format!("Proximal phalanx of foot-{} finger.l", toes[i]) };
        let dp = if i == 0 { "Distal phalanx of foot-1st finger.l".to_string() } else { format!("Middle phalanx of foot-{} finger.l", toes2[i]) };
        g.joint(&format!("tp{}.l", i + 1), "foot.l", head(&pp));
        g.joint(&format!("td{}.l", i + 1), &format!("tp{}.l", i + 1), head(&dp));
    }

    // Spine. Shares per level follow White & Panjabi, Clinical Biomechanics of the Spine.
    let level = |names: &[&str], w: &[f32], a: Vec3| -> Vec<(String, Vec3, f32)> {
        let s: f32 = w.iter().sum();
        names.iter().zip(w).map(|(n, w)| (n.to_string(), a, w / s)).collect()
    };
    let neck = ["skull", "C1", "C2", "C3", "C4", "C5", "C6", "C7"];
    let trunk: Vec<&str> = SPINE[..17].to_vec();
    let add = |g: &mut Rig, name: &str, lo: f32, hi: f32, v: Vec<(String, Vec3, f32)>| {
        let d: Vec<(&str, Vec3, f32)> = v.iter().map(|(n, a, k)| (n.as_str(), *a, *k)).collect();
        g.dof(name, lo, hi, &d);
    };
    // C0-1, C1-2, C2-3 ... C7-T1
    add(&mut g, "neck.flex", -60.0, 50.0, level(&neck, &[20., 14., 10., 15., 20., 20., 17., 9.], x));
    add(&mut g, "neck.side", -45.0, 45.0, level(&neck, &[6., 5., 10., 11., 11., 8., 7., 5.], -z));
    add(&mut g, "neck.turn", -75.0, 75.0, level(&neck, &[4., 38., 4., 7., 7., 7., 6., 2.], y));
    // L5-S1 up to T1-2
    let tf = [17., 16., 15., 14., 12., 12., 12., 9., 6., 6., 6., 5., 4., 4., 4., 4., 4.];
    let ts = [3., 6., 8., 6., 6., 8., 9., 6., 6., 6., 6., 6., 6., 6., 6., 6., 6.];
    let tr = [1., 2., 2., 2., 2., 2., 2., 3., 5., 7., 8., 8., 8., 8., 8., 8., 9.];
    add(&mut g, "trunk.flex", -30.0, 80.0, level(&trunk, &tf, x));
    add(&mut g, "trunk.side", -35.0, 35.0, level(&trunk, &ts, -z));
    add(&mut g, "trunk.turn", -40.0, 40.0, level(&trunk, &tr, y));
    g.dof("pelvis.tilt", -100.0, 100.0, &[("pelvis", x, 1.0)]);
    g.dof("pelvis.side", -40.0, 40.0, &[("pelvis", -z, 1.0)]);
    g.dof("pelvis.turn", -60.0, 60.0, &[("pelvis", y, 1.0)]);
    g.slide("pelvis.up", &[("pelvis", y)]);
    g.slide("pelvis.forward", &[("pelvis", z)]);
    g.slide("pelvis.left", &[("pelvis", x)]);
    g.dof("jaw.open", 0.0, 28.0, &[("jaw", x, 1.0)]);
    g.slide("jaw.glide", &[("jaw", Vec3::new(0.0, -0.004, 0.009))]);
    g.slide("swallow", &[("hyoid", Vec3::new(0.0, 0.014, 0.006)), ("larynx", Vec3::new(0.0, 0.018, 0.003))]);
    // The strap muscles can draw both a little lower than they rest
    g.dofs.last_mut().unwrap().min = -0.3;

    // Breathing: upper ribs swing like a pump handle, lower ribs like a bucket handle.
    let mut inhale: Vec<Drive> = vec![];
    for i in 1..=12 {
        let t = (i as f32 - 1.0) / 11.0;
        let axis = Vec3::new(-(1.0 - 0.75 * t), 0.0, 0.35 + 0.65 * t).normalize();
        let deg: f32 = [3.0, 4.0, 4.6, 5.2, 5.8, 6.2, 6.6, 6.8, 6.6, 6.0, 4.5, 3.0][i - 1];
        inhale.push(Drive { j: g.idx[&format!("rib{i}.l")], a: axis.to_array(), k: deg.to_radians(), t: false });
    }
    let right: Vec<Drive> = inhale.clone();
    inhale.push(Drive { j: g.idx["sternum"], a: [0.0, 0.0065, 0.0125], k: 1.0, t: true });
    inhale.push(Drive { j: g.idx["diaphragm"], a: [0.0, -0.034, 0.004], k: 1.0, t: true });
    let breathe = g.dofs.len();
    g.dofs.push(Dof { name: "breathe".into(), min: -0.35, max: 1.0, d: inhale });

    // Shoulder girdle
    let sp = Vec3::new(-(35f32.to_radians().sin()), 0.0, 35f32.to_radians().cos());
    let lat = Vec3::new(35f32.to_radians().cos(), 0.0, 35f32.to_radians().sin());
    g.dof("clavicle.lift.l", -10.0, 40.0, &[("clavicle.l", z, 1.0)]);
    g.dof("clavicle.forward.l", -25.0, 25.0, &[("clavicle.l", -y, 1.0)]);
    g.dof("clavicle.roll.l", 0.0, 40.0, &[("clavicle.l", -(ac - sc), 1.0)]);
    g.dof("scapula.up.l", -20.0, 60.0, &[("scapula.l", sp, 1.0)]);
    g.dof("scapula.tilt.l", -15.0, 30.0, &[("scapula.l", -lat, 1.0)]);
    g.dof("scapula.in.l", -20.0, 30.0, &[("scapula.l", -y, 1.0)]);
    // Glenohumeral. Order matters: the engine applies later DOFs first (closest to the bone).
    g.dof("shoulder.across.l", -45.0, 130.0, &[("humerus.l", -y, 1.0)]);
    g.dof("shoulder.out.l", -30.0, 180.0, &[("humerus.l", z, 1.0)]);
    g.dof("shoulder.forward.l", -60.0, 180.0, &[("humerus.l", -x, 1.0)]);
    g.dof("shoulder.twist.l", -90.0, 80.0, &[("humerus.l", f.elbow.0 - f.shoulder, 1.0)]);
    g.dof("elbow.flex.l", 0.0, 145.0, &[("ulna.l", -f.elbow.1, 1.0)]);
    g.dof("forearm.pronate.l", 0.0, 160.0, &[("radius.l", us - rh, 1.0)]);
    g.dof("wrist.flex.l", -70.0, 75.0, &[("carpus.l", -x, 1.0)]);
    g.dof("wrist.radial.l", -30.0, 20.0, &[("carpus.l", z, 1.0)]);
    for i in 1..5 {
        let k = i + 1;
        let a = flex_axis(&rays[i], i);
        let (mc, pp, mp, dp) = (format!("mc{k}.l"), format!("pp{k}.l"), format!("mp{k}.l"), format!("dp{k}.l"));
        let mk = [0.0, 0.0, 0.0, 0.06, 0.12][i];
        g.dof(&format!("finger{k}.mcp.l"), -30.0, 90.0, &[(&mc, a, mk), (&pp, a, 1.0 - mk)]);
        g.dof(&format!("finger{k}.ip.l"), -10.0, 105.0, &[(&mp, a, 1.0), (&dp, a, 0.66)]);
        let spread = [0.0, -1.0, 0.0, 0.8, 1.5][i];
        if spread != 0.0 {
            let d = (rays[i][2] - rays[i][1]).normalize();
            g.dof(&format!("finger{k}.spread.l"), -10.0, 15.0, &[(&pp, d.cross(a), spread)]);
        }
    }
    let ta = flex_axis(&rays[0], 0);
    let td = (rays[0][1] - rays[0][0]).normalize();
    g.dof("thumb.mcp.l", -10.0, 55.0, &[("pp1.l", ta, 1.0)]);
    g.dof("thumb.ip.l", -15.0, 80.0, &[("dp1.l", ta, 1.0)]);
    g.dof("thumb.flex.l", -20.0, 40.0, &[("mc1.l", ta, 1.0)]);
    g.dof("thumb.palmar.l", -10.0, 45.0, &[("mc1.l", ta.cross(td), 1.0)]);
    g.dof("thumb.roll.l", 0.0, 50.0, &[("mc1.l", td, 1.0)]);

    // Lower limb
    // Flexion about the pelvis, then abduction, then rotation about the thigh (Grood & Suntay 1983)
    g.dof("hip.flex.l", -25.0, 125.0, &[("femur.l", -x, 1.0)]);
    g.dof("hip.out.l", -30.0, 50.0, &[("femur.l", z, 1.0)]);
    g.dof("hip.twist.l", -45.0, 40.0, &[("femur.l", f.knee.0 - f.hip, 1.0)]);
    g.dof("knee.flex.l", 0.0, 145.0, &[("tibia.l", f.knee.1, 1.0), ("patella.l", f.knee.1, 0.62)]);
    g.dof("knee.twist.l", -25.0, 35.0, &[("tibia.l", -y, 1.0)]);
    g.dof("ankle.dorsiflex.l", -50.0, 25.0, &[("talus.l", -f.ankle.1, 1.0)]);
    // Subtalar axis: 42 degrees up, 23 degrees medial of the foot's long axis (Isman & Inman 1969).
    let (u, m) = (42f32.to_radians(), 23f32.to_radians());
    let st = Vec3::new(-m.sin() * u.cos(), u.sin(), m.cos() * u.cos());
    g.dof("foot.invert.l", -18.0, 32.0, &[("foot.l", -st, 1.0)]);
    let tp: Vec<String> = (1..=5).map(|i| format!("tp{i}.l")).collect();
    let tdn: Vec<String> = (1..=5).map(|i| format!("td{i}.l")).collect();
    // At the ball of the foot, then within the toes
    let toes = |j: &[String], k: f32| j.iter().map(|j| (j.clone(), x, k)).collect::<Vec<_>>();
    let mut add = |name: &str, lo: f32, hi: f32, v: Vec<(String, Vec3, f32)>| g.dof(name, lo, hi, &v.iter().map(|(j, a, k)| (j.as_str(), *a, *k)).collect::<Vec<_>>());
    add("toe1.flex.l", -65.0, 40.0, toes(&tp[..1], 1.0));
    add("toes.flex.l", -55.0, 40.0, toes(&tp[1..], 1.0));
    add("toe1.curl.l", -10.0, 60.0, toes(&tdn[..1], 1.0));
    add("toes.curl.l", -10.0, 60.0, toes(&tdn[1..], 1.0));

    g.mirror_right();
    let br: Vec<Drive> = right
        .iter()
        .map(|d| Drive { j: g.idx[&mirror(&g.joints[d.j].name)], a: [d.a[0], -d.a[1], -d.a[2]], k: d.k, t: false })
        .collect();
    g.dofs[breathe].d.extend(br);
    g
}
