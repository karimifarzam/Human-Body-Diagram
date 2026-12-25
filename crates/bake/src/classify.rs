//! Which system a structure belongs to, how it shades, and which bones may move it.
use crate::rig::{self, Rig, SPINE};

/// `fascia` is the sheet under the skin; the ones between the muscles, with bursae and tendon sheaths, are `deep`
pub const SYS: [&str; 15] =
    ["bone", "joint", "muscle", "fascia", "fat", "deep", "heart", "brain", "organ", "lymph", "skin", "patch", "artery", "vein", "nerve"];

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
    /// The sheet under the skin, with what lies below shining through
    pub const FILM: u8 = 20;
    /// Lymph vessels under the skin
    pub const LYMPHATIC: u8 = 21;
    /// Lymph vessels inside the body, with trunks and ducts
    pub const DUCT: u8 = 22;
    /// Fat between the skin and the fascia
    pub const FAT: u8 = 23;
}

const VEINY: [&str; 6] = ["vein", "vena", "sinus", "venous", "veins", "Vein"];
/// One sheet over the whole palm and the band across it: they would hide every small muscle of the hand
const PALM: [&str; 2] = ["Palmar aponeurosis", "Superficial transverse metacarpal"];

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
                (sys("deep"), mat::BURSA)
            } else if has(&["sheath"]) {
                (sys("deep"), mat::BURSA)
            } else if has(&["ascia", "septum", "arch of"]) && !has(&["fasciae latae", "Posterior layer of thoracolumbar"]) {
                (sys("deep"), mat::FASCIA)
            } else if has(&PALM) {
                (sys("deep"), mat::LIGAMENT)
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
    /// Along its own track, see `track`
    Track(Track),
    /// Origin set to insertion set along the fibres. Right for muscles that hug a ball joint: turning
    /// about its centre keeps every fibre at its distance from it. The insertion has taken over by
    /// this share of the way.
    Hug(f32),
    /// Choose from the nearest compatible joints
    Auto,
    Diaphragm,
    /// A ligament from one bone to another: a taut band with a track of its own
    Strap(Track, usize, usize),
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
        "Psoas major" => (&["T12", "L1", "L2", "L3", "L4", "L5"], &["femur.l"]),
        "Short head of biceps brachii" => (&["scapula.l"], &["radius.l"]),
        "Short head of biceps femoris" => (&["femur.l"], &["tibia.l"]),
        "Oblique head of adductor pollicis" | "Transverse head of adductor pollicis" => (&["carpus.l", "mc2.l", "mc3.l"], &["pp1.l"]),
        "Lateral pterygoid muscle" | "Inferior head of lateral pterygoid muscle" | "Superior head of lateral pterygoid muscle" => (&["skull"], &["jaw"]),
        "Dorsal interossei muscles of hand" => (&["mc1.l", "mc2.l", "mc3.l", "mc4.l", "mc5.l"], &["pp2.l", "pp3.l", "pp4.l"]),
        "Palmar interossei muscles" => (&["mc2.l", "mc4.l", "mc5.l"], &["pp2.l", "pp4.l", "pp5.l"]),
        "Lumbrical muscles of foot" => (&["foot.l"], &["tp2.l", "tp3.l", "tp4.l", "tp5.l"]),
        "Flexor digitorum brevis muscle" => (&["foot.l"], &["td2.l", "td3.l", "td4.l", "td5.l"]),
        "Oblique head of adductor hallucis" | "Transverse head of adductor hallucis" => (&["foot.l"], &["tp1.l"]),
        "Medial head of gastrocnemius" | "Lateral head of gastrocnemius" => (&["femur.l"], &["tibia.l"]),
        "Calcaneal tendon" => (&["tibia.l"], &["foot.l"]),
        "Iliotibial tract" => (&["pelvis"], &["tibia.l"]),
        "Soleus muscle" => (&["tibia.l"], &["foot.l"]),
        "Tensor fasciae latae" => (&["pelvis"], &["femur.l"]),
        "Rectus femoris muscle" => (&["pelvis"], &["tibia.l"]),
        _ => return None,
    };
    let f = |v: &[&str]| v.iter().map(|j| if side == "r" { j.replace(".l", ".r") } else { j.to_string() }).collect();
    Some((f(o), f(e)))
}

