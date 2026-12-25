//! Procedural detail textures, made once so that nothing has to be downloaded.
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

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The two lattice points on either side of a place, and how far it is between them, eased
fn between(x: f32, per: usize) -> (usize, usize, f32) {
    let f = x.floor();
    let t = x - f;
    let i = (f as i32).rem_euclid(per as i32) as usize;
    (i, if i + 1 == per { 0 } else { i + 1 }, t * t * t * (t * (t * 6.0 - 15.0) + 10.0))
}

/// Tiling value noise, 0..1. Its random values are drawn once, not anew for every pixel.
struct Value {
    per: [usize; 3],
    v: Vec<f32>,
}

impl Value {
    fn new(per: [usize; 3], s: u32) -> Value {
        let mut v = Vec::with_capacity(per[0] * per[1] * per[2]);
        for z in 0..per[2] {
            for y in 0..per[1] {
                for x in 0..per[0] {
                    v.push(rnd(x as i32, y as i32, z as i32, s));
                }
            }
        }
        Value { per, v }
    }

    /// The noise along a line across the lattice, still to be read between its points
    fn row(&self, y: f32, z: f32, out: &mut Vec<f32>) {
        let ([w, h, d], v) = (self.per, &self.v);
        let ((y0, y1, ty), (z0, z1, tz)) = (between(y, h), between(z, d));
        let [a, b, c, e] = [(y0, z0), (y1, z0), (y0, z1), (y1, z1)].map(|(y, z)| &v[(z * h + y) * w..][..w]);
        out.clear();
        out.extend((0..w).map(|i| lerp(lerp(a[i], b[i], ty), lerp(c[i], e[i], ty), tz)));
    }
}

fn u8n(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

pub struct Tex {
    pub size: [u32; 3],
    /// RGBA8, one entry per mip level
    pub mips: Vec<Vec<u8>>,
}

// Browsers start a program in a quick, unpolished form and swap in the fast one between calls. So the work
// on one row of pixels is a function of its own, never merged into the loop around it.

#[inline(never)]
fn halve_row(rows: &[[&[u8]; 2]; 2], n: usize, out: &mut Vec<u8>) {
    let last = rows[0][0].len() / 4 - 1;
    for x in 0..n {
        let (a, b) = ((x * 2).min(last) * 4, (x * 2 + 1).min(last) * 4);
        for c in 0..4 {
            let sum: u32 = rows.iter().flatten().map(|r| r[a + c] as u32 + r[b + c] as u32).sum();
            out.push(((sum + 4) / 8) as u8);
        }
    }
}

fn mips(base: Vec<u8>, size: [u32; 3]) -> Tex {
    let mut out = vec![base];
    let mut s = size.map(|v| v as usize);
    while s.iter().any(|v| *v > 1) {
        let n = s.map(|v| (v / 2).max(1));
        let src = out.last().unwrap();
        let mut d = Vec::with_capacity(n[0] * n[1] * n[2] * 4);
        // The two rows along each side that go into one
        let two = |i: usize, k: usize| [(i * 2).min(s[k] - 1), (i * 2 + 1).min(s[k] - 1)];
        for z in 0..n[2] {
            for y in 0..n[1] {
                halve_row(&two(z, 2).map(|w| two(y, 1).map(|v| &src[(w * s[1] + v) * s[0] * 4..][..s[0] * 4])), n[0], &mut d);
            }
        }
        out.push(d);
        s = n;
    }
    Tex { size, mips: out }
}

/// One tone all over, with no slope
pub fn plain(size: [u32; 3], tone: f32) -> Tex {
    mips([tone, 0.5, 0.5, 0.5].map(u8n).repeat((size[0] * size[1] * size[2]) as usize), size)
}

/// One layer of streaks: how many across and along, and how far they waver
struct Layer {
    v: Value,
    bend: Value,
    wob: f32,
    row: Vec<f32>,
    sway: Vec<f32>,
}

/// A power of 0 to 1, read off a list: far quicker than working each one out
struct Power([f32; 513]);

impl Power {
    fn new(p: f32) -> Power {
        Power(std::array::from_fn(|i| (i as f32 / 512.0).powf(p)))
    }
    fn of(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0) * 512.0;
        let i = (x as usize).min(511);
        lerp(self.0[i], self.0[i + 1], x - i as f32)
    }
}

