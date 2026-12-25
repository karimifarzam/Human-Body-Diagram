//! Tissue colours, chosen from fresh dissection and CT cinematic rendering, with the
//! atlas convention of red arteries, blue veins, yellow nerves and green lymph.
use glam::Vec3;

pub fn srgb(hex: u32) -> Vec3 {
    let f = |v: u32| {
        let c = (v & 255) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(f(hex >> 16), f(hex >> 8), f(hex))
}

pub fn colour(name: &str, mat: u8, flow: i32, id: usize) -> Vec3 {
    let has = |w: &[&str]| w.iter().any(|w| name.contains(w));
    let hex = match mat {
        0 => 0xD9C6A4,
        1 => 0x843A2D,
        14 => 0x7E3A31,
        2 => 0xDCCBB0,
        3 => 0xD9C3B4,
        18 => 0xC9BFB0,
        20 => 0xE2D5C6,
        23 => 0xEFC468,
        4 => if flow == 1 { 0x4A5C94 } else { 0xA8261F },
        5 => if flow == 3 { 0xBE2F28 } else if flow == 4 { 0x5A4E96 } else { 0x3E569C },
        6 => 0xE9CC6A,
        11 => if has(&["tonsil"]) { 0xC98A7A } else { 0x7DAA4C },
        21 => 0x86A860,
        22 => if has(&["ymphatic duct", "Thoracic duct", "Cisterna", "ymphatic trunk"]) { 0xD6DF9E } else { 0xA6C67A },
        15 => 0xF1ECE4,
        19 => 0xC4D6DC,
        16 => 0xBFD0D0,
        17 => 0xF0E8D8,
        10 => 0xC9977B,
        9 => 0xD9A49C,
        7 => match () {
            _ if has(&["dura", "Falx", "Tentorium"]) => 0xD8C9B4,
            _ if has(&["White matter", "tract", "fasciculus", "commissure", "callosum", "Fornix", "capsule", "peduncle", "Stria"]) => 0xEBDCC2,
            _ if has(&["ventricle", "Aqueduct", "Choroid"]) => 0x7FB2C4,
            _ if has(&["Pons", "Medulla", "Midbrain", "Pyramid of", "Olive"]) => 0xE0C6AA,
            _ if has(&["lobule", "Culmen", "Declive", "vermis", "Tonsil", "Flocculus", "Lingula"]) => 0xCF9E8D,
            _ if has(&["nucleus", "Putamen", "pallidus", "Thalamus", "thalamus", "Amygdal", "Hippocampus", "Red nuc", "horn"]) => 0xB98579,
            _ => 0xD8AC9F,
        },
        12 => match () {
            _ if has(&["colon", "taenia", "appendix", "Caecum", "Rectum", "Anal canal"]) => 0xCF9A82,
            _ if has(&["Oesoph"]) => 0xC98272,
            _ => 0xD98F7E,
        },
        13 => match () {
            _ if has(&["Pancreas"]) => 0xDDB07C,
            _ if has(&["Thyroid"]) => 0xA2453B,
            _ if has(&["Suprarenal"]) => 0xD9A851,
            _ if has(&["Adipose"]) => 0xEBCB82,
            _ if has(&["Glandular tissue"]) => 0xE0A08F,
            _ if has(&["Ovary"]) => 0xE0CBB8,
            _ => 0xD7A98A,
        },
        _ => match () {
            _ if has(&["Liver"]) => 0x7C3325,
            _ if has(&["Gallbladder"]) => 0x64813F,
            _ if has(&["Bile", "ancreatic duct"]) => 0x8C9A4B,
            _ if has(&["Kidney"]) => 0x8E3A2F,
            _ if has(&["Spleen"]) => 0x6A2A3B,
            _ if has(&["bronch", "Trachea"]) => 0xD8C6B2,
            _ if has(&["Tongue", "Uvula", "Gingiva", "palate", "pharynx", "Mucosa"]) => 0xC26B62,
            _ if has(&["Endometrium", "Canal of cervix"]) => 0xA23B38,
            _ if has(&["Fimbriae"]) => 0xCB7A72,
            _ if has(&["uterus", "uterine tube"]) => 0xD1907F,
            _ if has(&["Vagina"]) => 0xC67C74,
            _ if has(&["Clitoris", "vestibule"]) => 0xB4696A,
            _ if has(&["Lactiferous"]) => 0xEBDACB,
            _ if has(&["bladder", "Ureter", "rethra"]) => 0xD7A58F,
            _ if has(&["omentum", "esocolon", "appendix", "Pleura"]) => 0xE3C392,
            _ => 0xCB8E7C,
        },
    };
    let c = srgb(hex);
    if matches!(mat, 1 | 8 | 13) {
        // Neighbours differ slightly in tone so their borders read without outlines
        let h = |k: u32| ((id as u32).wrapping_mul(0x9E37_79B9).rotate_left(k) >> 24) as f32 / 255.0 - 0.5;
        return (c * (1.0 + 0.22 * h(3)) * Vec3::new(1.0, 1.0 + 0.16 * h(11), 1.0 + 0.16 * h(19))).max(Vec3::ZERO);
    }
    c
}
