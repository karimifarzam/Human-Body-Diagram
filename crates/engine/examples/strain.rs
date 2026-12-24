//! Looks for soft parts that come apart when the body moves.
//!     strain <packs dir> <poses.json> [part name]
//! `poses.json` comes from `app/test/poses.ts`: a list of { name, dofs: { joint angle: degrees } }.
//! Three measures, each compared with the resting body: how far a part drifts from the skeleton, how
//! far apart two parts drift that touch at rest, and how much its surface is stretched.
use engine::{atlas::Atlas, rig::Rig};
use glam::Vec3;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;

fn inflate(p: &str) -> Vec<u8> {
    let mut v = vec![];
    flate2::read::GzDecoder::new(std::fs::File::open(p).unwrap_or_else(|_| panic!("{p}"))).read_to_end(&mut v).unwrap();
    v
}

struct Mesh {
    part: usize,
    name: String,
    sys: String,
    p: Vec<Vec3>,
    j: Vec<[u8; 4]>,
    w: Vec<[f32; 4]>,
    edges: Vec<[u32; 2]>,
    /// extra points inside large triangles: corners and shares
    fill: Vec<([u32; 3], [f32; 3])>,
}

impl Mesh {
    fn posed(&self, rig: &Rig) -> Vec<Vec3> {
        (0..self.p.len()).map(|i| rig.skin_part(self.part, self.p[i], &self.j[i], &self.w[i])).collect()
    }
    fn dense(&self, v: &[Vec3]) -> Vec<Vec3> {
        v.iter().copied().chain(self.fill.iter().map(|(t, s)| v[t[0] as usize] * s[0] + v[t[1] as usize] * s[1] + v[t[2] as usize] * s[2])).collect()
    }
}

struct Grid {
    cell: f32,
    map: HashMap<(i32, i32, i32), Vec<Vec3>>,
}
impl Grid {
    fn new(cell: f32, pts: impl Iterator<Item = Vec3>) -> Grid {
        let mut map: HashMap<_, Vec<Vec3>> = HashMap::new();
        for p in pts {
            map.entry(Self::key(p, cell)).or_default().push(p);
        }
        Grid { cell, map }
    }
    fn key(p: Vec3, c: f32) -> (i32, i32, i32) {
        ((p.x / c).floor() as i32, (p.y / c).floor() as i32, (p.z / c).floor() as i32)
    }
    fn near(&self, p: Vec3, max: f32) -> f32 {
        let k = Self::key(p, self.cell);
        let mut best = max;
        for r in 0..=(max / self.cell).ceil() as i32 {
            if (r - 1) as f32 * self.cell > best {
                break;
            }
            for x in -r..=r {
                for y in -r..=r {
                    for z in -r..=r {
                        if x.abs().max(y.abs()).max(z.abs()) != r {
                            continue;
                        }
                        if let Some(v) = self.map.get(&(k.0 + x, k.1 + y, k.2 + z)) {
                            for q in v {
                                best = best.min(q.distance(p));
                            }
                        }
                    }
                }
            }
        }
        best
    }
}

