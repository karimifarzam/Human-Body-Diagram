//! Which system a structure belongs to, how it shades, and which bones may move it.
use crate::rig::{self, Rig, SPINE};

pub const SYS: [&str; 13] =
    ["bone", "joint", "muscle", "fascia", "heart", "brain", "organ", "lymph", "skin", "patch", "artery", "vein", "nerve"];

pub fn sys(k: &str) -> usize {
    SYS.iter().position(|s| *s == k).unwrap()
}

pub mod mat {
    pub const BONE: u8 = 0;
    pub const MUSCLE: u8 = 1;
    pub const LIGAMENT: u8 = 2;
    pub const FASCIA: u8 = 3;
    pub const ARTERY: u8 = 4;
    pub const VEIN: u8 = 5;
    pub const NERVE: u8 = 6;
    pub const BRAIN: u8 = 7;
    pub const ORGAN: u8 = 8;
    pub const LUNG: u8 = 9;
    pub const SKIN: u8 = 10;
    pub const LYMPH: u8 = 11;
    pub const GUT: u8 = 12;
    pub const GLAND: u8 = 13;
    pub const HEART: u8 = 14;
    pub const EYE: u8 = 15;
    pub const CARTILAGE: u8 = 16;
    pub const TOOTH: u8 = 17;
    pub const BURSA: u8 = 18;
    /// Transparent tissue of the eye
    pub const CLEAR: u8 = 19;
}

const VEINY: [&str; 6] = ["vein", "vena", "sinus", "venous", "veins", "Vein"];

pub fn classify(key: &str, name: &str, path: &[String], curve: bool) -> (usize, u8) {
    let has = |l: &[&str]| l.iter().any(|w| name.contains(w));
    let under = |w: &str| path.iter().any(|p| p.contains(w));
    match key {
        "1" => {
            if has(&["molar", "incisor", "canine", "Upper ", "Lower "]) && has(&["molar", "incisor", "canine"]) {
                (sys("bone"), mat::TOOTH)
            } else if has(&["artilage"]) {
                (sys("bone"), mat::CARTILAGE)
            } else {
                (sys("bone"), mat::BONE)
            }
        }
        "2" => (sys("patch"), mat::LIGAMENT),
        "3" => {
            if has(&["disc", "Nucleus", "meniscus", "labrum", "cartilage", "symphysis"]) {
                (sys("joint"), mat::CARTILAGE)
            } else if has(&["capsule", "membrane", "Frenula"]) {
                (sys("joint"), mat::FASCIA)
            } else if has(&["fat pad"]) {
                (sys("joint"), mat::GLAND)
            } else {
                (sys("joint"), mat::LIGAMENT)
            }
        }
        "4" => {
            if has(&["ursa"]) {
                (sys("fascia"), mat::BURSA)
            } else if has(&["sheath"]) {
                (sys("fascia"), mat::BURSA)
            } else if has(&["ascia", "septum", "arch of"]) && !has(&["fasciae latae", "Posterior layer of thoracolumbar"]) {
                (sys("fascia"), mat::FASCIA)
            } else if has(&["poneurosis", "igament", "etinaculum", "Linea", "tract", "endon", "tarsus", "ring", "Trochlea", "Posterior layer"]) {
                (sys("muscle"), mat::LIGAMENT)
            } else {
                (sys("muscle"), mat::MUSCLE)
            }
        }
        "5" => {
            if curve {
                let pulmonary = under("ulmonary") || has(&["of left lung", "of right lung", "ulmonary"]);
                let vein = VEINY.iter().any(|w| name.contains(w)) || under("veins") || under("Veins");
                // Colour follows oxygenation convention per vessel class; flow direction is separate.
                let _ = pulmonary;
                if vein { (sys("vein"), mat::VEIN) } else { (sys("artery"), mat::ARTERY) }
            } else if has(&["sinus", "venous"]) {
                (sys("vein"), mat::VEIN)
            } else if has(&["artery"]) {
                (sys("artery"), mat::ARTERY)
            } else {
                (sys("heart"), if has(&["eaflet"]) { mat::LIGAMENT } else { mat::HEART })
            }
        }
        "6" => (sys("lymph"), if name == "Spleen" { mat::ORGAN } else if has(&["thymus"]) { mat::GLAND } else { mat::LYMPH }),
        "7" => {
            if curve || has(&["Ganglia of sympathetic", "Spinal ganglion"]) {
                (sys("nerve"), mat::NERVE)
            } else if under("eye") || has(&["yeball", "Cornea", "Lens", "Retina", "Sclera", "Iris", "Vitreous", "acrimal", "Suspensory", "Auditory tube"]) {
                (sys("brain"), if has(&["acrimal"]) { mat::GLAND } else if has(&["Cornea", "Lens", "Vitreous", "Anterior chamber"]) { mat::CLEAR } else { mat::EYE })
            } else if has(&["dura", "Falx", "Tentorium"]) {
                (sys("brain"), mat::FASCIA)
            } else {
                (sys("brain"), mat::BRAIN)
            }
        }
        "8" => {
            let m = if has(&["lung"]) && !curve {
                mat::LUNG
            } else if has(&["colon", "Jejunum", "Duodenum", "taenia", "ppendix", "Stomach", "stomach", "Oesophagus", "ntestin"]) {
                mat::GUT
            } else if has(&["omentum", "Mesocolon", "Meso-", "Pleura"]) {
                mat::FASCIA
            } else if has(&["gland", "Pancreas", "hypophysis", "Thyroid"]) {
                mat::GLAND
            } else if has(&["ronchus", "Trachea", "piglottis"]) {
                mat::CARTILAGE
            } else {
                mat::ORGAN
            };
            (sys("organ"), m)
        }
        _ => (sys("skin"), mat::SKIN),
    }
}