/// Attachment areas that the source marks as the wrong end of their muscle: an origin where every textbook has the
/// insertion, or the other way round
pub fn turned(name: &str, bone: &str) -> bool {
    match name {
        "Frontalis muscle" | "Procerus muscle" | "Nasalis muscle" | "Mentalis muscle" | "Anterior belly of digastric muscle" | "Thyrohyoid muscle" => true,
        "Scalenus anterior muscle" | "Scalenus medius muscle" | "Scalenus posterior muscle" | "Longus capitis muscle" => true,
        "Rectus anterior capitis muscle" | "Rectus lateralis capitis muscle" | "Rectus posterior major capitis muscle" | "Rectus posterior minor capitis muscle" => true,
        "Obliquus superior capitis muscle" | "Obliquus inferior capitis muscle" => true,
        "Serratus anterior muscle" | "Pectoralis minor muscle" | "Subclavius muscle" | "Sternocostal head of pectoralis major muscle" => true,
        "Ascending part of trapezius muscle" | "Transverse part of trapezius muscle" | "Descending part of trapezius muscle" => true,
        "Short head of biceps femoris" | "Transverse head of adductor hallucis" | "(Opponens digiti minimi muscle of foot)" => true,
        "External abdominal oblique muscle" => bone.starts_with("Hip bone"),
        "Internal abdominal oblique muscle" => !bone.starts_with("Hip bone"),
        "Latissimus dorsi muscle" => bone.starts_with("Scapula"),
        "Adductor pollicis" => bone.starts_with("Capitate"),
        "Rectus abdominis muscle" => bone.contains("fifth rib"),
        _ => false,
    }
}

/// Muscles without attachment areas in the source: which way their origin lies from their insertion
pub const ORIGIN: [(&str, [f32; 3]); 19] = [
    ("Risorius muscle", [1.0, 0.0, -1.0]),
    ("Platysma", [0.0, -1.0, 0.0]),
    ("Medial rectus muscle", [0.0, 0.0, -1.0]),
    ("Posterior belly of digastric muscle", [0.0, 1.0, -1.0]),
    ("Stylohyoid muscle", [0.0, 1.0, 0.0]),
    ("Stylopharyngeus muscle", [0.0, 1.0, 0.0]),
    ("Palatopharyngeus muscle", [0.0, 1.0, 0.0]),
    ("Multifidus lumborum muscle", [0.0, -1.0, 0.0]),
    ("Multifidus thoracis muscle", [0.0, -1.0, 0.0]),
    ("Multifidus colli muscle", [0.0, -1.0, 0.0]),
    ("Rotatores", [0.0, -1.0, 0.0]),
    ("Interspinales colli muscles", [0.0, -1.0, 0.0]),
    ("Interspinales thoracis muscles", [0.0, -1.0, 0.0]),
    ("Interspinales lumborum muscles", [0.0, -1.0, 0.0]),
    ("Levatores longi costarum", [0.0, 1.0, 0.0]),
    ("Levatores breves costarum", [0.0, 1.0, 0.0]),
    ("Quadratus lumborum muscle", [0.0, -1.0, 0.0]),
    ("Pyramidalis muscle", [0.0, -1.0, 0.0]),
    ("Coccygeus muscle", [1.0, 0.0, 0.0]),
];

/// How a muscle runs from its origin to its insertion. Its two ends are pinned to the bones they grow
/// from; between them it is a cord that slides over whatever holds it.
#[derive(Clone, Copy, Default)]
pub struct Track {
    /// Bones it is held against on the way, each with how far along (0 origin, 1 insertion)
    pub via: &'static [(&'static str, f32)],
    /// The tendon that carries its far end instead of a bone
    pub onto: &'static str,
    /// A tendon with muscle above it: the bone behind that muscle, and how much higher it starts, in metres
    pub above: Option<(&'static str, f32)>,
    pub round: Round,
}

