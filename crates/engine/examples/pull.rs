//! Lists the muscles that do not get shorter as they contract, in the movement that the app shows them in.
//!     pull <packs dir> <pulls.json> [all]     with WOMAN=1 in the environment, in her body
//! `pulls.json` comes from `app/test/pulls.ts`. Each line gives the change in length from rest to full contraction,
//! then the length at each step as a share of the length in the resting body. `all` lists every muscle.
use engine::{atlas::Atlas, pack, shape::{self, Shape}};
use glam::Vec3;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = &a[1];
    let atlas = Atlas::new(&pack::inflate(&format!("{dir}/atlas.bin"))).unwrap();
    let list: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let her = std::env::var("WOMAN").ok().and(atlas.man.shape.as_ref()).map(|d| Shape::new(d, &pack::inflate(&format!("{dir}/{}", d.file))));
    let lies = |p: Vec3, skin: bool| p + her.as_ref().map_or(Vec3::ZERO, |s| s.shift(p, skin));
    let mut rig = shape::rig(&atlas, &|p| lies(p, false));
    let mut longer = 0;
    for m in list.as_array().unwrap() {
        let names: Vec<&str> = m["parts"].as_array().unwrap().iter().filter_map(|n| n.as_str()).collect();
        let ids: Vec<usize> = (0..atlas.man.parts.len()).filter(|&i| names.contains(&atlas.man.parts[i].n.as_str()) && !atlas.man.parts[i].q.is_empty()).collect();
        if ids.is_empty() {
            println!("{:38} has no line to measure", m["name"].as_str().unwrap());
            continue;
        }
        let mut length = |pose: &serde_json::Value| -> f32 {
            rig.pose.fill(0.0);
            for (k, v) in pose.as_object().into_iter().flatten() {
                let i = rig.dof(k).unwrap_or_else(|| panic!("no joint angle {k}"));
                rig.pose[i] = v.as_f64().unwrap() as f32;
            }
            rig.update();
            let line = |i: usize| atlas.man.parts[i].q.iter().map(|s| rig.skin_part(i, lies(Vec3::new(s.0, s.1, s.2), atlas.parts[i].outer), &s.3, &s.4)).collect::<Vec<Vec3>>();
            ids.iter().map(|&i| line(i).windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()).sum()
        };
        let rest = length(&serde_json::Value::Null);
        let at: Vec<f32> = m["poses"].as_array().unwrap().iter().map(|p| length(p) / rest).collect();
        let change = at[at.len() - 1] - at[0];
        longer += (change > 0.005) as usize;
        if change > -0.005 || a.len() > 3 {
            let steps: Vec<String> = at.iter().map(|x| format!("{x:.3}")).collect();
            println!("{:38} {:18} {:+6.1}% {:+6.1} mm   {}", m["name"].as_str().unwrap(), m["movement"].as_str().unwrap(), change * 100.0, change * rest * 1000.0, steps.join(" "));
        }
    }
    println!("{longer} of {} muscles get longer", list.as_array().unwrap().len());
}
