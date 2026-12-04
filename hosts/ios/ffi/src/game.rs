//! Games on iOS: each `Canvas` node is a `CAMetalLayer`-backed view the
//! host makes; this draws the game's frames into it with `kente-canvas`.
//! The host calls `kente_canvas_frame` on every display refresh.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use kente_runtime::canvas::gpu::{Renderer, instance, wgpu};
use kente_runtime::canvas::{Assets, Fit};
use kente_vm::InstanceId;

use crate::{APP, KenteBytes, NONE, frame};

thread_local! {
    static GPU: RefCell<Option<wgpu::Instance>> = const { RefCell::new(None) };
    static CANVASES: RefCell<HashMap<u32, Canvas>> = RefCell::new(HashMap::new());
}

struct Canvas {
    renderer: Renderer,
    /// The view's size in points.
    points: (f32, f32),
}

pub fn assets() -> Option<Rc<dyn Assets>> {
    let dir = crate::ASSETS.get()?;
    Some(Rc::new(kente_runtime::canvas::Folder(dir.clone())))
}

/// Draw game `game` into the `CAMetalLayer` `layer`, `width` x `height`
/// pixels at `scale` pixels a point. False if the GPU couldn't start.
pub fn attach(game: u32, layer: *mut c_void, width: f32, height: f32, scale: f32) -> bool {
    if layer.is_null() {
        return false;
    }
    let assets: Rc<dyn Assets> =
        assets().unwrap_or_else(|| Rc::new(kente_runtime::canvas::Folder(".".into())));
    let r = GPU.with_borrow_mut(|gpu| {
        let gpu = gpu.get_or_insert_with(instance);
        // SAFETY: `layer` is the `CAMetalLayer` of the host's canvas view,
        // which keeps it alive until it calls `kente_canvas_detach`.
        let surface = unsafe {
            gpu.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer))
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
    CANVASES.with_borrow_mut(|c| c.remove(&game));
}

/// Run the game on by `dt` seconds and draw it. Gives ops when the game
/// changed the rest of the app (it navigated, or app state changed).
pub fn frame_of(game: u32, dt: f64) -> KenteBytes {
    let scene = APP.with_borrow_mut(|a| {
        let a = a.as_mut()?;
        let scene = a.rt.game_frame(InstanceId(game), dt);
        Some((scene, a.rt.has_ops()))
    });
    let Some((scene, ops)) = scene else {
        return NONE;
    };
    if let Some(scene) = scene {
        CANVASES.with_borrow_mut(|c| {
            if let Some(c) = c.get_mut(&game) {
                c.renderer.render(&scene, dt as f32);
            }
        });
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
            0 => kente_runtime::Touch::Down,
            1 => kente_runtime::Touch::Move,
            _ => kente_runtime::Touch::Up,
        };
        a.rt.game_touch(inst, phase, id, gx as f64, gy as f64);
    });
}
