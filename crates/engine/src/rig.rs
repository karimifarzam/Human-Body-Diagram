//! Joint angles in, dual quaternions out.
use crate::atlas::{DofDesc, GlideDesc, JointDesc, PartDesc};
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
    /// (real, dual) as xyzw vectors
    pub fn dual(&self) -> [Vec4; 2] {
        let q = self.r;
        let d = Quat::from_xyzw(self.t.x * 0.5, self.t.y * 0.5, self.t.z * 0.5, 0.0) * q;
        [Vec4::from(q), Vec4::from(d)]
    }
}

/// Stations along a muscle's track, and the joint number that stands for the first of them
pub const STOPS: usize = 16;
pub const STOP: u8 = 240;

struct Pin {
    p: Vec3,
    broad: f32,
    j: [u8; 4],
    w: [f32; 4],
}

struct Stop {
    p: Vec3,
    dir: Vec3,
    /// distance along the resting track, and how far off it the station lies
    s: f32,
    off: Vec3,
    /// share of belly: tendon keeps its length
    give: f32,
    /// direction in which the muscle is broad, across `dir`, and how flat it is there
    wide: Vec3,
    flat: f32,
}

/// What one stretch of a track slides over: a ball, or a ball drawn out along the three axes
#[derive(Clone, Copy)]
struct Over {
    leg: usize,
    joint: usize,
    body: Body,
    /// distance the middle of the muscle keeps from the centre, and the share of its resting bulge
    /// that takes at rest
    clear: f32,
    need: f32,
}

#[derive(Clone, Copy)]
struct Body {
    o: Vec3,
    turn: Quat,
    axes: Vec3,
    r: f32,
    /// direction that cannot be passed
    shut: Vec3,
}

impl Body {
    fn moved(&self, w: &Rigid) -> Body {
        Body { o: w.apply(self.o), turn: w.r * self.turn, ..*self }
    }
    /// Into the space where it is a ball, and back
    fn local(&self, p: Vec3) -> Vec3 {
        self.turn.conjugate() * (p - self.o) / self.axes
    }
    fn world(&self, p: Vec3) -> Vec3 {
        self.o + self.turn * (p * self.axes)
    }
    /// Outward from the surface near a point, 1 long when the point is on it
    fn out(&self, p: Vec3) -> Vec3 {
        let q = self.local(p);
        self.turn * (q / self.axes).normalize_or(Vec3::Z) * (q.length() / self.r)
    }
}

/// How a muscle or long tendon runs: pinned to bones at its ends and wherever one holds it on the way.
/// Its stations slide along between the pins as the belly shortens.
pub struct Track {
    part: usize,
    pins: Vec<Pin>,
    /// distance of each pin along the resting track
    at: Vec<f32>,
    round: Option<Over>,
    stops: Vec<Stop>,
    /// part whose station carries the last pin
    onto: Option<usize>,
    /// for a strip of a sheet, the parts that make it up
    sheet: Option<[usize; 3]>,
}

/// A bone that hangs from its joint and slides on a rounded body, as the shoulder blade does on the ribs
struct Glide {
    j: usize,
    on: usize,
    body: Body,
    /// points that touch, and how far out each is at rest
    p: [(Vec3, f32); 2],
}

impl Glide {
    /// The smallest turn about the joint that brings both points back to the surface
    fn hold(&self, chest: &Rigid, w: Rigid, pivot: Vec3) -> Rigid {
        let body = self.body.moved(chest);
        let (at, mut q) = (w.apply(pivot), w.r);
        for _ in 0..5 {
            let [(a, e), (b, f)] = self.p.map(|(p, rest)| {
                let arm = q * (p - pivot);
                let l = body.local(at + arm);
                let d = l.length();
                let up = body.turn * (l / body.axes) / d;
                // It may lift off a little, but not sink in
                let want = d.clamp(rest - 0.001 * up.length(), rest + 0.007 * up.length());
                (arm.cross(up), want - d)
            });
            let (aa, ab, bb) = (a.length_squared() + 1e-6, a.dot(b), b.length_squared() + 1e-6);
            let det = aa * bb - ab * ab;
            q = Quat::from_scaled_axis(a * ((e * bb - f * ab) / det) + b * ((f * aa - e * ab) / det)) * q;
        }
        Rigid { r: q, t: at - q * pivot }
    }
}

