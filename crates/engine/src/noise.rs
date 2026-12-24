//! Procedural detail textures, made once at start-up so nothing has to be downloaded.
use glam::Vec3;

fn hash(x: i32, y: i32, z: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ s.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn rnd(x: i32, y: i32, z: i32, s: u32) -> f32 {
    hash(x, y, z, s) as f32 / u32::MAX as f32
}

/// Tiling value noise, 0..1
fn value(p: Vec3, per: [i32; 3], s: u32) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * t * (t * (t * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let g = |i: i32, j: i32, k: i32| rnd((x + i).rem_euclid(per[0]), (y + j).rem_euclid(per[1]), (z + k).rem_euclid(per[2]), s);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let q = |k: i32| l(l(g(0, 0, k), g(1, 0, k), t.x), l(g(0, 1, k), g(1, 1, k), t.x), t.y);
    l(q(0), q(1), t.z)
}

fn u8n(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub struct Tex {
    pub size: [u32; 3],
    /// RGBA8, one entry per mip level
    pub mips: Vec<Vec<u8>>,
}

fn mips(base: Vec<u8>, size: [u32; 3]) -> Tex {
    let mut out = vec![base];
    let mut s = size;
    while s[0] > 1 || s[1] > 1 || s[2] > 1 {
        let n = s.map(|v| (v / 2).max(1));
        let src = out.last().unwrap();
        let mut d = vec![0u8; (n[0] * n[1] * n[2] * 4) as usize];
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    for c in 0..4 {
                        let (mut a, mut k) = (0u32, 0u32);
                        for (i, j, l) in [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1)] {
                            let (u, v, w) = ((x * 2 + i).min(s[0] - 1), (y * 2 + j).min(s[1] - 1), (z * 2 + l).min(s[2] - 1));
                            a += src[((w * s[1] + v) * s[0] + u) as usize * 4 + c] as u32;
                            k += 1;
                        }
                        d[((z * n[1] + y) * n[0] + x) as usize * 4 + c] = ((a + k / 2) / k) as u8;
                    }
                }
            }
        }
        out.push(d);
        s = n;
    }
    Tex { size, mips: out }
}

/// Muscle fascicles running along v. R height, G slope across the fibres, B streak colour, A film.
pub fn fibre() -> Tex {
    let (w, h) = (512u32, 128u32);
    let mut ht = vec![0f32; (w * h) as usize];
    let mut st = vec![0f32; (w * h) as usize];
    let mut fl = vec![0f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let n = |f: i32, g: i32, s: u32, wob: f32| {
                let k = value(Vec3::new(u * 6.0, v * 4.0, 0.5), [6, 4, 1], s ^ 77) - 0.5;
                value(Vec3::new(u * f as f32 + k * wob, v * g as f32, 0.5), [f, g, 1], s)
            };
            let ridge = |t: f32| 1.0 - (t * 2.0 - 1.0).abs();
            let a = ridge(n(11, 2, 1, 1.2)).powf(0.55);
            let b = ridge(n(27, 3, 2, 2.2)).powf(0.7);
            let c = n(74, 4, 3, 3.0);
            let i = (y * w + x) as usize;
            ht[i] = a * 0.52 + b * 0.33 + c * 0.15;
            st[i] = 0.45 * n(17, 2, 4, 1.5) + 0.35 * n(52, 3, 5, 2.5) + 0.2 * n(120, 5, 6, 3.0);
            fl[i] = 0.6 * n(5, 3, 7, 0.8) + 0.4 * n(13, 9, 8, 1.0);
        }
    }
    let mut b = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let l = ht[(y * w + (x + w - 1) % w) as usize];
            let r = ht[(y * w + (x + 1) % w) as usize];
            b[i * 4] = u8n(ht[i]);
            b[i * 4 + 1] = u8n(0.5 + (r - l) * 2.2);
            b[i * 4 + 2] = u8n(st[i]);
            b[i * 4 + 3] = u8n(fl[i]);
        }
    }
    mips(b, [w, h, 1])
}

/// Cloud noise with its gradient: R value, GBA slope.
pub fn cloud() -> Tex {
    volume(48, 0.16, |p| {
        let f = |k: i32, s: u32| value(p * k as f32, [k; 3], s);
        0.5 * f(5, 11) + 0.3 * f(11, 12) + 0.2 * f(23, 13)
    })
}

/// Cells (lobules, pores) with gradient: R distance to the nearest cell wall.
pub fn cells() -> Tex {
    let k = 7i32;
    volume(48, 0.12, |p| {
        let q = p * k as f32;
        let c = q.floor();
        let (mut a, mut b) = (9.0f32, 9.0f32);
        for i in -1..=1 {
            for j in -1..=1 {
                for l in -1..=1 {
                    let g = c + Vec3::new(i as f32, j as f32, l as f32);
                    let (x, y, z) = ((g.x as i32).rem_euclid(k), (g.y as i32).rem_euclid(k), (g.z as i32).rem_euclid(k));
                    let o = Vec3::new(rnd(x, y, z, 21), rnd(x, y, z, 22), rnd(x, y, z, 23));
                    let d = (g + o - q).length();
                    if d < a {
                        b = a;
                        a = d;
                    } else if d < b {
                        b = d;
                    }
                }
            }
        }
        (b - a).min(1.0)
    })
}

fn volume(n: usize, slope: f32, f: impl Fn(Vec3) -> f32) -> Tex {
    let mut v = vec![0f32; n * n * n];
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                v[(z * n + y) * n + x] = f(Vec3::new(x as f32, y as f32, z as f32) / n as f32);
            }
        }
    }
    let at = |x: usize, y: usize, z: usize| v[((z % n) * n + y % n) * n + x % n];
    let mut b = vec![0u8; n * n * n * 4];
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let i = ((z * n + y) * n + x) * 4;
                b[i] = u8n(at(x, y, z));
                let d = [at(x + 1, y, z) - at(x + n - 1, y, z), at(x, y + 1, z) - at(x, y + n - 1, z), at(x, y, z + 1) - at(x, y, z + n - 1)];
                for c in 0..3 {
                    b[i + 1 + c] = u8n(0.5 + d[c] / slope * 0.25);
                }
            }
        }
    }
    mips(b, [n as u32; 3])
}
