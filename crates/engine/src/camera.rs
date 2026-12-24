//! Orbit camera with a long lens, eased flights and room left for the interface.
use glam::{Mat4, Vec2, Vec3, Vec4};

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub target: Vec3,
    /// radians; 0 looks at the front of the body
    pub yaw: f32,
    pub pitch: f32,
    /// radius of the sphere that fills the free area
    pub span: f32,
}

pub struct Camera {
    pub now: View,
    goal: View,
    fly: Option<(View, View, f32, f32)>,
    pub size: Vec2,
    /// interface insets in pixels: left, top, right, bottom
    pub inset: Vec4,
    inset_goal: Vec4,
    pub vel: Vec2,
}

const TAN: f32 = 0.213; // half of a 24 degree field of view

impl Camera {
    pub fn new() -> Camera {
        let v = View { target: Vec3::new(0.0, 0.88, -0.01), yaw: 0.35, pitch: 0.06, span: 0.93 };
        Camera { now: v, goal: v, fly: None, size: Vec2::new(800.0, 600.0), inset: Vec4::ZERO, inset_goal: Vec4::ZERO, vel: Vec2::ZERO }
    }

    pub fn goal(&self) -> View {
        self.fly.map_or(self.goal, |f| f.1)
    }

    pub fn set(&mut self, v: View) {
        self.now = v;
        self.goal = v;
        self.fly = None;
    }

    pub fn fly(&mut self, mut v: View, secs: f32) {
        // Take the short way round
        let tau = std::f32::consts::TAU;
        v.yaw = self.now.yaw + (v.yaw - self.now.yaw + tau * 1.5).rem_euclid(tau) - tau * 0.5;
        v.pitch = v.pitch.clamp(-1.45, 1.45);
        self.vel = Vec2::ZERO;
        if secs <= 0.0 {
            self.set(v);
        } else {
            self.fly = Some((self.now, v, 0.0, secs));
            self.goal = v;
        }
    }

    pub fn set_inset(&mut self, v: Vec4, snap: bool) {
        self.inset_goal = v;
        if snap {
            self.inset = v;
        }
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.fly = None;
        let k = 4.2 / self.free().y.min(900.0).max(300.0);
        self.goal.yaw -= dx * k;
        self.goal.pitch = (self.goal.pitch + dy * k).clamp(-1.45, 1.45);
        self.now.yaw = self.goal.yaw;
        self.now.pitch = self.goal.pitch;
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.fly = None;
        let k = self.metres_per_pixel();
        let (r, u, _) = self.axes();
        let mv = r * (-dx * k) + u * (dy * k);
        self.goal.target = (self.goal.target + mv).clamp(Vec3::new(-0.7, -0.1, -0.5), Vec3::new(0.7, 1.9, 0.5));
        self.now.target = self.goal.target;
    }

    /// Zoom about a screen point so what is under the finger stays there.
    pub fn zoom(&mut self, f: f32, x: f32, y: f32) {
        self.fly = None;
        let old = self.goal.span;
        self.goal.span = (old * f).clamp(0.008, 1.6);
        let k = 1.0 - self.goal.span / old;
        let c = self.centre();
        let m = self.metres_per_pixel();
        let (r, u, _) = self.axes();
        self.goal.target += (r * (x - c.x) - u * (y - c.y)) * m * k;
    }

    pub fn update(&mut self, dt: f32) -> bool {
        let before = (self.now, self.inset);
        if let Some((a, b, t, len)) = self.fly {
            let t = t + dt;
            let s = (t / len).min(1.0);
            // smootherstep; zoom moves in log space so speed feels even
            let e = s * s * s * (s * (s * 6.0 - 15.0) + 10.0);
            // Rise a little on long journeys so the way there stays legible
            let far = (a.target.distance(b.target) / (a.span + b.span)).min(1.5);
            let arc = 1.0 + 0.35 * far * (std::f32::consts::PI * e).sin();
            self.now = View {
                target: a.target.lerp(b.target, e),
                yaw: a.yaw + (b.yaw - a.yaw) * e,
                pitch: a.pitch + (b.pitch - a.pitch) * e,
                span: (a.span.ln() + (b.span.ln() - a.span.ln()) * e).exp() * arc,
            };
            self.fly = if s >= 1.0 {
                self.now = b;
                None
            } else {
                Some((a, b, t, len))
            };
        } else {
            if self.vel.length_squared() > 1.0 {
                let v = self.vel;
                self.orbit(v.x * dt, v.y * dt);
                self.vel = v * (-dt * 5.0).exp();
                if self.vel.length_squared() < 40.0 {
                    self.vel = Vec2::ZERO;
                }
            }
            let k = 1.0 - (-dt * 16.0).exp();
            self.now.span += (self.goal.span - self.now.span) * k;
            self.now.target += (self.goal.target - self.now.target) * k;
            if (self.now.span / self.goal.span - 1.0).abs() < 5e-4 && self.now.target.distance(self.goal.target) < 2e-6 + 1e-4 * self.goal.span {
                self.now = self.goal;
            }
        }
        let k = 1.0 - (-dt * 9.0).exp();
        self.inset += (self.inset_goal - self.inset) * k;
        if (self.inset - self.inset_goal).abs().max_element() < 0.25 {
            self.inset = self.inset_goal;
        }
        before != (self.now, self.inset)
    }