/// Stations that stand for a strip in the grid its sheet shares
const ROWS: [usize; 5] = [0, 4, 8, 11, 15];

pub struct Rig {
    pub tracks: Vec<Track>,
    /// solved stations, same order as `tracks`
    pub placed: Vec<[Rigid; STOPS]>,
    /// track index by part
    pub slot: Vec<Option<usize>>,
    pub names: Vec<String>,
    parent: Vec<i32>,
    pivot: Vec<Vec3>,
    orient: Vec<Option<usize>>,
    dofs: Vec<DofDesc>,
    glides: Vec<Glide>,
    /// degrees, or 0..1 for slides
    pub pose: Vec<f32>,
    pub world: Vec<Rigid>,
    /// the turn each joint hands on to the next: its own, but for a gliding bone the one its angles ask for
    lead: Vec<Quat>,
    pub mirror: Vec<usize>,
    pub at_rest: bool,
    /// goes up whenever things may have moved
    pub turn: u64,
}

impl Rig {
    /// `at` says where each place that the atlas gives lies in the body shown
    pub fn new(joints: &[JointDesc], mut dofs: Vec<DofDesc>, glides: &[GlideDesc], at: &dyn Fn(Vec3) -> Vec3) -> Rig {
        let glides = glides
            .iter()
            .map(|g| {
                let (o, axes) = stretch(at, g.o.into(), g.axes.into());
                let body = Body { o, turn: Quat::IDENTITY, axes, r: 1.0, shut: Vec3::ZERO };
                Glide { j: g.j, on: g.on, body, p: g.p.map(|p| (at(p.into()), body.local(at(p.into())).length())) }
            })
            .collect();
        // Axes that follow a bone turn with it; those square to the body stay so
        for x in dofs.iter_mut().flat_map(|d| &mut d.d).filter(|x| !x.t) {
            let (a, p) = (Vec3::from(x.a), Vec3::from(joints[x.j].pivot));
            if a.abs().max_element() < 0.9999 * a.length() {
                x.a = ((at(p + a * 0.012) - at(p - a * 0.012)).normalize() * a.length()).into();
            }
        }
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
            tracks: vec![],
            placed: vec![],
            slot: vec![],
            parent: joints.iter().map(|j| j.parent).collect(),
            pivot: joints.iter().map(|j| at(j.pivot.into())).collect(),
            orient: joints.iter().map(|j| j.orient).collect(),
            pose: vec![0.0; dofs.len()],
            world: vec![Rigid::ID; joints.len()],
            lead: vec![Quat::IDENTITY; joints.len()],
            glides,
            names,
            mirror,
            dofs,
            at_rest: true,
            turn: 0,
        }
    }

    pub fn dof(&self, name: &str) -> Option<usize> {
        self.dofs.iter().position(|d| d.name == name)
    }

    pub fn limits(&self, i: usize) -> [f32; 2] {
        [self.dofs[i].min, self.dofs[i].max]
    }

    /// The track of a muscle as the atlas describes it; `mirror` for the twin on the right, whose parts
    /// `own` gives for those on the left
    pub fn add_track(&mut self, part: usize, d: &PartDesc, own: impl Fn(usize) -> Option<usize>, mirror: bool, at: &dyn Fn(Vec3) -> Vec3) {
        let side = |x: f32, y: f32, z: f32| Vec3::new(if mirror { -x } else { x }, y, z);
        let twin = |j: u8| if mirror && j < STOP { self.mirror[j as usize] as u8 } else { j };
        let pins: Vec<Pin> = d.u.iter().zip(&d.ub).map(|(s, b)| Pin { p: at(side(s.0, s.1, s.2)), broad: *b, j: s.3.map(twin), w: s.4 }).collect();
        let c0: Vec<Vec3> = d.us.iter().map(|s| side(s[0], s[1], s[2])).collect();
        let c: Vec<Vec3> = c0.iter().map(|c| at(*c)).collect();
        let line: Vec<Vec3> = pins.iter().map(|p| p.p).collect();
        let mut round = d.uw.as_ref().map(|v| {
            let [o, shut] = [v.o, v.shut].map(|a| side(a[0], a[1], a[2]));
            let old = Vec3::from(v.axes) * v.r;
            let (o, new) = stretch(at, o, old);
            let axes = Vec3::from(v.axes) * new / old;
            Over { leg: v.pin, joint: twin(v.on) as usize, body: Body { o, turn: Quat::IDENTITY, axes, r: v.r, shut }, clear: v.clear * (new / old).element_product().cbrt(), need: 1.0 }
        });
        let way = Way::new(&line, round.map(|v| (v.leg, v.body)));
        let stops: Vec<Stop> = (0..STOPS)
            .map(|k| {
                let f = k as f32 / (STOPS - 1) as f32;
                let i = d.uf[1..].iter().position(|x| f <= x + 1e-5).unwrap_or(pins.len() - 2);
                let s = way.at[i] + (f - d.uf[i]) / (d.uf[i + 1] - d.uf[i]) * (way.at[i + 1] - way.at[i]);
                let (dir, w) = (heading(&c, k), side(d.us[k][4], d.us[k][5], d.us[k][6]));
                let w = (at(c0[k] + w * 0.01) - at(c0[k] - w * 0.01)).normalize_or_zero() * w.length();
                let wide = w.reject_from(dir).normalize_or(dir.any_orthonormal_vector());
                Stop { p: c[k], dir, s, off: c[k] - way.place(s), give: d.us[k][3], wide, flat: w.length().min(1.0) }
            })
            .collect();
        if let Some(v) = &mut round {
            let on = |s: &&Stop| s.s >= way.at[v.leg] && s.s <= way.at[v.leg + 1];
            v.need = bulge(v.body.o, v.clear, stops.iter().filter(on).map(|s| (way.place(s.s), s.off, s.p.distance(v.body.o))));
        }
        self.slot[part] = Some(self.tracks.len());
        self.tracks.push(Track { part, pins, at: way.at, round, stops, onto: d.uo.and_then(&own), sheet: d.ug.map(|g| g.1.map(|p| own(p).unwrap())) });
        self.placed.push([Rigid::ID; STOPS]);
    }

    /// Where the stations of a track are in the present pose, and how they are turned
    fn place(&self, t: &Track) -> [Rigid; STOPS] {
        let last = t.pins.len() - 1;
        let bone = |k: usize| -> (Vec3, Quat) {
            let p = &t.pins[k];
            let part = if k == last { t.onto.unwrap_or(t.part) } else { t.part };
            let own = self.slot[part].unwrap();
            let f = |i: usize| if p.j[i] >= STOP { self.placed[own][(p.j[i] - STOP) as usize] } else { self.world[p.j[i] as usize] };
            let (mut q, q0) = (Vec4::ZERO, Vec4::from(f(0).r));
            for i in 0..4 {
                if p.w[i] > 0.0 {
                    let a = Vec4::from(f(i).r);
                    q += a * if a.dot(q0) < 0.0 { -p.w[i] } else { p.w[i] };
                }
            }
            (mix(p.p, f, &p.w), Quat::from_vec4(q.normalize()))
        };
        let held: Vec<(Vec3, Quat)> = (0..=last).map(bone).collect();
        let line: Vec<Vec3> = held.iter().map(|h| h.0).collect();
        // How each straight stretch between two pins has turned
        let turn: Vec<Quat> = (0..last)
            .map(|i| {
                let q = held[i].1.slerp(held[i + 1].1, 0.5);
                let d = (t.pins[i + 1].p - t.pins[i].p).normalize_or(Vec3::Y);
                Quat::from_rotation_arc((q * d).normalize(), (line[i + 1] - line[i]).normalize_or(Vec3::Y)) * q
            })
            .collect();
        let body = t.round.map(|v| v.body.moved(&self.world[v.joint]));
        let way = Way::new(&line, t.round.zip(body).map(|(v, b)| (v.leg, b)));
        let at = &way.at;

        // The belly takes up the change in length; tendons keep theirs as long as that is possible
        let (rest, now) = (t.at[last], at[last]);
        let gap = |k: usize| if k == 0 { t.stops[0].s } else if k == STOPS { rest - t.stops[STOPS - 1].s } else { t.stops[k].s - t.stops[k - 1].s };
        let give = |k: usize| if k == 0 { 1.0 } else if k == STOPS { t.stops[STOPS - 1].give } else { (t.stops[k].give + t.stops[k - 1].give) * 0.5 };
        let soft: f32 = (0..=STOPS).map(|k| gap(k) * give(k)).sum();
        let e = ((now - rest) / soft.max(1e-6)).clamp(-0.65, 1.6);
        let whole: f32 = (0..=STOPS).map(|k| gap(k) * (1.0 + e * give(k))).sum();
        let scale = now / whole.max(1e-6);

        let mut c = [Vec3::ZERO; STOPS];
        let mut off = [Vec3::ZERO; STOPS];
        let mut base = [Quat::IDENTITY; STOPS];
        let mut leg = [0; STOPS];
        let mut s = 0.0;
        for k in 0..STOPS {
            s += gap(k) * (1.0 + e * give(k)) * scale;
            let i = (at[1..last].iter().filter(|x| **x < s).count()).min(last - 1);
            let u = ((s - at[i]) / (at[i + 1] - at[i]).max(1e-6)).clamp(0.0, 1.0);
            // The track keeps its shape between pins, whatever part of the muscle passes over it
            let r = t.at[i] + (t.at[i + 1] - t.at[i]) * u;
            let mut q = turn[i];
            for (j, d) in [(i.wrapping_sub(1), s - at[i]), (i + 1, at[i + 1] - s)] {
                if j < last {
                    let w = 0.5 * (1.0 - smooth(d / corner(at, i.max(j)).max(1e-6)));
                    q = q.slerp(turn[j], w);
                }
            }
            c[k] = way.place(s);
            off[k] = q * t.shift(r);
            // The broader end has the greater say in how the fibres between them are turned
            let (a, b) = (t.pins[i].broad * (1.0 - u), t.pins[i + 1].broad * u);
            base[k] = held[i].1.slerp(held[i + 1].1, b / (a + b));
            leg[k] = i;
        }
        // Over a joint the belly bulges only as far as it takes to clear the bone
        let snug = t.round.filter(|v| v.need > 0.05).map_or(1.0, |v| {
            let all = (0..STOPS).filter(|&k| leg[k] == v.leg).map(|k| (c[k], off[k], t.stops[k].p.distance(v.body.o)));
            (bulge(self.world[v.joint].apply(v.body.o), v.clear, all) / v.need).clamp(0.25, 1.0)
        });
        for k in 0..STOPS {
            c[k] += off[k] * if t.round.is_some_and(|v| v.leg == leg[k]) { snug } else { 1.0 };
        }
        let zone = (0.04 / rest).clamp(0.08, 0.3);
        std::array::from_fn(|k| {
            let (stop, h) = (&t.stops[k], heading(&c, k));
            let mut r = lean(base[k], stop, h);
            if let Some(v) = t.round.filter(|v| v.leg == leg[k]) {
                // What faced away from the ball at rest keeps facing away from it
                let was = r * v.body.out(stop.p).reject_from(stop.dir);
                let is = body.unwrap().out(c[k]).reject_from(h);
                let sure = smooth((was.length().min(is.length()) - 0.55) / 0.35);
                if sure > 0.0 {
                    r = Quat::from_axis_angle(h, was.cross(is).dot(h).atan2(was.dot(is)) * sure) * r;
                }
            }
            // Fibres turn with the bone they grow from
            let f = k as f32 / (STOPS - 1) as f32;
            if gap(0) < 1e-4 {
                r = r.slerp(held[0].1, 1.0 - smooth(f / zone));
            }
            r = r.slerp(held[last].1, 1.0 - smooth((1.0 - f) / zone));
            Rigid { r, t: c[k] - r * t.stops[k].p }
        })
    }

    pub fn update(&mut self) {
        (self.world, self.lead) = self.solve(&self.pose);
        // Tendons first, then the muscles that pull on them
        for first in [true, false] {
            for k in 0..self.tracks.len() {
                if self.tracks[k].onto.is_none() == first {
                    self.placed[k] = self.place(&self.tracks[k]);
                }
            }
        }
        // The strips of a sheet share one grid: a few rows from each, side by side
        let sheets: Vec<(usize, [Rigid; STOPS])> = (0..self.tracks.len())
            .filter_map(|k| {
                let all = self.tracks[k].sheet?.map(|p| self.slot[p].unwrap());
                Some((k, std::array::from_fn(|i| self.placed[all[(i / ROWS.len()).min(2)]][ROWS[i % ROWS.len()]])))
            })
            .collect();
        for (k, grid) in sheets {
            self.placed[k] = grid;
        }
        self.at_rest = self.pose.iter().all(|v| v.abs() < 1e-5);
        self.turn += 1;
    }

    fn solve(&self, pose: &[f32]) -> (Vec<Rigid>, Vec<Quat>) {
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
        let mut lead: Vec<Quat> = Vec::with_capacity(n);
        for j in 0..n {
            let p = self.pivot[j];
            let par = if self.parent[j] < 0 { Rigid::ID } else { w[self.parent[j] as usize] };
            let at = par.apply(p);
            let base = match self.orient[j] {
                Some(o) => w[o].r,
                None => self.parent[j].try_into().map_or(Quat::IDENTITY, |k: usize| lead[k]),
            };
            let r = base * rot[j];
            let mut own = Rigid { r, t: at + base * off[j] - r * p };
            if let Some(g) = self.glides.iter().find(|g| g.j == j) {
                own = g.hold(&w[g.on], own, p);
            }
            w.push(own);
            lead.push(r);
        }
        (w, lead)
    }

    /// Every place a joint angle turns: the centre, the axis, and the share of the angle
    pub fn axes(&self, i: usize) -> Vec<(Vec3, Vec3, f32)> {
        let turns = |d: &DofDesc| if d.max <= 1.0 { 1.0 } else { 1f32.to_radians() };
        self.dofs[i]
            .d
            .iter()
            .filter(|x| !x.t)
            .map(|x| {
                let mut q = match self.orient[x.j] {
                    Some(o) => self.world[o].r,
                    None => self.parent[x.j].try_into().map_or(Quat::IDENTITY, |k: usize| self.lead[k]),
                };
                // Angles that come before this one at the same joint turn its axis with them
                for (d, v) in self.dofs[..i].iter().zip(&self.pose) {
                    for y in d.d.iter().filter(|y| y.j == x.j && !y.t) {
                        q *= Quat::from_axis_angle(y.a.into(), v * y.k * turns(d));
                    }
                }
                (self.pivot(x.j), (q * Vec3::from(x.a)).normalize(), x.k)
            })
            .collect()
    }

    /// Where a joint is in the rest pose
    pub fn rest(&self, j: usize) -> Vec3 {
        self.pivot[j]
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

    /// Where the frames of a muscle on a track carry a point on average, and how far apart
    pub fn spread(&self, part: usize, p: Vec3) -> Option<(Vec3, f32)> {
        let f = &self.placed[self.slot[part]?];
        let c = f.iter().map(|f| f.apply(p)).sum::<Vec3>() / STOPS as f32;
        Some((c, f.iter().map(|f| f.apply(p).distance(c)).fold(0.0, f32::max)))
    }

    /// As `skin`, for a point that may belong to a muscle on a track.
    pub fn skin_part(&self, part: usize, p: Vec3, j: &[u8; 4], w: &[f32; 4]) -> Vec3 {
        if self.at_rest {
            return p;
        }
        match self.slot[part] {
            Some(s) => mix(p, |k| if j[k] >= STOP { self.placed[s][(j[k] - STOP) as usize] } else { self.world[j[k] as usize] }, w),
            None => blend(&self.world, p, j, w),
        }
    }
}