/// What a muscle slides over: it takes the shortest way round, or runs straight when nothing is in the way
#[derive(Clone, Copy, Default)]
pub enum Round {
    #[default]
    Nothing,
    /// The ball around the centre of this joint
    Joint(&'static str),
    /// The head of the humerus in its socket, which bars the way on the side of the shoulder blade
    Shoulder,
    /// The hip from behind, however far the thigh swings forward
    Hip,
    /// The knuckle of the middle finger from the back of the hand, however far the finger curls
    Knuckle,
    /// The rib cage, as a rounded body that moves with the middle of the chest
    Chest,
}

/// Parts of one sheet that must not split when it is pulled about: which strip a part is, and all three
pub fn sheet(name: &str) -> Option<(usize, [&'static str; 3])> {
    let all = ["Clavicular part of deltoid muscle", "Acromial part of deltoid muscle", "Scapular spinal part of deltoid muscle"];
    all.iter().position(|n| *n == name).map(|k| (k, all))
}

pub fn track(name: &str) -> Option<Track> {
    let has = |l: &[&str]| l.iter().any(|w| name.contains(w));
    if has(&["ursa", "ascia", "ligament"]) {
        return None;
    }
    let via = |via: &'static [(&'static str, f32)]| Some(Track { via, ..Default::default() });
    let onto = |onto: &'static str| Some(Track { onto, ..Default::default() });
    let round = |round: Round| Some(Track { round, ..Default::default() });
    use Round::{Chest, Joint, Shoulder};
    if has(&["deltoid muscle"]) {
        // The front and back parts hang from the shoulder girdle in front of and behind the joint
        let via: &[(&str, f32)] = if has(&["Clavicular"]) { &[("scapula.l", 0.36)] } else if has(&["spinal"]) { &[("scapula.l", 0.4)] } else { &[] };
        return Some(Track { via, round: Shoulder, ..Default::default() });
    }
    if has(&["Rhomboid", "Serratus anterior", "Latissimus", "pectoralis major", "Pectoralis minor", "Transverse part of trapezius", "Ascending part of trapezius"]) {
        return round(Chest);
    }
    if has(&["Semitendinosus", "Semimembranosus", "Long head of biceps femoris", "Gracilis"]) {
        return Some(Track { via: &[("femur.l", 0.45)], round: Joint("tibia.l"), ..Default::default() });
    }
    if has(&[
        "trapezius", "Levator scapulae", "Subclavius", "Sternocleidomastoid", "Teres major muscle", "Coracobrachialis",
        "Piriformis muscle", "gemellus", "Obturator externus", "Quadratus femoris", "Pectineus", "Adductor brevis", "Adductor longus", "Adductor magnus", "Adductor minimus",
    ]) {
        return via(&[]);
    }
    match name {
        "Omohyoid muscle" => via(&[("clavicle.l", 0.5)]),
        "Obturator internus" => via(&[("pelvis", 0.55)]),
        "Psoas major" => via(&[("pelvis", 0.66)]),
        "Iliacus muscle" => via(&[("pelvis", 0.6)]),
        "Rectus femoris muscle" => via(&[("patella.l", 0.84)]),
        "Sartorius muscle" => Some(Track { via: &[("femur.l", 0.5)], round: Joint("tibia.l"), ..Default::default() }),
        "Medial head of gastrocnemius" | "Lateral head of gastrocnemius" => Some(Track { onto: "Calcaneal tendon", round: Joint("tibia.l"), ..Default::default() }),
        "Soleus muscle" => onto("Calcaneal tendon"),
        "Calcaneal tendon" => Some(Track { above: Some(("tibia.l", 0.16)), ..Default::default() }),
        "Iliotibial tract" => via(&[("femur.l", 0.36), ("femur.l", 0.86)]),
        "Tensor fasciae latae" => onto("Iliotibial tract"),
        "Long head of triceps brachii" => round(Joint("ulna.l")),
        "Long head of biceps brachii" => via(&[("humerus.l", 0.2)]),
        "Short head of biceps brachii" => onto("Long head of biceps brachii"),
        _ => None,
    }
}