/// Height, streak colour and film along one row
#[inline(never)]
fn fibre_row(n: &[Layer; 8], shape: &[Power; 2], sway: &[(usize, usize, f32)], ht: &mut [f32], st: &mut [f32], fl: &mut [f32]) {
    let ridge = |t: f32| 1.0 - (t * 2.0 - 1.0).abs();
    for (x, &(i0, i1, t)) in sway.iter().enumerate() {
        let u = x as f32 / sway.len() as f32;
        let [a, b, c, d, e, f, g, k] = std::array::from_fn(|i| {
            let l = &n[i];
            let bend = lerp(l.sway[i0], l.sway[i1], t) - 0.5;
            let (j0, j1, t) = between(u * l.v.per[0] as f32 + bend * l.wob, l.v.per[0]);
            lerp(l.row[j0], l.row[j1], t)
        });
        ht[x] = shape[0].of(ridge(a)) * 0.52 + shape[1].of(ridge(b)) * 0.33 + c * 0.15;
        st[x] = 0.45 * d + 0.35 * e + 0.2 * f;
        fl[x] = 0.6 * g + 0.4 * k;
    }
}

/// Muscle fascicles running along v. R height, G slope across the fibres, B streak colour, A film.
pub fn fibre() -> Tex {
    let (w, h) = (512usize, 128usize);
    let layer = |f: usize, g: usize, s: u32, wob: f32| Layer { v: Value::new([f, g, 1], s), bend: Value::new([6, 4, 1], s ^ 77), wob, row: vec![], sway: vec![] };
    let mut n = [
        layer(11, 2, 1, 1.2), layer(27, 3, 2, 2.2), layer(74, 4, 3, 3.0),
        layer(17, 2, 4, 1.5), layer(52, 3, 5, 2.5), layer(120, 5, 6, 3.0),
        layer(5, 3, 7, 0.8), layer(13, 9, 8, 1.0),
    ];
    let sway: Vec<(usize, usize, f32)> = (0..w).map(|x| between(x as f32 / w as f32 * 6.0, 6)).collect();
    let shape = [Power::new(0.55), Power::new(0.7)];
    let (mut ht, mut st, mut fl) = (vec![0f32; w], vec![0f32; w], vec![0f32; w]);
    let mut b = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let v = y as f32 / h as f32;
        for l in &mut n {
            l.v.row(v * l.v.per[1] as f32, 0.5, &mut l.row);
            l.bend.row(v * 4.0, 0.5, &mut l.sway);
        }
        fibre_row(&n, &shape, &sway, &mut ht, &mut st, &mut fl);
        for x in 0..w {
            let slope = ht[(x + 1) % w] - ht[(x + w - 1) % w];
            b.extend([ht[x], 0.5 + slope * 2.2, st[x], fl[x]].map(u8n));
        }
    }
    mips(b, [w as u32, h as u32, 1])
}

/// Cloud noise with its gradient: R value, GBA slope.
pub fn cloud() -> Tex {
    const N: usize = 48;
    let mut v = vec![0f32; N * N * N];
    let mut row = vec![];
    for (k, s, share) in [(5, 11, 0.5), (11, 12, 0.3), (23, 13, 0.2)] {
        let noise = Value::new([k; 3], s);
        let at = |x: usize| x as f32 / N as f32 * k as f32;
        let across: Vec<(usize, usize, f32)> = (0..N).map(|x| between(at(x), k)).collect();
        for z in 0..N {
            for y in 0..N {
                noise.row(at(y), at(z), &mut row);
                for (o, &(a, b, t)) in v[(z * N + y) * N..][..N].iter_mut().zip(&across) {
                    *o += share * lerp(row[a], row[b], t);
                }
            }
        }
    }
    volume(N, 0.16, v)
}