/// A rounded body in the body shown: its middle, and how far it reaches along the axes
fn stretch(at: &dyn Fn(Vec3) -> Vec3, o: Vec3, axes: Vec3) -> (Vec3, Vec3) {
    let reach = |a: Vec3| (at(o + a) - at(o - a)).length() * 0.5;
    (at(o), Vec3::new(reach(Vec3::X * axes.x), reach(Vec3::Y * axes.y), reach(Vec3::Z * axes.z)))
}

impl Track {
    /// How far the resting track lies off the straight lines between its pins, by distance along it
    fn shift(&self, s: f32) -> Vec3 {
        let q = &self.stops;
        let k = q.iter().position(|x| x.s >= s).unwrap_or(STOPS);
        let (a, b) = match k {
            0 => ((0.0, Vec3::ZERO), (q[0].s, q[0].off)),
            STOPS => ((q[STOPS - 1].s, q[STOPS - 1].off), (self.at[self.at.len() - 1], Vec3::ZERO)),
            _ => ((q[k - 1].s, q[k - 1].off), (q[k].s, q[k].off)),
        };
        if b.0 - a.0 < 1e-6 { b.1 } else { a.1.lerp(b.1, ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)) }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Turn a slice of muscle to face along `h`. A round belly turns as a whole; in a sheet the fibres
/// slant instead, since each keeps its own place on the bone.
fn lean(base: Quat, s: &Stop, h: Vec3) -> Quat {
    let (d, w) = ((base * s.dir).normalize(), (base * s.wide).normalize());
    let n = d.cross(w);
    let aside = h.dot(w).atan2(h.dot(d));
    let slant = (aside * s.flat).clamp(-1.1, 1.1);
    let w = Quat::from_axis_angle(n, aside - slant) * w;
    let n = h.cross(w).normalize_or(n);
    let from = Mat3::from_cols(s.dir, s.wide, s.dir.cross(s.wide));
    let to = Mat3::from_cols(w.cross(n), w, n);
    Quat::from_mat3(&(to * from.transpose())).normalize()
}

/// Share of their offsets that points need to stay clear of a ball. Each comes with its place on the
/// track, its offset, and its own distance at rest.
fn bulge(o: Vec3, clear: f32, all: impl Iterator<Item = (Vec3, Vec3, f32)>) -> f32 {
    if clear <= 0.0 {
        return 0.0;
    }
    all.filter(|x| x.1.length() > 0.004)
        .map(|(p, d, own)| {
            let (p, c) = (p - o, clear.min(own));
            if p.length() >= c {
                return 0.0;
            }
            // |p + k d| = c
            let (a, b, e) = (d.length_squared(), p.dot(d), p.length_squared() - c * c);
            ((-b + (b * b - a * e).max(0.0).sqrt()) / a).clamp(0.0, 1.0)
        })
        .fold(0.0, f32::max)
}

fn heading(c: &[Vec3], k: usize) -> Vec3 {
    (c[(k + 1).min(c.len() - 1)] - c[k.saturating_sub(1)]).normalize_or(Vec3::Y)
}

/// Reach over which the track bends around pin `i`
fn corner(at: &[f32], i: usize) -> f32 {
    ((at[i] - at[i - 1]).min(at[i + 1] - at[i]) * 0.4).min(0.035)
}

/// The shortest way from pin to pin, round whatever is in between, with its corners rounded
struct Way {
    legs: Vec<Leg>,
    /// distance of each pin
    at: Vec<f32>,
}

impl Way {
    /// `round`: a stretch, and what it slides over
    fn new(p: &[Vec3], round: Option<(usize, Body)>) -> Way {
        let legs: Vec<Leg> = (0..p.len() - 1).map(|i| Leg::new(p[i], p[i + 1], round.filter(|r| r.0 == i).map(|r| r.1))).collect();
        let mut at = vec![0.0];
        for l in &legs {
            at.push(at[at.len() - 1] + l.len);
        }
        Way { legs, at }
    }

