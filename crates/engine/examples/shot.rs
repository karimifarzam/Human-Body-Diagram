//! Headless renders for look development.
//!     shot <packs dir> <out.png> key=value...
//! body=1 draws the woman, anything between 0 and 1 a body on its way from the man to her.
use engine::{Engine, Look, Quality, atlas::Atlas, camera::View, pack};
use glam::Vec3;

static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = &a[1];
    let get = |k: &str| a.iter().rev().find_map(|x| x.strip_prefix(&format!("{k}="))).map(str::to_string);
    let num = |k: &str, d: f32| get(k).map_or(d, |v| v.parse().unwrap());
    let t0 = std::time::Instant::now();
    let json = pack::inflate(&format!("{dir}/atlas.bin"));
    let raw: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let atlas = Atlas::new(&json).unwrap();
    let (w, h) = (num("w", 900.0) as u32, num("h", 1100.0) as u32);

    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let ad = pollster::block_on(inst.request_adapter(&Default::default())).expect("adapter");
    let mut limits = wgpu::Limits::default();
    limits.max_buffer_size = limits.max_buffer_size.min(ad.limits().max_buffer_size);
    let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_limits: limits.using_resolution(ad.limits()), ..Default::default() })).unwrap();
    dev.on_uncaptured_error(std::sync::Arc::new(|e| {
        eprintln!("GPU: {e}");
        if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 6 { std::process::exit(1) }
    }));
    dev.set_device_lost_callback(|r, m| eprintln!("LOST {r:?} {m}"));
    let samples = num("n", 24.0) as u32;
    let fmt = wgpu::TextureFormat::Rgba8Unorm;
    let quality = Quality { error_px: num("err", 0.6), samples, lights: num("lights", 4.0) as usize };
    let mut e = pollster::block_on(Engine::new(atlas, dev.clone(), q.clone(), fmt, false, num("shadow", 2048.0) as u32, quality, Default::default(), async |_| {}));

    let list = |k: &str| -> Vec<String> { get(k).map_or(vec![], |v| v.split(',').map(str::to_string).collect()) };
    let show = list("show");
    let ghost = list("ghost");
    let only = list("only");
    let hide = list("hide");
    let focus = list("focus");
    // half:<share>=names draws them thinned out
    let thin: Vec<(f32, Vec<String>)> = a.iter().filter_map(|x| x.strip_prefix("half:")?.split_once('=')).map(|(k, v)| (k.parse().unwrap(), v.split(',').map(str::to_string).collect())).collect();
    let lv = num("level", 0.0) as usize;
    let body = num("body", 0.0);
    if let Some(d) = e.atlas.man.shape.as_ref().filter(|_| body > 0.0) {
        let bytes = pack::inflate(&format!("{dir}/{}", d.file));
        let t = std::time::Instant::now();
        e.set_shape(&bytes);
        let t1 = std::time::Instant::now();
        e.turn_into(body, true);
        println!("shape unpacked in {:.0} ms, body turned in {:.1} ms", (t1 - t).as_secs_f32() * 1e3, t1.elapsed().as_secs_f32() * 1e3);
    }
    let other = if body >= 0.5 { 2 } else { 1 };
    for s in 0..e.atlas.man.systems.len() {
        let key = e.atlas.keys[s].as_str();
        if key == "woman" && other == 1 {
            continue;
        }
        if !show.iter().chain(&ghost).chain(&list("load")).any(|x| x == key || x == "all") && only.is_empty() && key != "woman" {
            continue;
        }
        for l in 0..3 - lv {
            let bytes = pack::level(dir, &e.atlas.man.systems[s], l);
            e.chunk(s, l, &bytes);
        }
    }
    e.lines(&pack::lines(dir, &e.atlas.man.lines));
    while e.weave(4000) {}
    println!("{:.1}s loaded", t0.elapsed().as_secs_f32());

    let parts = raw["parts"].as_array().unwrap();
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for i in 0..e.atlas.man.count {
        let p = &e.atlas.parts[i];
        let d = &parts[p.src];
        let (n, s) = (d["n"].as_str().unwrap(), d["s"].as_str().unwrap());
        let side = if d["d"].is_null() { "" } else if (d["d"] == "l") == (p.src == i) { "l" } else { "r" };
        let tag = format!("{n}.{side}");
        let z = d["z"].as_str().unwrap_or("-");
        let on = |l: &Vec<String>| l.iter().any(|x| x == z || x == s || x == "all" && s != "patch" || x == n || *x == tag || x == "eye" && s == "brain" && p.mat == 15);
        let mut k = Look { solid: 0.0, ghost: 0.0, light: 0.0, dim: 0.0 };
        if p.sex == other || p.mat == 19 && !on(&focus) {
        } else if (on(&show) || on(&only)) && !on(&hide) {
            k.solid = 1.0;
        } else if on(&ghost) && !on(&hide) {
            k.ghost = 1.0;
        }
        if on(&focus) && s != "patch" {
            k.solid = 1.0;
            k.ghost = 0.0;
            k.light = 1.0;
            lo = lo.min(p.centre - p.half);
            hi = hi.max(p.centre + p.half);
        }
        if let Some((v, _)) = thin.iter().find(|(_, l)| on(l)) {
            k.solid = *v;
            k.ghost = 0.0;
        }
        e.look(i, k, true);
    }
    // mark:<part>=x,y,z,r in centimetres
    let marks: Vec<[glam::Vec4; 3]> = a
        .iter()
        .filter_map(|x| x.strip_prefix("mark:")?.split_once('='))
        .map(|(n, v)| {
            let i = (0..parts.len()).find(|&i| parts[i]["n"] == *n && parts[i]["s"] != "patch" && parts[i]["d"] != "r").unwrap_or_else(|| panic!("no part {n}"));
            let v: Vec<f32> = v.split(',').map(|x| x.parse::<f32>().unwrap() * 0.01).collect();
            [glam::Vec4::from_slice(&v), glam::Vec4::new(0.0, 0.0, 0.0, i as f32), glam::Vec4::new(0.75, 0.12, 0.06, 0.0015)]
        })
        .collect();
    e.set_marks(&marks);
    // bead:<part>=x,y,z,diameter in centimetres
    let beads: Vec<engine::beads::Bead> = a
        .iter()
        .filter_map(|x| x.strip_prefix("bead:")?.split_once('='))
        .map(|(n, v)| {
            let on = (0..parts.len()).find(|&i| (parts[i]["n"] == *n || parts[i]["z"] == *n) && parts[i]["s"] != "patch" && parts[i]["d"] != "r").unwrap_or_else(|| panic!("no part {n}"));
            let v: Vec<f32> = v.split(',').map(|x| x.parse::<f32>().unwrap() * 0.01).collect();
            let (at, inside) = e.seat(on, Vec3::from_slice(&v), v[3] * 0.5);
            println!("bead on {n}: {at} {inside}");
            engine::beads::Bead { at, r: v[3] * 0.5, on, colour: engine::palette::srgb(0xF0A030) }
        })
        .collect();
    e.set_beads(&beads);
    for x in a.iter().filter_map(|x| x.strip_prefix("dof:")) {
        let (n, v) = x.split_once('=').unwrap();
        let i = e.rig.dof(n).unwrap_or_else(|| panic!("no dof {n}"));
        e.set_dof(i, v.parse().unwrap());
    }
    if num("plant", 0.0) > 0.0 {
        e.plant(num("plant", 0.0) as u32);
    }
    if num("light", 0.0) > 0.0 {
        e.set_theme(true);
    }
    if get("wave").is_some() {
        e.phase[1] = num("wave", 0.0);
        e.flow_speed = 0.0;
    }
    if get("bg").is_some() {
        e.backdrop = Some([Vec3::splat(num("bg", 0.0)); 2]);
    }
    e.exposure = num("ev", 1.0);
    e.cam.size = glam::Vec2::new(w as f32, h as f32);
    // Room left on each side: left, top, right, bottom
    let inset: Vec<f32> = list("inset").iter().map(|x| x.parse().unwrap()).collect();
    if inset.len() == 4 {
        e.cam.set_inset(glam::Vec4::from_slice(&inset), true);
    }
    let (c, r) = if lo.x < hi.x { ((lo + hi) * 0.5, (hi - lo).length() * 0.5) } else { (Vec3::new(0.0, 0.875, -0.01), 0.9) };
    let fit = list("fit");
    if !fit.is_empty() {
        let ids: Vec<usize> = (0..e.atlas.man.count).filter(|&i| { let d = &parts[e.atlas.parts[i].src]; fit.iter().any(|f| d["n"] == **f || d["s"] == **f || f.strip_suffix(".l").is_some_and(|n| d["n"] == *n && e.atlas.parts[i].centre.x > -0.01)) }).collect();
        let (yaw, pitch) = (num("yaw", 20.0).to_radians(), num("pitch", 4.0).to_radians());
        e.settle();
        let v = e.cam.fit(e.extent(&ids, yaw, pitch), yaw, pitch, num("margin", 1.06));
        e.cam.set(View { target: Vec3::new(v[0], v[1], v[2]), yaw, pitch, span: v[3] });
    } else {
    e.cam.set(View {
        target: Vec3::new(num("x", c.x), num("y", c.y), num("z", c.z)),
        yaw: num("yaw", 20.0).to_radians(),
        pitch: num("pitch", 4.0).to_radians(),
        span: num("span", r * 1.05),
    });
    }
    for j in list("joint") {
        println!("{j} {:?}", e.joint_at(&j));
    }
    e.glow = [num("blood", 0.0), num("nerve", 0.0)];
    let named = |e: &Engine, x: &str| {
        let (n, side) = x.rsplit_once('.').unwrap_or((x, ""));
        (0..e.atlas.parts.len()).find(|&i| {
            let s = e.atlas.parts[i].src;
            let d = &parts[s];
            d["n"].as_str() == Some(n) && (d["d"].is_null() || (d["d"] == side) == (s == i))
        }).unwrap_or_else(|| panic!("no part {x}"))
    };
    if let Some(m) = get("signal") {
        let m = named(&e, &m);
        let n: Vec<usize> = list("nerves").iter().map(|x| named(&e, x)).collect();
        let seg: Vec<usize> = list("seg").iter().filter(|x| !x.is_empty()).map(|x| x.parse().unwrap()).collect();
        let r = e.signal(&n, num("last", 1.0) as usize, &seg, m, num("tract", 1.0) as usize);
        let mut names: Vec<(usize, f32)> = vec![];
        for x in &r {
            if names.last().is_none_or(|l| l.0 != x[4] as usize) {
                names.push((x[4] as usize, x[3]));
            }
        }
        println!("route {} points, {:.2} m: {}", r.len(), r.last().map_or(0.0, |x| x[3]), names.iter().map(|&(i, s)| format!("{} @{s:.2}", parts[e.atlas.parts[i].src]["n"].as_str().unwrap())).collect::<Vec<_>>().join(" > "));
        for i in e.lit_parts() {
            e.look(i as usize, Look { solid: 1.0, ghost: 0.0, light: 0.0, dim: 0.0 }, true);
        }
    }
    if num("vitals", 0.0) > 0.0 {
        e.vitals.on = true;
        e.vitals.bpm = num("bpm", 60.0);
        e.vitals.breaths = num("breaths", 14.0);
    }
    let tex = dev.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&Default::default());
    let mut now = 1.0;
    for _ in 0..num("warm", 0.0) as u32 {
        e.tick(&view, now);
        now += 0.1;
    }
    let t1 = std::time::Instant::now();
    let mut k = 0;
    while k < samples + 1 + num("extra", 0.0) as u32 {
        e.tick(&view, now);
        now += 0.016;
        k += 1;
        dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        if k == 1 {
            println!("{:.2}s first frame", t1.elapsed().as_secs_f32());
        }
    }
    println!("{:.1}s for {k} frames", t1.elapsed().as_secs_f32());
    for p in a.iter().filter_map(|x| x.strip_prefix("pick=")) {
        let (x, y) = p.split_once(',').unwrap();
        let t = std::time::Instant::now();
        match e.pick(x.parse().unwrap(), y.parse().unwrap(), 6.0) {
            Some(h) => println!("pick {p}: {} at {:.3} ({:.1} ms)", parts[e.atlas.parts[h.part].src]["n"], h.at, t.elapsed().as_secs_f32() * 1e3),
            None => println!("pick {p}: nothing"),
        }
    }
    let bpr = (w * 4).next_multiple_of(256);
    let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = dev.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, tex.size());
    q.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let d = buf.slice(..).get_mapped_range().unwrap();
    let mut px = vec![];
    for y in 0..h {
        px.extend_from_slice(&d[(y * bpr) as usize..(y * bpr + w * 4) as usize]);
    }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap()), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
}
