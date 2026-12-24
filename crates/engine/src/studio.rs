//! The lighting set: six softboxes and a dim dome, fixed to the viewer like a photo studio
//! in which the body is turned. Also draws the low-discrepancy light samples.
use glam::{Vec2, Vec3, Vec4};

pub struct Studio {
    /// view-space axis (right, up, toward viewer), sharpness, colour
    lobes: [(Vec3, f32, Vec3); 6],
    sky: [f32; 2],
}

impl Studio {
    pub fn dark() -> Studio {
        Studio {
            lobes: [
                (Vec3::new(-0.58, 0.66, 0.50), 18.0, Vec3::new(1.0, 0.93, 0.84) * 19.0),
                (Vec3::new(0.86, 0.10, 0.50), 5.0, Vec3::new(0.72, 0.84, 1.0) * 0.36),
                (Vec3::new(-0.86, 0.22, -0.48), 13.0, Vec3::new(0.86, 0.92, 1.0) * 4.6),
                (Vec3::new(0.80, 0.42, -0.46), 14.0, Vec3::new(1.0, 0.95, 0.88) * 7.0),
                (Vec3::new(0.05, 1.0, 0.12), 6.0, Vec3::new(1.0, 0.97, 0.94) * 0.9),
                (Vec3::new(0.15, -0.55, 0.82), 4.0, Vec3::new(1.0, 0.86, 0.76) * 0.16),
            ],
            sky: [0.10, 0.02],
        }
    }

    pub fn light() -> Studio {
        let mut s = Studio::dark();
        s.sky = [0.62, 0.42];
        s.lobes[0].2 *= 0.82;
        s.lobes[2].2 *= 0.45;
        s.lobes[3].2 *= 0.55;
        s.lobes[1].2 *= 1.7;
        s
    }

    pub fn uniforms(&self, axes: (Vec3, Vec3, Vec3)) -> [Vec4; 12] {
        let mut o = [Vec4::ZERO; 12];
        for (i, (d, k, c)) in self.lobes.iter().enumerate() {
            o[i * 2] = self.world(*d, axes).extend(*k);
            o[i * 2 + 1] = c.extend(0.0);
        }
        o[9].w = self.sky[0];
        o[11].w = self.sky[1];
        o
    }

    fn world(&self, d: Vec3, (r, u, b): (Vec3, Vec3, Vec3)) -> Vec3 {
        (r * d.x + u * d.y + b * d.z).normalize()
    }

    pub fn key(&self, axes: (Vec3, Vec3, Vec3)) -> Vec3 {
        self.world(self.lobes[0].0, axes)
    }

    fn radiance(&self, d: Vec3, axes: (Vec3, Vec3, Vec3)) -> Vec3 {
        let t = d.y * 0.5 + 0.5;
        let mut c = Vec3::new(1.0, 0.98, 0.95) * (self.sky[1] + (self.sky[0] - self.sky[1]) * t);
        for (a, k, col) in &self.lobes {
            c += *col * ((d.dot(self.world(*a, axes)) - 1.0) * k).exp();
        }
        c
    }

    /// Light direction and radiance / probability for sample `i`, chosen in proportion to power.
    pub fn sample(&self, i: u32, axes: (Vec3, Vec3, Vec3)) -> (Vec3, Vec3) {
        // R3 sequence
        let g = 1.220_744_1f64;
        let h = |k: i32| ((0.5 + (i as f64 + 1.0) / g.powi(k)) % 1.0) as f32;
        let (pick, u) = (h(1), Vec2::new(h(2), h(3)));
        let tau = std::f32::consts::TAU;
        let lum = |c: Vec3| c.dot(Vec3::new(0.3, 0.6, 0.1));
        let mut w: Vec<f32> = self.lobes.iter().map(|(_, k, c)| lum(*c) * tau / k * (1.0 - (-2.0 * k).exp())).collect();
        w.push(2.0 * tau * (self.sky[0] + self.sky[1]) * 0.5);
        let total: f32 = w.iter().sum();
        let mut x = pick * total;
        let mut n = 0;
        while n < 6 && x > w[n] {
            x -= w[n];
            n += 1;
        }
        let (z, phi) = if n < 6 {
            let k = self.lobes[n].1;
            (1.0 + (u.x + (1.0 - u.x) * (-2.0 * k).exp()).ln() / k, u.y * tau)
        } else {
            (1.0 - 2.0 * u.x, u.y * tau)
        };
        let axis = if n < 6 { self.world(self.lobes[n].0, axes) } else { Vec3::Y };
        let (t, b) = axis.any_orthonormal_pair();
        let r = (1.0 - z * z).max(0.0).sqrt();
        let d = (t * (r * phi.cos()) + b * (r * phi.sin()) + axis * z).normalize();
        let mut pdf = w[6] / total / (2.0 * tau);
        for (k, (a, s, _)) in self.lobes.iter().enumerate() {
            let norm = tau / s * (1.0 - (-2.0 * s).exp());
            pdf += w[k] / total * ((d.dot(self.world(*a, axes)) - 1.0) * s).exp() / norm;
        }
        (d, self.radiance(d, axes) / pdf)
    }
}
