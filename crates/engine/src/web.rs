//! The browser-facing API.
use crate::{Engine, Look, Quality, atlas::Atlas, beads::Bead, camera::View};
use glam::{Vec2, Vec3, Vec4};
use std::cell::Cell;
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct Body {
    e: Engine,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// the page has let go of this body: that its device ends is no news
    over: Arc<AtomicBool>,
}

impl Drop for Body {
    /// Give back all that is on the graphics chip now, and not whenever the browser gets round to it
    fn drop(&mut self) {
        self.over.store(true, Relaxed);
        self.e.gpu.device.destroy();
    }
}

fn js(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

/// Red, green and blue from 0 to 1, as the page writes them
fn colour(c: &[f32]) -> Vec3 {
    crate::palette::srgb(c[..3].iter().fold(0, |a, x| a << 8 | (x.clamp(0.0, 1.0) * 255.0).round() as u32))
}

/// Give the page a turn
async fn pause() {
    let p = js_sys::Promise::new(&mut |done, _| {
        let _ = web_sys::window().unwrap().set_timeout_with_callback(&done);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

/// Wait until the graphics chip has done all it was given
async fn caught_up(device: &wgpu::Device, queue: &wgpu::Queue) {
    if cfg!(feature = "webgl") {
        let done = Arc::new(AtomicBool::new(false));
        let set = done.clone();
        queue.on_submitted_work_done(move || set.store(true, Relaxed));
        // A chip that is lost meanwhile never answers
        let from = js_sys::Date::now();
        while !done.load(Relaxed) && js_sys::Date::now() - from < 2e4 {
            pause().await;
            let _ = device.poll(wgpu::PollType::Poll);
        }
        return;
    }
    let p = js_sys::Promise::new(&mut |done, _| {
        queue.on_submitted_work_done(move || {
            let _ = done.call0(&JsValue::NULL);
        });
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}

#[wasm_bindgen]
impl Body {
    /// `quality`: 0 phone, 1 laptop, 2 desktop. `progress` hears the share of the work that is done, `aside`
    /// makes pipelines beside the page; see `gpu::Aside`
    pub async fn create(canvas: HtmlCanvasElement, atlas: Vec<u8>, quality: u32, progress: js_sys::Function, aside: Option<js_sys::Function>) -> Result<Body, JsValue> {
        console_error_panic_hook::set_once();
        let gl = cfg!(feature = "webgl");
        let atlas = Atlas::new(&atlas).map_err(js)?;
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = if gl { wgpu::Backends::GL } else { wgpu::Backends::BROWSER_WEBGPU };
        let inst = wgpu::Instance::new(d);
        let (w, h) = (canvas.width().max(1), canvas.height().max(1));
        let surface = inst.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(js)?;
        let ad = inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: Some(&surface), ..Default::default() }).await.map_err(js)?;
        let base = if gl { wgpu::Limits::downlevel_webgl2_defaults() } else { wgpu::Limits::default() };
        let (device, queue) = ad.request_device(&wgpu::DeviceDescriptor { required_limits: base.using_resolution(ad.limits()), ..Default::default() }).await.map_err(js)?;
        // WebGL says so on the canvas; for WebGPU the page hears it from here. Whatever the reason given:
        // a crashed graphics process reports its devices as destroyed.
        let over = Arc::new(AtomicBool::new(false));
        let lost = |over: &Arc<AtomicBool>| {
            let over = over.clone();
            move || {
                if let (false, Some(w), Ok(e)) = (over.load(Relaxed), web_sys::window(), web_sys::Event::new("gpulost")) {
                    let _ = w.dispatch_event(&e);
                }
            }
        };
        let full = lost(&over);
        device.on_uncaptured_error(Arc::new(move |e| {
            web_sys::console::error_1(&js(&e));
            // Without room for what the picture needs there is none: start over, with less
            if matches!(e, wgpu::Error::OutOfMemory { .. }) {
                full();
            }
        }));
        let gone = lost(&over);
        device.set_device_lost_callback(move |_, _| gone());
        let caps = surface.get_capabilities(&ad);
        let format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            ..surface.get_default_config(&ad, w, h).ok_or_else(|| js("no surface configuration"))?
        };
        let config = wgpu::SurfaceConfiguration { format, view_formats: vec![], ..config };
        surface.configure(&device, &config);
        let q = match quality {
            0 => Quality { error_px: 1.0, samples: 110, lights: 1 },
            1 => Quality { error_px: 0.8, samples: 110, lights: 4 },
            _ => Quality { error_px: 0.6, samples: 160, lights: 4 },
        };
        let shadow = [1536, 2048, 3072][quality.min(2) as usize];
        let (done, rested) = (Cell::new(0), Cell::new(js_sys::Date::now()));
        let (d, q0) = (device.clone(), queue.clone());
        let step = async |drew: bool| {
            let [made, tried] = crate::gpu::STEPS;
            done.set(done.get() + if drew { 5 } else { 1 });
            let share = done.get() as f64 / (made + if gl { tried * 5 } else { 0 }) as f64;
            // WebGL has done its pipelines by the time it returns, so it is enough to let the page draw now and then
            if drew || gl && js_sys::Date::now() - rested.get() > 24.0 {
                caught_up(&d, &q0).await;
                rested.set(js_sys::Date::now());
            }
            let _ = progress.call1(&JsValue::NULL, &share.into());
        };
        let mut e = Engine::new(atlas, device, queue, format, gl, shadow, q, aside, step).await;
        e.cam.size = Vec2::new(w as f32, h as f32);
        Ok(Body { e, surface, config, over })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) != (self.config.width, self.config.height) {
            (self.config.width, self.config.height) = (w, h);
            self.surface.configure(&self.e.gpu.device, &self.config);
            self.e.cam.size = Vec2::new(w as f32, h as f32);
            self.e.touch();
        }
    }

    /// Detail and patience: error in pixels, samples in a still, lights per sample (1 or 4)
    pub fn effort(&mut self, error_px: f32, samples: u32, lights: usize) {
        self.e.quality = Quality { error_px, samples, lights };
        self.e.touch();
    }

    /// Cheaper samples from here on, without starting the picture over
    pub fn lighten(&mut self, error_px: f32, lights: usize) {
        self.e.quality = Quality { error_px, lights, ..self.e.quality };
    }

    /// Some of one stream of a geometry pack, from its entry `first` on; see `Engine::put`
    pub fn put(&mut self, system: usize, level: usize, stream: usize, first: usize, bytes: &[u8]) {
        self.e.put(system, level, stream, first, bytes);
    }
    /// All of a pack has been handed over: draw with it
    pub fn complete(&mut self, system: usize, level: usize) {
        self.e.complete(system, level);
    }

    /// The centrelines of vessels and nerves. `weave` gives them their walls.
    pub fn lines(&mut self, bytes: &[u8]) {
        self.e.lines(bytes);
    }
    /// Build the walls along the next `points` or so. `false` when all are there.
    pub fn weave(&mut self, points: usize) -> bool {
        self.e.weave(points)
    }

    /// Bring out the grain of tissue, a third at a time. `false` when it is there.
    pub fn grain(&mut self) -> bool {
        let more = self.e.gpu.grain();
        if !more {
            self.e.touch();
        }
        more
    }
    /// Get pipelines ready that the first picture did without: all that the last frame lacked, or else one more.
    /// Settles once they are there, with whether any are left.
    pub fn prepare(&mut self) -> js_sys::Promise {
        let pipes = self.e.gpu.pipes.clone();
        let jobs: Vec<_> = pipes.next().into_iter().map(|i| pipes.start(i)).collect();
        wasm_bindgen_futures::future_to_promise(async move {
            for job in jobs {
                job.await;
            }
            Ok((!pipes.next().is_empty()).into())
        })
    }
    /// Use what has been prepared once, which is when WebGL does most of the work on it
    pub fn try_out(&mut self) {
        self.e.gpu.try_out();
    }
    /// Whether something is missing from the last frame that `prepare` can bring
    pub fn lacks(&self) -> bool {
        self.e.gpu.pipes.lacking()
    }

    /// Draw if anything changed. `false` means the picture is finished and nothing was drawn.
    pub fn frame(&mut self, seconds: f64) -> bool {
        if !self.e.wants(seconds) {
            return false;
        }
        use wgpu::CurrentSurfaceTexture as T;
        let t = match self.surface.get_current_texture() {
            T::Success(t) | T::Suboptimal(t) => t,
            _ => {
                self.surface.configure(&self.e.gpu.device, &self.config);
                self.e.touch();
                return true;
            }
        };
        let v = t.texture.create_view(&Default::default());
        self.e.tick(&v, seconds);
        self.e.gpu.queue.present(t);
        true
    }

    /// Four numbers per part: solid, ghost, highlight, dim
    pub fn looks(&mut self, v: &[f32], snap: bool) {
        for (i, c) in v.chunks_exact(4).enumerate() {
            let l = Look { solid: c[0], ghost: c[1], light: c[2], dim: c[3] };
            let g = self.e.goal_look(i);
            if snap || (g.solid, g.ghost, g.light, g.dim) != (l.solid, l.ghost, l.light, l.dim) {
                self.e.look(i, l, snap);
            }
        }
    }

    pub fn tint(&mut self, part: usize, rgb: u32) {
        self.e.set_tint(part, crate::palette::srgb(rgb));
    }

    /// Its own colour again
    pub fn untint(&mut self, part: usize) {
        self.e.untint(part);
    }
    /// Places marked on parts, twelve numbers for each: middle and radius of a ball, or a point on a plane
    /// and 0; direction of the plane, and the part; colour, and the softness of the edge in metres
    pub fn marks(&mut self, v: &[f32]) {
        let m: Vec<[Vec4; 3]> = v
            .chunks_exact(12)
            .map(|c| [Vec4::from_slice(c), Vec4::from_slice(&c[4..]), colour(&c[8..]).extend(c[11])])
            .collect();
        self.e.set_marks(&m);
    }

    /// Balls for findings of a known size, eight numbers for each: middle where the atlas has it, radius, the
    /// part it goes with, colour. Their parts are numbered on from the last of the atlas.
    pub fn beads(&mut self, v: &[f32]) {
        let b: Vec<Bead> = v.chunks_exact(8).map(|c| Bead { at: Vec3::from_slice(c), r: c[3], on: c[4] as usize, colour: colour(&c[5..]) }).collect();
        self.e.set_beads(&b);
    }
    /// See `Engine::seat`. The place, and 1 if it lies inside
    pub fn seat(&self, part: usize, x: f32, y: f32, z: f32, r: f32) -> Vec<f32> {
        let (p, inside) = self.e.seat(part, Vec3::new(x, y, z), r);
        vec![p.x, p.y, p.z, inside as u32 as f32]
    }

    /// The fields that turn the man's body into the woman's, as unpacked
    pub fn shape(&mut self, bytes: &[u8]) {
        self.e.set_shape(bytes);
    }
    /// Turn into the woman (1) or the man (0)
    pub fn turn_into(&mut self, share: f32, snap: bool) {
        self.e.turn_into(share, snap);
    }
    /// How far the body has turned into the woman's, 0 to 1
    pub fn share(&self) -> f32 {
        self.e.share()
    }
    /// See `Engine::ahead`
    pub fn ahead(&mut self, on: bool) {
        self.e.ahead(on);
    }
    /// See `Engine::carry`. Four numbers in for each place, three out
    pub fn carry(&self, v: &[f32], back: bool) -> Vec<f32> {
        let v: Vec<Vec4> = v.chunks_exact(4).map(Vec4::from_slice).collect();
        self.e.carry(&v, back).iter().flat_map(|p| p.to_array()).collect()
    }

    pub fn theme(&mut self, light: bool) {
        self.e.set_theme(light);
    }

    // ---- Camera (pixels are device pixels, turns are radians) ----
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.e.cam.orbit(dx, dy);
        self.e.touch_view();
    }
    pub fn fling(&mut self, vx: f32, vy: f32) {
        self.e.cam.vel = Vec2::new(vx, vy);
        self.e.touch_view();
    }
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.e.cam.pan(dx, dy);
        self.e.touch_view();
    }
    pub fn zoom(&mut self, f: f32, x: f32, y: f32) {
        self.e.cam.zoom(f, x, y);
        self.e.touch_view();
    }
    pub fn inset(&mut self, l: f32, t: f32, r: f32, b: f32, snap: bool) {
        self.e.cam.set_inset(Vec4::new(l, t, r, b), snap);
        self.e.touch_view();
    }
    pub fn fly(&mut self, x: f32, y: f32, z: f32, yaw: f32, pitch: f32, span: f32, secs: f32) {
        self.e.cam.fly(View { target: Vec3::new(x, y, z), yaw, pitch, span }, secs);
        self.e.touch_view();
    }
    /// target x, y, z, yaw, pitch, span: where the camera is, or is heading
    pub fn view(&self, goal: bool) -> Vec<f32> {
        let v = if goal { self.e.cam.goal() } else { self.e.cam.now };
        vec![v.target.x, v.target.y, v.target.z, v.yaw, v.pitch, v.span]
    }
    /// Screen x, y and view depth for each world point
    pub fn project(&self, p: &[f32]) -> Vec<f32> {
        p.chunks_exact(3).flat_map(|c| self.e.cam.project(Vec3::new(c[0], c[1], c[2])).to_array()).collect()
    }

    /// Box around parts as seen from a direction; see `Engine::extent`
    pub fn extent(&self, parts: &[u32], yaw: f32, pitch: f32) -> Vec<f32> {
        self.e.extent(&parts.iter().map(|x| *x as usize).collect::<Vec<_>>(), yaw, pitch).to_vec()
    }
    /// Target x, y, z and span that show such a box beside the interface
    pub fn fit(&self, e: &[f32], yaw: f32, pitch: f32, margin: f32) -> Vec<f32> {
        self.e.cam.fit(std::array::from_fn(|i| e[i]), yaw, pitch, margin).to_vec()
    }

    // ---- Asking about the body ----
    /// Part under a point, or -1, followed by the world position touched
    pub fn pick(&self, x: f32, y: f32, tolerance: f32) -> Vec<f32> {
        self.e.pick(x, y, tolerance).map_or(vec![-1.0], |h| vec![h.part as f32, h.at.x, h.at.y, h.at.z])
    }
    /// See `Engine::shown`. A direction is a yaw and a pitch, and gets two numbers.
    pub fn shown(&self, parts: &[u32], ways: &[f32]) -> Vec<f32> {
        let ways: Vec<Vec3> = ways.chunks_exact(2).map(|w| crate::camera::Camera::axes_at(w[0], w[1]).2).collect();
        self.e.shown(&parts.iter().map(|x| *x as usize).collect::<Vec<_>>(), &ways).into_iter().flatten().collect()
    }
    pub fn centre(&self, part: usize) -> Vec<f32> {
        self.e.centre(part).to_array().to_vec()
    }
    /// Where a point that the atlas gives for a part is now
    pub fn place(&self, part: usize, x: f32, y: f32, z: f32) -> Vec<f32> {
        self.e.place(part, Vec3::new(x, y, z)).to_array().to_vec()
    }
    pub fn stations(&self, part: usize) -> Vec<f32> {
        self.e.stations(part).iter().flat_map(|p| p.to_array()).collect()
    }
    pub fn bounds(&self, solid: bool) -> Vec<f32> {
        let (c, r) = self.e.bounds(solid);
        vec![c.x, c.y, c.z, r]
    }

    // ---- Movement ----
    /// Every joint angle at once. See `Engine::plant` for what `feet` does.
    pub fn pose(&mut self, v: &[f32], feet: u32) {
        for (i, x) in v.iter().enumerate() {
            self.e.set_dof(i, *x);
        }
        if feet > 0 { self.e.plant(feet) } else { self.e.settle() }
    }
    /// World position of a joint, or nothing
    pub fn joint(&self, name: &str) -> Vec<f32> {
        self.e.joint_at(name).map_or(vec![], |p| p.to_array().to_vec())
    }
    /// Where a joint angle turns the body. Seven numbers per place: centre, axis, share of the angle
    pub fn axes(&self, angle: usize) -> Vec<f32> {
        self.e.rig.axes(angle).iter().flat_map(|(p, a, k)| [p.x, p.y, p.z, a.x, a.y, a.z, *k]).collect()
    }
    /// Activation 0..1 for every measured muscle, in the order of `muscles`
    pub fn activate(&mut self, v: &[f32]) {
        self.e.activate(v);
    }
    pub fn muscles(&self) -> Vec<u32> {
        self.e.muscles.iter().map(|m| m.0 as u32).collect()
    }
    /// Present length of every measured muscle divided by its resting length
    pub fn stretch(&self) -> Vec<f32> {
        self.e.stretch()
    }
    pub fn rest_length(&self, k: usize) -> f32 {
        self.e.muscles[k].1
    }

    // ---- Flow and signals ----
    pub fn glow(&mut self, blood: f32, nerve: f32) {
        self.e.glow = [blood, nerve];
    }
    /// Metres per second along nerves, as displayed
    pub fn speed(&mut self, nerve: f32) {
        self.e.flow_speed = nerve;
    }
    /// Hold the nerve signal at a distance along its route, in metres
    pub fn wave(&mut self, metres: f32) {
        self.e.phase[1] = metres;
        self.e.flow_speed = 0.0;
    }
    pub fn vitals(&mut self, on: bool, bpm: f32, breaths: f32) {
        (self.e.vitals.on, self.e.vitals.bpm, self.e.vitals.breaths) = (on, bpm, breaths);
    }
    /// Share of the beat at which the ventricles start to squeeze, and to relax
    pub fn heart(&mut self, squeeze: f32, relax: f32) {
        self.e.vitals.squeezes = [squeeze, relax];
    }
    /// Take the heart to a point of its beat; holds there while `vitals` runs at no beats a minute
    pub fn beat(&mut self, share: f32) {
        self.e.vitals.beat = share.clamp(0.0, 0.9999);
    }
    /// Phase of the heartbeat and of the breath, 0..1
    pub fn phases(&self) -> Vec<f32> {
        vec![self.e.vitals.beat, self.e.vitals.breath]
    }
    /// See `Engine::signal`. Five numbers per point: x, y, z, distance, part
    pub fn signal(&mut self, nerves: &[u32], last: usize, segments: &[u32], muscle: usize, tract: usize) -> Vec<f32> {
        let n: Vec<usize> = nerves.iter().map(|x| *x as usize).collect();
        let s: Vec<usize> = segments.iter().map(|x| *x as usize).collect();
        self.e.signal(&n, last, &s, muscle, tract).into_iter().flatten().collect()
    }
    /// See `Engine::follow`
    pub fn follow(&mut self, parts: &[u32], rest: f32) {
        self.e.follow(&parts.iter().map(|x| *x as usize).collect::<Vec<_>>(), rest);
    }
    pub fn signal_all(&mut self) {
        self.e.signal_all();
    }
    pub fn lit(&self) -> Vec<u32> {
        self.e.lit_parts()
    }

    pub fn samples(&self) -> u32 {
        self.e.samples()
    }
    /// Settles once everything asked for so far has been drawn
    pub fn drawn(&self) -> js_sys::Promise {
        let (device, queue) = (self.e.gpu.device.clone(), self.e.gpu.queue.clone());
        wasm_bindgen_futures::future_to_promise(async move {
            caught_up(&device, &queue).await;
            Ok(JsValue::UNDEFINED)
        })
    }
}