/// Other names whose attachment patches also belong to this muscle (shared tendons).
pub fn patch_alias(name: &str) -> &'static [&'static str] {
    let h = |w: &str| name.contains(w);
    if h("biceps brachii") { &["Biceps brachii muscle"] }
    else if h("biceps femoris") { &["Biceps femoris muscle"] }
    else if h("triceps brachii") { &["Triceps brachii muscle"] }
    else if h("gastrocnemius") || h("Soleus") || h("Calcaneal tendon") { &["Triceps surae muscle"] }
    else if h("Vastus") || h("Rectus femoris") { &["Quadriceps femoris muscle"] }
    else if h("deltoid muscle") { &["Deltoid muscle"] }
    else if h("pectoralis major") { &["Pectoralis major muscle"] }
    else if h("adductor pollicis") { &["Adductor pollicis"] }
    else if h("pronator teres") { &["Pronator teres", "Common flexor tendon"] }
    else if h("extensor carpi ulnaris") { &["Extensor carpi ulnaris", "Common extensor tendon"] }
    else if h("flexor carpi ulnaris") { &["Flexor carpi ulnaris", "Common flexor tendon"] }
    else if h("flexor digitorum superficialis") { &["Flexor digitorum superficialis", "Common flexor tendon"] }
    else if h("Flexor carpi radialis") || h("Palmaris longus") { &["Common flexor tendon"] }
    else if h("Extensor carpi radialis brevis") || h("Extensor digitorum") && !h("longus") && !h("brevis") || h("Extensor digiti minimi") { &["Common extensor tendon"] }
    else if h("Psoas major") || h("Iliacus") { &["Iliopsoas muscle"] }
    else if h("lateral pterygoid") { &["Lateral pterygoid muscle"] }
    else if h("masseter") { &["Masseter"] }
    else if h("Pubococcygeus") || h("Iliococcygeus") || h("Pubo-analis") { &["Levator ani"] }
    else if h("Iliocostalis lumborum") || h("Longissimus thoracis") { &["Erector spinae"] }
    else if h("gemellus") || h("Obturator internus") { &["Trochanteric insertion"] }
    else { &[] }
}

pub enum Bind {
    /// Rigid to one joint
    Rigid(usize),
    /// Inverse distance to these joints' bones
    Near(Vec<usize>),
    /// Origin set → insertion set along the harmonic coordinate
    Span,
    /// Choose from the nearest compatible joints
    Auto,
    Diaphragm,
}

