//! Unpacks the model files for the native tools. The app does the same in `app/src/body/unpack.ts`.
use crate::atlas::{LinesDesc, SysDesc};
use bytemuck::cast_slice;
use meshopt::decode_vertex_buffer;
use std::io::Read;

pub fn inflate(path: &str) -> Vec<u8> {
    let mut v = vec![];
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap_or_else(|_| panic!("{path}"))).read_to_end(&mut v).unwrap();
    v
}

fn cut<'a>(z: &'a [u8], sizes: &[usize]) -> Vec<&'a [u8]> {
    let mut o = 0;
    sizes.iter().map(|n| { o += n; &z[o - n..o] }).collect()
}

/// One level of a system, coarse first, as `Engine::chunk` takes it
pub fn level(dir: &str, s: &SysDesc, level: usize) -> Vec<u8> {
    let d = &s.levels[level];
    let z = inflate(&format!("{dir}/{}", d.file));
    let c = cut(&z, &d.sizes);
    let mut out: Vec<u8> = vec![];
    out.extend(cast_slice(&decode_vertex_buffer::<[u16; 4]>(c[0], d.verts).unwrap()));
    out.extend(cast_slice(&decode_vertex_buffer::<[u8; 8]>(c[1], d.verts).unwrap()));
    // Normals are stored in fewer steps than the graphics chip reads them in, and so are the shades
    let half = if level == 0 { 511.0 } else { 2047.0 };
    let surface = decode_vertex_buffer::<[u16; 4]>(c[2], d.verts).unwrap();
    let norm = |v: u16| ((v as f32 / half - 1.0) * 32767.0).round() as i16 as u16;
    out.extend(cast_slice(&surface.iter().map(|v| [norm(v[0]), norm(v[1]), v[2], v[3]]).collect::<Vec<_>>()));
    out.extend(decode_vertex_buffer::<[u8; 4]>(c[3], d.verts).unwrap().iter().flatten().map(|v| v << 2 | v >> 4));
    // Corners are numbered by first use; each is either the next new vertex or the next on the list of older ones
    let mut old = vec![0u32; d.old];
    assert_eq!(unsafe { meshopt::ffi::meshopt_decodeIndexSequence(old.as_mut_ptr().cast(), d.old, 4, c[5].as_ptr(), c[5].len()) }, 0);
    let (mut new, mut old) = (s.levels[..level].iter().map(|l| l.verts as u32).sum::<u32>().., old.into_iter());
    let at: Vec<u32> = (0..d.verts + d.old).map(|k| if c[6][k / 8] >> (k % 8) & 1 == 1 { new.next() } else { old.next() }.unwrap()).collect();
    let corners = meshopt::decode_index_buffer::<u32>(c[4], d.indices).unwrap();
    out.extend(cast_slice(&corners.iter().map(|k| at[*k as usize]).collect::<Vec<_>>()));
    out
}

/// The centrelines, as `Engine::lines` takes them
pub fn lines(dir: &str, d: &LinesDesc) -> Vec<u8> {
    let z = inflate(&format!("{dir}/{}", d.file));
    let c = cut(&z, &d.sizes);
    let mut out: Vec<u8> = vec![];
    out.extend(cast_slice(&decode_vertex_buffer::<[u16; 4]>(c[0], d.points).unwrap()));
    out.extend(cast_slice(&decode_vertex_buffer::<[u8; 8]>(c[1], d.points).unwrap()));
    out.extend(cast_slice(&decode_vertex_buffer::<[u16; 2]>(c[2], d.points).unwrap()));
    out.extend(cast_slice(&decode_vertex_buffer::<u32>(c[3], d.points).unwrap()));
    out
}