/// Which fibres stand for a muscle when its length is read
pub enum Fibres {
    All,
    /// The front half. In the broad muscles of the hip front and back pull in opposite directions,
    /// and the front is what their part in turning the thigh rests on.
    Front,
    /// The one of several bellies, or tendons, that goes to this bone
    To(&'static str),
}

/// Muscles whose surface follows the bones directly but whose length is read along a track.
pub fn ruler(name: &str) -> Option<(Track, Fibres)> {
    use Fibres::{All, Front, To};
    let over = |j: &'static str| Track { round: Round::Joint(j), ..Default::default() };
    let via = |via: &'static [(&'static str, f32)]| Track { via, ..Default::default() };
    Some(match name {
        "Gluteus medius muscle" | "Gluteus minimus muscle" => (over("femur.l"), Front),
        "Gluteus maximus muscle" => (Track { round: Round::Hip, ..Default::default() }, All),
        "Extensor digitorum" => (Track { via: &[("radius.l", 0.66), ("mc3.l", 0.88)], round: Round::Knuckle, ..Default::default() }, To("pp3.l")),
        "Dorsal interossei muscles of hand" | "Lumbrical muscles of hand" => (via(&[]), To("pp2.l")),
        "Palmar interossei muscles" => (via(&[]), To("pp5.l")),
        "Dorsal interossei muscles of foot" | "Lumbrical muscles of foot" => (via(&[]), To("tp2.l")),
        "Plantar interossei muscles" => (via(&[]), To("tp3.l")),
        "Infraspinatus muscle" | "Subscapularis muscle" | "Teres minor muscle" => (over("humerus.l"), All),
        "Superficial head of pronator teres" | "Deep head of pronator teres" | "Popliteus muscle" | "Anconeus muscle" | "Abductor digiti minimi of hand" => (via(&[]), All),
        "Inferior head of lateral pterygoid muscle" | "Superior head of lateral pterygoid muscle" | "Anterior belly of digastric muscle" => (via(&[]), All),
        "Flexor carpi radialis" => (via(&[("radius.l", 0.78)]), All),
        "Ulnar head of extensor carpi ulnaris" | "Humeral head of extensor carpi ulnaris" => (via(&[("ulna.l", 0.8)]), All),
        _ => return None,
    })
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
            if let Some(t) = track(name) {
                return Bind::Track(t);
            }
            if has(&["Infraspinatus", "Supraspinatus", "Subscapularis", "Teres minor", "Gluteus"]) && !has(&["ursa"]) {
                return Bind::Hug(if has(&["Gluteus maximus"]) { 0.8 } else { 1.0 });
            }
            // They pass the kneecap and go on to the shin
            if has(&["Vastus"]) {
                return Bind::Near(["femur", "patella", "tibia"].iter().map(|b| j(&format!("{b}.{side}"))).collect());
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
        "joint" | "deep" => {
            let own = |b: &[&str]| b.iter().map(|n| rig.idx.get(&format!("{n}.{side}")).or_else(|| rig.idx.get(*n)).copied().unwrap()).collect::<Vec<_>>();
            let near = |b: &[&str]| Bind::Near(own(b));
            let on = |b: &str| Bind::Rigid(own(&[b])[0]);
            let strap = |a: &str, b: &str, round: Round| Bind::Strap(Track { round, ..Default::default() }, own(&[a])[0], own(&[b])[0]);
            // Clear of the thumb
            if has(&PALM) {
                return near(&["carpus", "mc2", "mc3", "mc4", "mc5", "pp2", "pp3", "pp4", "pp5"]);
            }
            if has(&["tibial collateral", "Fibular collateral", "cruciate", "Oblique popliteal"]) {
                strap("femur", "tibia", Round::Nothing)
            } else if has(&["iliofemoral", "Pubofemoral", "Ischiofemoral"]) {
                strap("pelvis", "femur", Round::Joint("femur.l"))
            } else if has(&["head of femur"]) {
                strap("pelvis", "femur", Round::Nothing)
            } else if has(&["glenohumeral ligament", "Coracohumeral"]) {
                strap("scapula", "humerus", Round::Joint("humerus.l"))
            } else if has(&["Ulnar collateral ligament", "Radial collateral ligament"]) && !has(&["wrist"]) {
                strap("humerus", "ulna", Round::Nothing)
            } else if has(&["Trapezoid ligament", "Conoid"]) {
                strap("clavicle", "scapula", Round::Nothing)
            } else if has(&["Costoclavicular"]) {
                strap("rib1", "clavicle", Round::Nothing)
            } else if has(&["Tibiocalcaneal", "Tibionavicular", "Calcaneofibular"]) {
                strap("tibia", "foot", Round::Nothing)
            } else if has(&["tibiotalar", "talofibular"]) {
                strap("tibia", "talus", Round::Nothing)
            } else if has(&["Meniscopatellar"]) {
                strap("tibia", "patella", Round::Nothing)
            } else if has(&["nfrapatellar fat", "Subcutaneous infrapatellar"]) {
                near(&["patella", "tibia"])
            } else if has(&["enisc", "Arcuate popliteal", "Popliteofibular", "Deep infrapatellar", "tuberosity of tibia"]) {
                on("tibia")
            } else if has(&["Glenoid labrum", "acromial bursa"]) {
                on("scapula")
            } else if has(&["Annular ligament of radius"]) {
                on("ulna")
            } else if has(&["cetabular"]) {
                on("pelvis")
            } else if has(&["Brachial fascia", "septum of arm"]) && !has(&["Ante"]) {
                near(&["humerus", "ulna"])
            } else if has(&["Deltoid fascia", "Subdeltoid"]) {
                near(&["clavicle", "scapula", "humerus"])
            } else if has(&["Clavipectoral"]) {
                near(&["clavicle", "scapula", "humerus", "rib1", "rib2", "rib3", "rib4"])
            } else if has(&["Pectoral fascia"]) {
                near(&["clavicle", "sternum", "rib1", "rib2", "rib3", "rib4", "rib5", "rib6"])
            } else if has(&["Investing abdominal", "Transversalis"]) {
                Bind::Near(join(vec![ribs(5, 12), vec![j("sternum"), j("pelvis")], spine(0..5)]))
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