    fn place(&self, s: f32) -> Vec3 {
        let last = self.legs.len();
        let i = self.at[1..last].iter().filter(|x| **x < s).count().min(last - 1);
        for k in [i, i + 1] {
            if k > 0 && k < last {
                let r = corner(&self.at, k);
                let v = (s - self.at[k] + r) / (2.0 * r).max(1e-6);
                if v > 0.0 && v < 1.0 {
                    let (a, b) = (self.legs[k - 1].place(self.legs[k - 1].len - r), self.legs[k].place(r));
                    return a * (1.0 - v) * (1.0 - v) + self.legs[k].a * 2.0 * v * (1.0 - v) + b * v * v;
                }
            }
        }
        self.legs[i].place(s - self.at[i])
    }
}

/// One stretch: straight, or straight to a body, round it, and straight on
struct Leg {
    a: Vec3,
    b: Vec3,
    len: f32,
    /// points round the body, each with its distance along the way
    arc: Vec<(Vec3, f32)>,
}

impl Leg {
    fn new(a: Vec3, b: Vec3, round: Option<Body>) -> Leg {
        const N: usize = 16;
        let mut arc = vec![];
        if let Some(v) = round {
            let (p, q) = (v.local(a), v.local(b));
            let (lp, lq) = (p.length(), q.length());
            let r = v.r.min(lp * 0.999).min(lq * 0.999);
            let x = p / lp.max(1e-6);
            let out = q.reject_from_normalized(x);
            let mut angle = out.length().atan2(q.dot(x));
            let mut y = out.normalize_or(x.any_orthonormal_vector());
            // The short way round, unless that is where the socket is
            if (x + q / lq.max(1e-6)).normalize_or(y).dot(v.shut) > 0.7 {
                angle = std::f32::consts::TAU - angle;
                y = -y;
            }
            let (from, to) = ((r / lp).acos(), angle - (r / lq).acos());
            if to > from {
                let (mut s, mut last) = (0.0, a);
                for i in 0..=N {
                    let (sin, cos) = (from + (to - from) * i as f32 / N as f32).sin_cos();
                    let c = v.world((x * cos + y * sin) * r);
                    s += c.distance(last);
                    last = c;
                    arc.push((c, s));
                }
            }
        }
        let len = arc.last().map_or(a.distance(b), |l| l.1 + l.0.distance(b));
        Leg { a, b, len, arc }
    }