/// Attachments the source mislabels or leaves out, as joints at the origin and at the insertion.
/// `spine` stands for any vertebra, the skull or the pelvis, and also takes in the edge of the
/// muscle that runs along the midline.
pub fn ends(name: &str, side: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (o, e): (&[&str], &[&str]) = match name {
        "Descending part of trapezius muscle" => (&["spine"], &["clavicle.l", "scapula.l"]),
        "Transverse part of trapezius muscle" | "Ascending part of trapezius muscle" | "Rhomboid major muscle" | "Rhomboid minor muscle" => (&["spine"], &["scapula.l"]),
        "Latissimus dorsi muscle" => (&["spine"], &["humerus.l"]),
        "Sternocostal head of pectoralis major muscle" => (&["sternum", "rib2.l", "rib3.l", "rib4.l", "rib5.l", "rib6.l", "rib7.l"], &["humerus.l"]),
        "Rectus abdominis muscle" => (&["pelvis"], &["rib5.l", "rib6.l", "rib7.l", "sternum"]),
        "External abdominal oblique muscle" => (&["rib5.l", "rib6.l", "rib7.l", "rib8.l", "rib9.l", "rib10.l", "rib11.l", "rib12.l"], &["pelvis"]),
        "Internal abdominal oblique muscle" => (&["pelvis"], &["rib10.l", "rib11.l", "rib12.l"]),
        "Psoas major muscle" => (&["T12", "L1", "L2", "L3", "L4", "L5"], &["femur.l"]),
        "Short head of biceps brachii" => (&["scapula.l"], &["radius.l"]),
        "Lateral pterygoid muscle" | "Inferior head of lateral pterygoid muscle" | "Superior head of lateral pterygoid muscle" => (&["skull"], &["jaw"]),
        "Dorsal interossei muscles of hand" => (&["mc1.l", "mc2.l", "mc3.l", "mc4.l", "mc5.l"], &["pp2.l", "pp3.l", "pp4.l"]),
        "Palmar interossei muscles" => (&["mc2.l", "mc4.l", "mc5.l"], &["pp2.l", "pp4.l", "pp5.l"]),
        "Lumbrical muscles of foot" => (&["foot.l"], &["tp2.l", "tp3.l", "tp4.l", "tp5.l"]),
        "Flexor digitorum brevis muscle" => (&["foot.l"], &["td2.l", "td3.l", "td4.l", "td5.l"]),
        "Oblique head of adductor hallucis" | "Transverse head of adductor hallucis" => (&["foot.l"], &["tp1.l"]),
        "Medial head of gastrocnemius" | "Lateral head of gastrocnemius" => (&["femur.l"], &["tibia.l"]),
        "Soleus muscle" => (&["tibia.l"], &["foot.l"]),
        "Tensor fasciae latae" => (&["pelvis"], &["femur.l"]),
        _ => return None,
    };
    let f = |v: &[&str]| v.iter().map(|j| if side == "r" { j.replace(".l", ".r") } else { j.to_string() }).collect();
    Some((f(o), f(e)))
}

/// Muscles that stop short of the bone because a shared tendon carries on, and what they join.
pub const TAILS: [(&str, &str); 8] = [
    ("Short head of biceps brachii", "Long head of biceps brachii"),
    ("Radial head of flexor digitorum superficialis", "Humero-ulnar head of flexor digitorum superficialis"),
    ("Ulnar head of flexor carpi ulnaris", "Humeral head of flexor carpi ulnaris"),
    ("Medial head of gastrocnemius", "Calcaneal tendon"),
    ("Lateral head of gastrocnemius", "Calcaneal tendon"),
    ("Soleus muscle", "Calcaneal tendon"),
    ("Tensor fasciae latae", "Iliotibial tract"),
    ("Extensor digitorum longus", "Tendon of extensor digitorum longus"),
];

