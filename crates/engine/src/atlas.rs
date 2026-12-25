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
    pub glides: Vec<GlideDesc>,
    pub lines: LinesDesc,
    #[serde(rename = "lodError")]
    pub lod_error: [f32; 3],
    #[serde(default)]
    pub shape: Option<ShapeDesc>,
}

/// The fields that turn the man's body into the woman's, see `shape.rs`
#[derive(Deserialize)]
pub struct ShapeDesc {
    pub n: [usize; 3],
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub step: f32,
    pub even: [[[f32; 2]; 3]; 2],
    #[cfg(feature = "native")]
    pub file: String,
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
    /// what the native tools need to unpack it, see `pack.rs`
    #[cfg(feature = "native")]
    pub file: String,
    #[cfg(feature = "native")]
    pub sizes: Vec<usize>,
    #[cfg(feature = "native")]
    pub old: usize,
}

/// A ball, or a ball drawn out along the three axes, that a muscle slides over
#[derive(Deserialize)]
pub struct OverDesc {
    /// the stretch after this pin
    pub pin: usize,
    pub on: u8,
    pub o: [f32; 3],
    pub axes: [f32; 3],
    pub r: f32,
    /// direction the muscle cannot pass
    pub shut: [f32; 3],
    /// distance the middle of the muscle keeps from the centre
    pub clear: f32,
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
    /// 1 for what only a woman has, 2 for what only a man has
    #[serde(default)]
    pub w: u8,
    #[serde(default)]
    pub x: Option<usize>,
    /// how many indices its triangles take in each level, fine to coarse. The parts of a system follow each other.
    #[serde(default)]
    pub r: Option<[u32; 3]>,
    #[serde(default)]
    pub f: Option<i32>,
    /// belly centreline stations: x, y, z, joints, weights
    #[serde(default)]
    pub q: Vec<Station>,
    /// where along these the flesh begins and ends, counted in stations
    #[serde(default)]
    pub qg: Option<[f32; 2]>,
    /// where bones hold the track of a muscle, origin first
    #[serde(default)]
    pub u: Vec<Station>,
    /// how far along each of these is, 0 at the first station and 1 at the last
    #[serde(default)]
    pub uf: Vec<f32>,
    /// how broad the muscle is at each
    #[serde(default)]
    pub ub: Vec<f32>,
    /// stations on the track: x, y, z, share of belly, and the direction in which the muscle is broad,
    /// its length from 0 for a round belly to 1 for a sheet
    #[serde(default)]
    pub us: Vec<[f32; 7]>,
    /// what the stretch after one of the pins slides over
    #[serde(default)]
    pub uw: Option<OverDesc>,
    /// for a strip of a sheet: which one it is, and the parts that make up the sheet
    #[serde(default)]
    pub ug: Option<(usize, [usize; 3])>,
    /// the tendon that carries its far end
    #[serde(default)]
    pub uo: Option<usize>,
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

/// A bone that slides on a rounded body: two of its points stay on the surface
#[derive(Deserialize)]
pub struct GlideDesc {
    pub j: usize,
    pub on: usize,
    pub o: [f32; 3],
    pub axes: [f32; 3],
    pub p: [[f32; 3]; 2],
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
    #[cfg(feature = "native")]
    pub file: String,
    #[cfg(feature = "native")]
    pub sizes: Vec<usize>,
    pub points: usize,
    /// part and number of points of each line, one after another
    pub list: Vec<[usize; 2]>,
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
    /// start and length in the indices of each level, fine to coarse
    pub ranges: Option<[[u32; 2]; 3]>,
    /// -1 not a vessel or nerve; otherwise the flow group
    pub flow: i32,
    /// 1 for what only a woman has, 2 for what only a man has
    pub sex: u8,
    /// stored as it lies in the woman's body rather than in the man's
    pub own: bool,
    /// goes by the field for the skin: wholly, or, for fat and for what runs in it, as each corner says
    pub outer: bool,
    /// one region of a surface that runs on in its neighbours
    pub sheet: bool,
    /// the system it stands among, which shades it
    pub home: usize,
}

/// Material of skin, hair and nails, of fascia, and of the fat between the two
const SKIN: u8 = 10;
const FILM: u8 = 20;
pub const FAT: u8 = 23;

/// Balls that can stand for findings of a known size, such as a nodule. Their parts come after all others.
pub const BEADS: usize = 8;

pub struct Atlas {
    pub man: Manifest,
    pub parts: Vec<Part>,
    /// systems that carry meshes, then the tube system, which holds the beads as well
    pub keys: Vec<String>,
}

impl Atlas {
    pub fn new(json: &[u8]) -> Result<Atlas, String> {
        let man: Manifest = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        let mut keys: Vec<String> = man.systems.iter().map(|s| s.key.clone()).collect();
        let tube = keys.len();
        keys.push("tubes".into());
        let blank = Part { sys: 0, mat: 0, centre: Vec3::ZERO, radius: 0.0, half: Vec3::ZERO, src: 0, mirror: None, ranges: None, flow: -1, sex: 0, own: false, outer: false, sheet: false, home: 0 };
        let mut parts = vec![blank.clone(); man.count];
        parts.extend((man.count..man.count + BEADS).map(|src| Part { sys: tube, mat: 11, src, ..blank.clone() }));
        let mut end = vec![[0u32; 3]; keys.len()];
        for (i, p) in man.parts.iter().enumerate() {
            let half = Vec3::from(p.h);
            let of = |s: &str| keys.iter().position(|k| *k == s).unwrap_or(tube);
            // What only she has comes in packs of its own
            let sys = if p.r.is_none() { tube } else if p.w == 1 { of("woman") } else { of(&p.s) };
            let mut place = |l: usize, n: u32| {
                end[sys][l] += n;
                [end[sys][l] - n, n]
            };
            parts[i] = Part {
                sys,
                mat: p.m,
                centre: p.c.into(),
                radius: half.length(),
                half,
                src: i,
                mirror: p.x,
                ranges: p.r.map(|r| [place(0, r[0]), place(1, r[1]), place(2, r[2])]),
                flow: p.f.unwrap_or(-1),
                sex: p.w,
                // Her skin between the legs, and the fat below, are stored like those around them, so that they always meet
                own: p.w == 1 && p.m != SKIN && p.m != FAT,
                outer: p.m == SKIN || p.m == FAT,
                sheet: matches!(p.m, SKIN | FILM | FAT),
                home: if p.r.is_some() { of(&p.s) } else { tube },
            };
            if let Some(m) = p.x {
                parts[m] = Part { centre: Vec3::from(p.c) * Vec3::new(-1.0, 1.0, 1.0), mirror: Some(i), ..parts[i].clone() };
            }
        }
        Ok(Atlas { man, parts, keys })
    }
}