    fn place(&self, s: f32) -> Vec3 {
        let i = self.arc.partition_point(|x| x.1 < s);
        let (a, f) = if i == 0 { (self.a, 0.0) } else { self.arc[i - 1] };
        let (b, t) = self.arc.get(i).copied().unwrap_or((self.b, self.len));
        a.lerp(b, ((s - f) / (t - f).max(1e-6)).clamp(0.0, 1.0))
    }
}

/// Dual-quaternion blend, matching the vertex shader.
pub fn blend(world: &[Rigid], p: Vec3, j: &[u8; 4], w: &[f32; 4]) -> Vec3 {
    mix(p, |k| world[j[k] as usize], w)
}

fn mix(p: Vec3, at: impl Fn(usize) -> Rigid, w: &[f32; 4]) -> Vec3 {
    let mut q = Vec4::ZERO;
    let mut d = Vec4::ZERO;
    let q0 = Vec4::from(at(0).r);
    for k in 0..4 {
        if w[k] <= 0.0 {
            continue;
        }
        let [a, b] = at(k).dual();
        let s = if a.dot(q0) < 0.0 { -w[k] } else { w[k] };
        q += a * s;
        d += b * s;
    }
    let l = 1.0 / q.length();
    let (q, d) = (Quat::from_vec4(q * l), Quat::from_vec4(d * l));
    let t = d * q.conjugate();
    q * p + Vec3::new(t.x, t.y, t.z) * 2.0
}
