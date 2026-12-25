//! The second shape of the body: every structure as it lies in a woman.
use crate::{Part, classify::SYS, rig::Rig};
use serde_json::json;
use std::io::Write;

/// The finished surfaces and centrelines, for the program that works out the female shape
pub fn dump(dir: &str, parts: &[Part], rg: &Rig) {
    std::fs::create_dir_all(dir).unwrap();
    let file = |n: &str| std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{n}")).unwrap());
    let (mut fp, mut fn_, mut ft, mut fl) = (file("shape_v.f32"), file("shape_n.f32"), file("shape_t.u32"), file("shape_l.f32"));
    let (mut nv, mut nt, mut nl) = (0, 0, 0);
    let mut list = vec![];
    for p in parts {
        for v in &p.pos {
            v.to_array().iter().for_each(|x| fp.write_all(&x.to_le_bytes()).unwrap());
        }
        for k in 0..p.pos.len() {
            p.nrm.get(k).copied().unwrap_or_default().to_array().iter().for_each(|x| fn_.write_all(&x.to_le_bytes()).unwrap());
        }
        p.tri.iter().flatten().for_each(|i| ft.write_all(&i.to_le_bytes()).unwrap());
        for q in p.lines.iter().flatten() {
            [q.p.x, q.p.y, q.p.z, q.r].iter().for_each(|x| fl.write_all(&x.to_le_bytes()).unwrap());
        }
        let points: Vec<usize> = p.lines.iter().map(|l| l.len()).collect();
        let n: usize = points.iter().sum();
        list.push(json!({ "n": p.name, "d": p.side, "s": SYS[p.sys], "m": p.mat, "x": p.mirrored, "z": p.piece, "p": p.path, "v": [nv, p.pos.len()], "t": [nt, p.tri.len()], "l": [nl, n], "ls": points }));
        (nv, nt, nl) = (nv + p.pos.len(), nt + p.tri.len(), nl + n);
    }
    let joints: Vec<_> = rg.joints.iter().map(|j| json!({ "n": j.name, "p": j.pivot })).collect();
    std::fs::write(format!("{dir}/shape.json"), serde_json::to_vec(&json!({ "parts": list, "joints": joints })).unwrap()).unwrap();
}