fn share(v: &mut [f32], k: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * k) as usize]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = &a[1];
    let only = a.get(3).cloned();
    let json = std::fs::read(format!("{dir}/atlas.json")).unwrap();
    let raw: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let atlas = Atlas::new(&json).unwrap();
    let poses: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let mut rig = Rig::new(&atlas.man.joints, atlas.man.dofs.clone(), &atlas.man.glides);
    rig.slot = vec![None; atlas.parts.len()];
    for (i, d) in atlas.man.parts.iter().enumerate() {
        if !d.us.is_empty() {
            rig.add_track(i, d, Some, false);
        }
    }
    let (lo, hi) = (Vec3::from(atlas.man.lo), Vec3::from(atlas.man.hi));
    let mut meshes: Vec<Mesh> = vec![];
    for d in raw["systems"].as_array().unwrap() {
        let key = d["key"].as_str().unwrap();
        if !["bone", "joint", "muscle", "fascia"].contains(&key) {
            continue;
        }
        let f = &d["levels"][0];
        let z = inflate(&format!("{dir}/{}", f["file"].as_str().unwrap()));
        let (nv, ni) = (f["verts"].as_u64().unwrap() as usize, f["indices"].as_u64().unwrap() as usize);
        let s: Vec<usize> = f["sizes"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect();
        let pos = meshopt::decode_vertex_buffer::<[u16; 4]>(&z[..s[0]], nv).unwrap();
        let skin = meshopt::decode_vertex_buffer::<[u8; 8]>(&z[s[0]..s[0] + s[1]], nv).unwrap();
        let ix = meshopt::decode_index_buffer::<u32>(&z[s[0] + s[1] + s[2] + s[3]..], ni).unwrap();
        for (i, p) in atlas.man.parts.iter().enumerate() {
            let Some(r) = p.r.filter(|_| p.s == key) else { continue };
            let r = r[2];
            let t = &ix[r[0] as usize..(r[0] + r[1]) as usize];
            let mut ids: Vec<u32> = t.to_vec();
            ids.sort_unstable();
            ids.dedup();
            let at = |v: u32| ids.binary_search(&v).unwrap() as u32;
            let q = |v: u32| {
                let x = pos[v as usize];
                lo + Vec3::new(x[0] as f32, x[1] as f32, x[2] as f32) / 65535.0 * (hi - lo)
            };
            let mut edges: Vec<[u32; 2]> = t.chunks(3).flat_map(|c| [[c[0], c[1]], [c[1], c[2]], [c[2], c[0]]]).map(|e| [at(e[0].min(e[1])), at(e[0].max(e[1]))]).collect();
            edges.sort_unstable();
            edges.dedup();
            let mut fill = vec![];
            for c in t.chunks(3) {
                let long = [(0, 1), (1, 2), (2, 0)].iter().map(|&(a, b)| q(c[a]).distance(q(c[b]))).fold(0.0, f32::max);
                let n = (long / 0.004).ceil().min(14.0) as i32;
                for u in 0..=n {
                    for v in 0..=n - u {
                        let s = [u as f32 / n as f32, v as f32 / n as f32];
                        fill.push(([at(c[0]), at(c[1]), at(c[2])], [1.0 - s[0] - s[1], s[0], s[1]]));
                    }
                }
            }
            meshes.push(Mesh {
                part: i,
                name: p.n.clone(),
                sys: key.into(),
                p: ids.iter().map(|&v| q(v)).collect(),
                j: ids.iter().map(|&v| std::array::from_fn(|k| skin[v as usize][k])).collect(),
                w: ids.iter().map(|&v| std::array::from_fn(|k| skin[v as usize][4 + k] as f32 / 255.0)).collect(),
                edges,
                fill,
            });
        }
    }
    let soft: Vec<usize> = (0..meshes.len()).filter(|&i| meshes[i].sys != "bone").collect();
    let far = 0.12;
    let rest: Vec<Vec<Vec3>> = meshes.iter().map(|m| m.p.clone()).collect();
    // The skeleton has two sides, but only the left one is stored: mirror it for the resting body and,
    // since the poses move the left side or both, use the right side's own joints when posed
    let skeleton = |rig: Option<&Rig>| {
        let mut v = vec![];
        for m in meshes.iter().filter(|m| m.sys == "bone") {
            let p = rig.map_or_else(|| m.p.clone(), |r| m.posed(r));
            v.extend(m.dense(&p));
            if atlas.man.parts[m.part].x.is_some() {
                let f = Vec3::new(-1.0, 1.0, 1.0);
                let q: Vec<Vec3> = match rig {
                    None => m.p.iter().map(|p| *p * f).collect(),
                    Some(r) => (0..m.p.len()).map(|i| r.skin(m.p[i] * f, &m.j[i].map(|j| r.mirror[j as usize] as u8), &m.w[i])).collect(),
                };
                v.extend(m.dense(&q));
            }
        }
        Grid::new(0.012, v.into_iter())
    };
    let g0 = skeleton(None);
    let d0: Vec<Vec<f32>> = meshes.iter().map(|m| if m.sys == "bone" { vec![] } else { m.p.iter().map(|p| g0.near(*p, far)).collect() }).collect();

    // Parts that touch at rest
    let dense: Vec<Vec<Vec3>> = meshes.iter().map(|m| m.dense(&m.p)).collect();
    let bounds: Vec<(Vec3, Vec3)> = meshes.iter().map(|m| (m.p.iter().copied().reduce(Vec3::min).unwrap(), m.p.iter().copied().reduce(Vec3::max).unwrap())).collect();
    let mut touch: Vec<(usize, usize, Vec<u32>)> = vec![];
    let grids: Vec<Grid> = dense.iter().map(|d| Grid::new(0.006, d.iter().copied())).collect();
    for &i in &soft {
        for &k in &soft {
            if i == k || bounds[i].0.cmpgt(bounds[k].1 + 0.002).any() || bounds[k].0.cmpgt(bounds[i].1 + 0.002).any() {
                continue;
            }
            let v: Vec<u32> = (0..meshes[i].p.len() as u32).filter(|&q| grids[k].near(meshes[i].p[q as usize], 0.003) < 0.0022).collect();
            if v.len() >= 4 {
                touch.push((i, k, v));
            }
        }
    }
    println!("{} parts, {} pairs that touch", soft.len(), touch.len());

    let mut worst: BTreeMap<(u8, String), (f32, String)> = BTreeMap::new();
    let mut note = |kind: u8, what: String, v: f32, pose: &str| {
        let e = worst.entry((kind, what)).or_insert((0.0, String::new()));
        if v > e.0 {
            *e = (v, pose.to_string());
        }
    };
    for q in poses.as_array().unwrap() {
        let name = q["name"].as_str().unwrap();
        rig.pose.fill(0.0);
        for (k, v) in q["dofs"].as_object().unwrap() {
            let i = rig.dof(k).unwrap_or_else(|| panic!("no joint angle {k}"));
            rig.pose[i] = v.as_f64().unwrap() as f32;
        }
        rig.update();
        let g = skeleton(Some(&rig));
        let at: Vec<Vec<Vec3>> = meshes.iter().map(|m| m.posed(&rig)).collect();
        for &i in &soft {
            let m = &meshes[i];
            let mut drift: Vec<f32> = (0..m.p.len()).map(|v| g.near(at[i][v], far) - d0[i][v]).collect();
            note(0, m.name.clone(), share(&mut drift, 0.97), name);
            let mut r: Vec<f32> = m
                .edges
                .iter()
                .filter_map(|e| {
                    let l = rest[i][e[0] as usize].distance(rest[i][e[1] as usize]);
                    (l > 0.002).then(|| at[i][e[0] as usize].distance(at[i][e[1] as usize]) / l)
                })
                .collect();
            note(2, m.name.clone(), share(&mut r, 0.98), name);
        }
        let grids: HashMap<usize, Grid> = touch.iter().map(|t| t.1).collect::<std::collections::BTreeSet<_>>().into_iter().map(|k| (k, Grid::new(0.008, meshes[k].dense(&at[k]).into_iter()))).collect();
        for (i, k, v) in &touch {
            let mut d: Vec<f32> = v.iter().map(|&q| grids[k].near(at[*i][q as usize], 0.08)).collect();
            note(1, format!("{} | {}", meshes[*i].name, meshes[*k].name), share(&mut d, 0.6), name);
        }
    }
    for (kind, title, min, unit) in [(0u8, "Drift from the skeleton", 0.014, "mm"), (1, "Come apart", 0.010, "mm"), (2, "Stretched surface", 2.2, "x")] {
        println!("\n{title}");
        let mut v: Vec<_> = worst.iter().filter(|x| x.0.0 == kind && x.1.0 > min && only.as_ref().is_none_or(|o| x.0.1.contains(o))).collect();
        v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        for ((_, what), (x, pose)) in v.iter().take(70) {
            println!("  {:6.1} {unit}  {what}   ({pose})", if kind == 2 { *x } else { x * 1000.0 });
        }
        println!("  {} in all", v.len());
    }
}