const CELLS: usize = 7;
/// The nine middles around each cell along a line of pixels: place on the line, squared distance from it
type Around = [[(f32, f32); 9]; CELLS + 2];

#[inline(never)]
fn cells_row(around: &Around, out: &mut [f32]) {
    let n = out.len() as f32;
    for (x, o) in out.iter_mut().enumerate() {
        let qx = x as f32 / n * CELLS as f32;
        // The nearest and the second nearest, for three neighbouring cells side by side
        let (mut a, mut b) = ([81.0f32; 3], [81.0f32; 3]);
        let near: &[[(f32, f32); 9]; 3] = around[qx as usize..][..3].try_into().unwrap();
        for i in 0..9 {
            for l in 0..3 {
                let (px, d) = near[l][i];
                let d = d + (px - qx) * (px - qx);
                let far = if d > a[l] { d } else { a[l] };
                b[l] = if far < b[l] { far } else { b[l] };
                a[l] = if d < a[l] { d } else { a[l] };
            }
        }
        let join = |x: (f32, f32), y: (f32, f32)| (x.0.min(y.0), x.0.max(y.0).min(x.1).min(y.1));
        let (a, b) = join(join((a[0], b[0]), (a[1], b[1])), (a[2], b[2]));
        *o = (b.sqrt() - a.sqrt()).min(1.0);
    }
}

/// Cells (lobules, pores) with gradient: R distance to the nearest cell wall.
pub fn cells() -> Tex {
    const N: usize = 48;
    const K: usize = CELLS;
    // The middle of each cell, with one more layer of cells around the block
    let mut mid = vec![];
    for z in 0..K + 2 {
        for y in 0..K + 2 {
            for x in 0..K + 2 {
                let [a, b, c] = [x, y, z].map(|v| ((v + K - 1) % K) as i32);
                mid.push(Vec3::new(x as f32, y as f32, z as f32) - 1.0 + Vec3::new(rnd(a, b, c, 21), rnd(a, b, c, 22), rnd(a, b, c, 23)));
            }
        }
    }
    let mut v = vec![0f32; N * N * N];
    let place = |i: usize| { let q = i as f32 / N as f32 * K as f32; (q, q as usize) };
    let mut around: Around = Default::default();
    for z in 0..N {
        let (qz, cz) = place(z);
        for y in 0..N {
            let (qy, cy) = place(y);
            for (x, cell) in around.iter_mut().enumerate() {
                for (i, m) in cell.iter_mut().enumerate() {
                    let p = mid[((cz + i / 3) * (K + 2) + cy + i % 3) * (K + 2) + x];
                    *m = (p.x, (p.y - qy) * (p.y - qy) + (p.z - qz) * (p.z - qz));
                }
            }
            cells_row(&around, &mut v[(z * N + y) * N..][..N]);
        }
    }
    volume(N, 0.12, v)
}

/// Value and slope along one row, from the row itself and those above, below, in front and behind
#[inline(never)]
fn slope_row([here, up, down, front, back]: [&[f32]; 5], k: f32, out: &mut Vec<u8>) {
    let n = here.len();
    for x in 0..n {
        let (l, r) = (if x == 0 { n - 1 } else { x - 1 }, if x + 1 == n { 0 } else { x + 1 });
        out.extend([here[x], 0.5 + (here[r] - here[l]) * k, 0.5 + (down[x] - up[x]) * k, 0.5 + (back[x] - front[x]) * k].map(u8n));
    }
}

/// A block of values that repeats, stored with its slope
fn volume(n: usize, slope: f32, v: Vec<f32>) -> Tex {
    let mut b = Vec::with_capacity(n * n * n * 4);
    let line = |y: usize, z: usize| &v[(z % n * n + y % n) * n..][..n];
    for z in 0..n {
        for y in 0..n {
            slope_row([line(y, z), line(y + n - 1, z), line(y + 1, z), line(y, z + n - 1), line(y, z + 1)], 0.25 / slope, &mut b);
        }
    }
    mips(b, [n as u32; 3])
}
