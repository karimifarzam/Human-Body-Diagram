//! Joint angles in, dual quaternions out.
use crate::atlas::{DofDesc, JointDesc};
use glam::{Mat3, Quat, Vec3, Vec4};

#[derive(Clone, Copy)]
pub struct Rigid {
    pub r: Quat,
    pub t: Vec3,
}

impl Rigid {
    pub const ID: Rigid = Rigid { r: Quat::IDENTITY, t: Vec3::ZERO };
    pub fn apply(&self, p: Vec3) -> Vec3 {
        self.r * p + self.t
    }
    fn mul(&self, o: &Rigid) -> Rigid {
        Rigid { r: self.r * o.r, t: self.r * o.t + self.t }
    }
    /// (real, dual) as xyzw vectors
    pub fn dual(&self) -> [Vec4; 2] {
        let q = self.r;
        let d = Quat::from_xyzw(self.t.x * 0.5, self.t.y * 0.5, self.t.z * 0.5, 0.0) * q;
        [Vec4::from(q), Vec4::from(d)]
    }
}

pub struct Rig {
    pub names: Vec<String>,
    parent: Vec<i32>,
    pivot: Vec<Vec3>,
    orient: Vec<Option<usize>>,
    dofs: Vec<DofDesc>,
    /// degrees, or 0..1 for slides
    pub pose: Vec<f32>,
    pub world: Vec<Rigid>,
    pub mirror: Vec<usize>,
    pub at_rest: bool,
}

impl Rig {
    pub fn new(joints: &[JointDesc], dofs: Vec<DofDesc>) -> Rig {
        let names: Vec<String> = joints.iter().map(|j| j.name.clone()).collect();
        let mirror = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let m = if let Some(b) = n.strip_suffix(".l") { format!("{b}.r") } else if let Some(b) = n.strip_suffix(".r") { format!("{b}.l") } else { return i };
                names.iter().position(|x| *x == m).unwrap_or(i)
            })
            .collect();
        Rig {
            parent: joints.iter().map(|j| j.parent).collect(),
            pivot: joints.iter().map(|j| j.pivot.into()).collect(),
            orient: joints.iter().map(|j| j.orient).collect(),
            pose: vec![0.0; dofs.len()],
            world: vec![Rigid::ID; joints.len()],
            names,
            mirror,
            dofs,
            at_rest: true,
        }
    }

    pub fn dof(&self, name: &str) -> Option<usize> {
        self.dofs.iter().position(|d| d.name == name)
    }

    pub fn limits(&self, i: usize) -> [f32; 2] {
        [self.dofs[i].min, self.dofs[i].max]
    }

    pub fn update(&mut self) {
        self.world = self.solve(&self.pose);
        self.at_rest = self.pose.iter().all(|v| v.abs() < 1e-5);
    }

    pub fn solve(&self, pose: &[f32]) -> Vec<Rigid> {
        let n = self.parent.len();
        let mut rot = vec![Quat::IDENTITY; n];
        let mut off = vec![Vec3::ZERO; n];
        for (d, &v) in self.dofs.iter().zip(pose) {
            if v == 0.0 {
                continue;
            }
            for x in &d.d {
                let a = Vec3::from(x.a);
                if x.t {
                    off[x.j] += a * v * x.k;
                } else {
                    // Breathing is a 0..1 slide that also swings the ribs
                    let deg = if d.max <= 1.0 { v * x.k } else { (v * x.k).to_radians() };
                    rot[x.j] = rot[x.j] * Quat::from_axis_angle(a, deg);
                }
            }
        }
        let mut w: Vec<Rigid> = Vec::with_capacity(n);
        for j in 0..n {
            let p = self.pivot[j];
            let par = if self.parent[j] < 0 { Rigid::ID } else { w[self.parent[j] as usize] };
            let at = par.apply(p);
            let base = match self.orient[j] {
                Some(o) => w[o].r,
                None => par.r,
            };
            let r = base * rot[j];
            w.push(Rigid { r, t: at + base * off[j] - r * p });
        }
        w
    }

    /// World axis and pivot of the first rotation a DOF drives.
    pub fn axis(&self, i: usize) -> Option<(Vec3, Vec3)> {
        let x = self.dofs[i].d.iter().find(|x| !x.t)?;
        let par = if self.parent[x.j] < 0 { Rigid::ID } else { self.world[self.parent[x.j] as usize] };
        Some((par.apply(self.pivot[x.j]), par.r * Vec3::from(x.a)))
    }

    pub fn pivot(&self, j: usize) -> Vec3 {
        self.world[j].apply(self.pivot[j])
    }

    pub fn skin(&self, p: Vec3, j: &[u8; 4], w: &[f32; 4]) -> Vec3 {
        if self.at_rest {
            return p;
        }
        blend(&self.world, p, j, w)
    }
}

/// Dual-quaternion blend, matching the vertex shader.
pub fn blend(world: &[Rigid], p: Vec3, j: &[u8; 4], w: &[f32; 4]) -> Vec3 {
    let mut q = Vec4::ZERO;
    let mut d = Vec4::ZERO;
    let q0 = Vec4::from(world[j[0] as usize].r);
    for k in 0..4 {
        if w[k] <= 0.0 {
            continue;
        }
        let [a, b] = world[j[k] as usize].dual();
        let s = if a.dot(q0) < 0.0 { -w[k] } else { w[k] };
        q += a * s;
        d += b * s;
    }
    let l = 1.0 / q.length();
    let (q, d) = (Quat::from_vec4(q * l), Quat::from_vec4(d * l));
    let t = d * q.conjugate();
    q * p + Vec3::new(t.x, t.y, t.z) * 2.0
}

#[allow(dead_code)]
pub fn basis(z: Vec3) -> Mat3 {
    let (x, y) = z.any_orthonormal_pair();
    Mat3::from_cols(x, y, z)
}
