//! Games on iOS: each `Canvas` node is a `CAMetalLayer`-backed view the
//! host makes; this draws the game's frames into it with `twila-canvas`.
//! The host calls `twila_canvas_frame` on every display refresh.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use twila_runtime::canvas::gpu::{Gpu, Renderer, wgpu};
use twila_runtime::canvas::{Assets, Fit};
use twila_vm::InstanceId;

use crate::{APP, NONE, TwilaBytes, frame};

thread_local! {
    static GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) };
    static CANVASES: RefCell<HashMap<u32, Canvas>> = RefCell::new(HashMap::new());
}

struct Canvas {
    renderer: Renderer,
    /// The view's size in points.
    points: (f32, f32),
    /// Frames, and seconds in the game's code and in drawing, since the
    /// last report.
    stats: (u32, f64, f64),
}

pub fn assets() -> Option<Rc<dyn Assets>> {
    let dir = crate::ASSETS.get()?;
    Some(Rc::new(twila_runtime::canvas::Folder(dir.clone())))
}

/// Draw game `game` into the `CAMetalLayer` `layer`, `width` x `height`
/// pixels at `scale` pixels a point. False if the GPU couldn't start.
pub fn attach(game: u32, layer: *mut c_void, width: f32, height: f32, scale: f32) -> bool {
    if layer.is_null() {
        return false;
    }
    let assets: Rc<dyn Assets> =
        assets().unwrap_or_else(|| Rc::new(twila_runtime::canvas::Folder(".".into())));
    let r = GPU.with_borrow_mut(|gpu| {
        let gpu = gpu.get_or_insert_with(Gpu::new);
        // SAFETY: `layer` is the `CAMetalLayer` of the host's canvas view,
        // which keeps it alive until it calls `twila_canvas_detach`.
        let surface = unsafe {
            gpu.instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer))
        }
        .map_err(|e| e.to_string())?;
        Renderer::for_surface(gpu, surface, width as u32, height as u32, scale, assets)
            .map_err(|e| e.0)
    });
    match r {
        Ok(renderer) => {
            CANVASES.with_borrow_mut(|c| {
                c.insert(
                    game,
                    Canvas {
                        renderer,
                        points: (width / scale, height / scale),
                        stats: (0, 0.0, 0.0),
                    },
                )
            });
            true
        }
        Err(e) => {
            APP.with_borrow_mut(|a| {
                if let Some(a) = a.as_mut() {
                    a.rt.log.push(format!("the game can't draw: {e}"));
                }
            });
            false
        }
    }
}

pub fn resize(game: u32, width: f32, height: f32, scale: f32) {
    CANVASES.with_borrow_mut(|c| {
        if let Some(c) = c.get_mut(&game) {
            c.renderer.resize(width as u32, height as u32, scale);
            c.points = (width / scale, height / scale);
        }
    });
}

pub fn detach(game: u32) {
    if let Some(c) = CANVASES.with_borrow_mut(|c| c.remove(&game)) {
        report(game, c.stats);
    }
    // The shared GPU device goes with the last canvas.
    if CANVASES.with_borrow(|c| c.is_empty()) {
        GPU.with_borrow_mut(|g| g.as_mut().map(Gpu::release_device));
    }
}

fn report(game: u32, (n, tick, draw): (u32, f64, f64)) {
    if n == 0 {
        return;
    }
    let ms = |s: f64| s / n as f64 * 1000.0;
    let line = format!(
        "game {game}: {n} frames, {:.2} ms a frame in the game's code, {:.2} ms drawing",
        ms(tick),
        ms(draw)
    );
    APP.with_borrow_mut(|a| {
        if let Some(a) = a.as_mut() {
            a.rt.log.push(line);
        }
    });
}

/// Run the game on by `dt` seconds and draw it. Gives ops when the game
/// changed the rest of the app (it navigated, or app state changed).
pub fn frame_of(game: u32, dt: f64) -> TwilaBytes {
    let t0 = std::time::Instant::now();
    let scene = APP.with_borrow_mut(|a| {
        let a = a.as_mut()?;
        let scene = a.rt.game_frame(InstanceId(game), dt);
        Some((scene, a.rt.has_ops()))
    });
    let Some((scene, ops)) = scene else {
        return NONE;
    };
    let t1 = std::time::Instant::now();
    let due = CANVASES.with_borrow_mut(|c| {
        let c = c.get_mut(&game)?;
        if let Some(scene) = scene {
            c.renderer.render(&scene, dt as f32);
        }
        c.stats.0 += 1;
        c.stats.1 += (t1 - t0).as_secs_f64();
        c.stats.2 += t1.elapsed().as_secs_f64();
        (c.stats.0 >= 1200).then(|| std::mem::take(&mut c.stats))
    });
    if let Some(s) = due {
        report(game, s);
    }
    if ops { frame(|_| {}) } else { NONE }
}

/// A finger at (x, y) points in the canvas view: 0 down, 1 moved, 2 up.
pub fn touch(game: u32, phase: i32, id: u64, x: f32, y: f32) {
    let points = CANVASES.with_borrow(|c| c.get(&game).map(|c| c.points));
    APP.with_borrow_mut(|a| {
        let Some(a) = a.as_mut() else { return };
        let inst = InstanceId(game);
        let Some(g) = a.rt.game(inst) else { return };
        let view = points.unwrap_or((g.width, g.height));
        let fit: Fit = g.fit;
        let (gx, gy) = fit.transform((g.width, g.height), view).to_game(x, y);
        let phase = match phase {
            0 => twila_runtime::Touch::Down,
            1 => twila_runtime::Touch::Move,
            _ => twila_runtime::Touch::Up,
        };
        a.rt.game_touch(inst, phase, id, gx as f64, gy as f64);
    });
}
