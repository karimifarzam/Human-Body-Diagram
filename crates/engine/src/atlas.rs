//! The anatomy manifest and the geometry kept in memory for picking and measuring.
use glam::Vec3;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Manifest {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub count: usize,
    pub systems: Vec<SysDesc>,
    pub parts: Vec<PartDesc>,
    pub joints: Vec<JointDesc>,
    pub dofs: Vec<DofDesc>,
    pub lines: LinesDesc,
    #[serde(rename = "lodError")]
    pub lod_error: [f32; 3],
}

#[derive(Deserialize)]
pub struct SysDesc {
    pub key: String,
    /// coarse to fine
    pub levels: Vec<LevelDesc>,
}

#[derive(Deserialize)]
pub struct LevelDesc {
    pub verts: usize,
    pub indices: usize,
}

#[derive(Deserialize)]
pub struct PartDesc {
    #[serde(default)]
    pub n: String,
    pub s: String,
    pub m: u8,
    pub c: [f32; 3],
    pub h: [f32; 3],
    #[serde(default)]
    pub d: String,
    #[serde(default)]
    pub x: Option<usize>,
    /// index ranges, fine to coarse
    #[serde(default)]
    pub r: Option<[[u32; 2]; 3]>,
    #[serde(default)]
    pub f: Option<i32>,
    /// belly centreline stations: x, y, z, joints, weights
    #[serde(default)]
    pub q: Vec<Station>,
    /// origin and insertion anchors of muscles that follow their line of pull
    #[serde(default)]
    pub u: Vec<Station>,
}

pub type Station = (f32, f32, f32, [u8; 4], [f32; 4]);

#[derive(Deserialize)]
pub struct JointDesc {
    pub name: String,
    pub parent: i32,
    pub pivot: [f32; 3],
    #[serde(default)]
    pub orient: Option<usize>,
}

#[derive(Deserialize, Clone)]
pub struct DriveDesc {
    pub j: usize,
    pub a: [f32; 3],
    pub k: f32,
    #[serde(default)]
    pub t: bool,
}

#[derive(Deserialize, Clone)]
pub struct DofDesc {
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub d: Vec<DriveDesc>,
}

#[derive(Deserialize)]
pub struct LinesDesc {
    pub points: usize,
    pub list: Vec<[usize; 3]>,
    #[serde(rename = "tauMax")]
    pub tau_max: f32,
    #[serde(rename = "rMax")]
    pub r_max: f32,
}

/// Everything the renderer needs to know about one structure (mirrored copies included).
#[derive(Clone)]
pub struct Part {
    pub sys: usize,
    pub mat: u8,
    pub centre: Vec3,
    pub radius: f32,
    pub half: Vec3,
    /// part whose geometry is drawn (itself unless mirrored)
    pub src: usize,
    pub mirror: Option<usize>,
    pub ranges: Option<[[u32; 2]; 3]>,
    /// -1 not a vessel or nerve; otherwise the flow group
    pub flow: i32,
}

pub struct Atlas {
    pub man: Manifest,
    pub parts: Vec<Part>,
    /// systems that carry meshes, then the tube system
    pub keys: Vec<String>,
}

impl Atlas {
    pub fn new(json: &[u8]) -> Result<Atlas, String> {
        let man: Manifest = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        let mut keys: Vec<String> = man.systems.iter().map(|s| s.key.clone()).collect();
        let tube = keys.len();
        keys.push("tubes".into());
        let blank = Part { sys: 0, mat: 0, centre: Vec3::ZERO, radius: 0.0, half: Vec3::ZERO, src: 0, mirror: None, ranges: None, flow: -1 };
        let mut parts = vec![blank; man.count];
        for (i, p) in man.parts.iter().enumerate() {
            let half = Vec3::from(p.h);
            parts[i] = Part {
                sys: if p.r.is_some() { keys.iter().position(|k| *k == p.s).unwrap_or(tube) } else { tube },
                mat: p.m,
                centre: p.c.into(),
                radius: half.length(),
                half,
                src: i,
                mirror: p.x,
                ranges: p.r,
                flow: p.f.unwrap_or(-1),
            };
            if let Some(m) = p.x {
                parts[m] = Part { centre: Vec3::from(p.c) * Vec3::new(-1.0, 1.0, 1.0), mirror: Some(i), ..parts[i].clone() };
            }
        }
        Ok(Atlas { man, parts, keys })
    }
}