pub fn bind(sys_k: &str, name: &str, side: &str, path: &[String], rig: &Rig) -> Bind {
    let j = |n: &str| rig.idx[n];
    let has = |l: &[&str]| l.iter().any(|w| name.contains(w));
    let under = |w: &str| path.iter().any(|p| p.contains(w));
    let spine = |r: std::ops::Range<usize>| SPINE[r].iter().map(|v| j(v)).collect::<Vec<_>>();
    let ribs = |a: usize, b: usize| -> Vec<usize> { (a..=b).flat_map(|i| [j(&format!("rib{i}.l")), j(&format!("rib{i}.r"))]).collect() };
    let join = |v: Vec<Vec<usize>>| v.concat();
    match sys_k {
        "bone" => {
            if let Some(r) = rig::cartilage_rib(name) {
                let r = j(&format!("rib{r}.{}", if side.is_empty() { "l" } else { side }));
                return Bind::Near(vec![r, j("sternum")]);
            }
            Bind::Rigid(j(&rig::bone_joint(name, side).unwrap()))
        }
        "brain" => {
            let cord = under("pinal cord") || under("Spinal") || has(&["spinal", "Spinal", "fasciculus", "horn", "Central canal", "tract", "Nucleus proprius", "Intermedi", "Lateral intermediate"]);
            if cord && !has(&["Optic", "optic", "solitary"]) {
                Bind::Near(join(vec![spine(0..24), vec![j("skull")]]))
            } else {
                Bind::Rigid(j("skull"))
            }
        }
        "heart" => Bind::Near(vec![j("T8"), j("diaphragm"), j("sternum")]),
        "muscle" => {
            if name == "Diaphragm" {
                return Bind::Diaphragm;
            }
            const PULL: [&str; 32] = [
                "trapezius", "Rhomboid", "Levator scapulae", "Serratus anterior", "Pectoralis minor", "Latissimus", "pectoralis major", "Subclavius",
                "Sternocleidomastoid", "Omohyoid", "Teres major muscle", "Teres minor", "Infraspinatus", "Supraspinatus", "Subscapularis", "deltoid muscle",
                "Coracobrachialis", "Gluteus", "Piriformis muscle", "gemellus", "Obturator", "Quadratus femoris", "Pectineus", "Adductor brevis",
                "Adductor longus", "Adductor magnus", "Adductor minimus", "Iliacus muscle", "Psoas major", "Tensor fasciae", "Rectus femoris", "Coracobrachial",
            ];
            if has(&PULL) && !has(&["ursa"]) {
                return Bind::Span;
            }
            if has(&["ntercostal", "Transversus thoracis"]) {
                return Bind::Near(join(vec![ribs(1, 12), vec![j("sternum")]]));
            }
            if has(&["abdominal oblique", "abdominis", "Linea alba", "Pyramidalis"]) {
                return Bind::Near(join(vec![ribs(5, 12), vec![j("sternum"), j("pelvis")], spine(0..5)]));
            }
            if has(&["Iliocost", "Longissimus", "pinalis", "Multifidus", "Rotatores", "nterspinales", "ntertransvers", "Splenius", "Longus co", "Longus ca", "Scalenus", "Levatores", "Quadratus lumborum", "Serratus posterior", "Obliquus", "capitis muscle", "thoracolumbar"]) {
                let mut v = join(vec![spine(0..24), vec![j("skull"), j("pelvis")]]);
                if has(&["Iliocost", "Longissimus thoracis", "Levatores", "Serratus posterior", "Scalenus", "Quadratus lumborum"]) {
                    v.extend(ribs(1, 12));
                }
                return Bind::Near(v);
            }
            if ["Facial", "Laryngeal", "Masticatory", "Epicranius", "hyoid", "Pharyngeal", "tongue", "Digastric", "ocular", "palate"].iter().any(|w| under(w)) || name == "Platysma" {
                let mut v = vec![j("skull"), j("jaw"), j("hyoid"), j("larynx"), j("sternum"), j("C3"), j("C5")];
                if name == "Platysma" {
                    v.extend([j("clavicle.l"), j("clavicle.r")]);
                }
                return Bind::Near(v);
            }
            if under("Levator ani") || under("Pelvic diaphragm") || under("Perineal") {
                return Bind::Rigid(j("pelvis"));
            }
            Bind::Near(vec![]) // origin ∪ insertion ∪ bones bridged in between
        }
        "organ" | "lymph" if !under("limb") && !under("inguinal") && !under("opliteal") && !under("xillary") && !under("ubital") => {
            if has(&["Tongue", "Gingiva", "alivary", "ublingual", "ubmandibular"]) {
                Bind::Near(vec![j("jaw"), j("skull")])
            } else if under("head") || has(&["Parotid", "nasal", "Nasoph", "alate", "hypophysis", "Pineal", "onsil"]) {
                Bind::Rigid(j("skull"))
            } else if has(&["Liver", "Stomach", "stomach", "Spleen", "Gallbladder", "bile", "Bile", "hepatic", "lobe of"]) {
                let mut v = join(vec![spine(4..15), vec![j("diaphragm")]]);
                if has(&["lobe of"]) {
                    v.extend(ribs(2, 9));
                }
                Bind::Near(v)
            } else {
                Bind::Auto
            }
        }
        _ => Bind::Auto,
    }
}

/// Coarse position along the limb chain, used to stop the arm from dragging the ribcage.
pub fn zone(name: &str) -> (char, i32) {
    let (b, s) = match name.rsplit_once('.') {
        Some((b, s)) => (b, s.chars().next().unwrap()),
        None => (name, '-'),
    };
    let z = match b {
        "clavicle" | "scapula" => 1,
        "humerus" => 2,
        "ulna" | "radius" => 3,
        "carpus" => 4,
        "femur" | "patella" => 11,
        "tibia" => 12,
        "talus" | "foot" => 13,
        _ if b.starts_with("mc") => 5,
        _ if b.starts_with("pp") => 6,
        _ if b.starts_with("mp") => 7,
        _ if b.starts_with("dp") => 8,
        _ if b.starts_with("tp") => 14,
        _ if b.starts_with("td") => 15,
        _ => return ('-', if b == "pelvis" { 10 } else { 0 }),
    };
    (s, z)
}

pub fn compatible(a: &str, b: &str) -> bool {
    let ((sa, za), (sb, zb)) = (zone(a), zone(b));
    if sa != '-' && sb != '-' && sa != sb {
        return false;
    }
    let digit = |n: &str| n.split('.').next().unwrap().chars().last().filter(|c| c.is_ascii_digit());
    if za >= 6 && za <= 8 && zb >= 6 && zb <= 8 || za >= 14 && zb >= 14 {
        if digit(a) != digit(b) {
            return false;
        }
    }
    let (lo, hi) = (za.min(zb), za.max(zb));
    match (lo, hi) {
        (0, 0..=2) | (0, 10) | (10, 10..=11) => true,
        (0, 11) => false,
        _ if lo >= 1 && hi <= 8 => hi - lo <= 1 || (lo == 3 && hi == 5),
        _ if lo >= 11 => hi - lo <= 1,
        _ => false,
    }
}