    pub fn moving(&self) -> bool {
        self.fly.is_some() || self.now != self.goal || self.inset != self.inset_goal || self.vel != Vec2::ZERO
    }

    fn free(&self) -> Vec2 {
        self.room(self.inset)
    }

    fn room(&self, i: Vec4) -> Vec2 {
        (self.size - Vec2::new(i.x + i.z, i.y + i.w)).max(Vec2::splat(80.0))
    }

    /// Target and span that show the box `e` (right, up and depth, each min then max) in the area
    /// left free by the interface once it has settled.
    pub fn fit(&self, e: [f32; 6], yaw: f32, pitch: f32, margin: f32) -> [f32; 4] {
        let (r, u, b) = Camera::axes_at(yaw, pitch);
        let f = self.room(self.inset_goal);
        let m = f.min_element();
        let half = |k: usize| (e[k + 1] - e[k]) * 0.5;
        let span = (half(0) * m / f.x).max(half(2) * m / f.y) * margin + half(4) * TAN * 0.5;
        let t = r * (e[0] + e[1]) * 0.5 + u * (e[2] + e[3]) * 0.5 + b * (e[4] + e[5]) * 0.5;
        [t.x, t.y, t.z, span.clamp(0.012, 1.6)]
    }

    /// Centre of the free area in pixels
    pub fn centre(&self) -> Vec2 {
        Vec2::new(self.inset.x, self.inset.y) + self.free() * 0.5
    }

    pub fn distance(&self) -> f32 {
        // span fills the smaller side of the free area
        let f = self.free();
        self.now.span / (TAN * (f.min_element() / self.size.y).max(0.05))
    }

    pub fn metres_per_pixel(&self) -> f32 {
        2.0 * self.now.span / self.free().min_element()
    }

    /// right, up, toward the viewer
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        Camera::axes_at(self.now.yaw, self.now.pitch)
    }

    pub fn axes_at(yaw: f32, pitch: f32) -> (Vec3, Vec3, Vec3) {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let b = Vec3::new(sy * cp, sp, cy * cp);
        let r = Vec3::new(cy, 0.0, -sy);
        (r, b.cross(r), b)
    }

    pub fn eye(&self) -> Vec3 {
        self.now.target + self.axes().2 * self.distance()
    }

    pub fn view(&self) -> Mat4 {
        let (r, u, b) = self.axes();
        let e = self.eye();
        Mat4::from_cols(Vec4::new(r.x, u.x, b.x, 0.0), Vec4::new(r.y, u.y, b.y, 0.0), Vec4::new(r.z, u.z, b.z, 0.0), Vec4::new(-r.dot(e), -u.dot(e), -b.dot(e), 1.0))
    }

    /// Reversed infinite-far projection (near plane only) with lens shift and sub-pixel jitter.
    pub fn proj(&self, jitter: Vec2) -> (Mat4, Vec4) {
        let (py, a) = (1.0 / TAN, self.size.x / self.size.y);
        let px = py / a;
        let c = self.centre();
        let sx = c.x / self.size.x * 2.0 - 1.0 + jitter.x * 2.0 / self.size.x;
        let sy = 1.0 - c.y / self.size.y * 2.0 - jitter.y * 2.0 / self.size.y;
        let near = self.near();
        let m = Mat4::from_cols(Vec4::new(px, 0.0, 0.0, 0.0), Vec4::new(0.0, py, 0.0, 0.0), Vec4::new(-sx, -sy, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0));
        (m, Vec4::new(1.0 / px, 1.0 / py, sx, sy))
    }

    pub fn near(&self) -> f32 {
        (self.distance() * 0.1).clamp(0.01, 0.5)
    }

    /// Pixel position and view depth of a world point
    pub fn project(&self, p: Vec3) -> Vec3 {
        let (m, _) = self.proj(Vec2::ZERO);
        let c = m * self.view() * p.extend(1.0);
        Vec3::new((c.x / c.w * 0.5 + 0.5) * self.size.x, (0.5 - c.y / c.w * 0.5) * self.size.y, c.w)
    }

    /// Origin and unit direction through a pixel
    pub fn ray(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let (_, k) = self.proj(Vec2::ZERO);
        let (nx, ny) = (x / self.size.x * 2.0 - 1.0, 1.0 - y / self.size.y * 2.0);
        let (r, u, b) = self.axes();
        let d = r * ((nx - k.z) * k.x) + u * ((ny - k.w) * k.y) - b;
        (self.eye(), d.normalize())
    }
}
