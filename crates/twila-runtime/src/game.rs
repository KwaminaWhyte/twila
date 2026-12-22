//! Games (docs/02 §13): a `game` instance shows as one `Canvas` node. The
//! host asks for frames; each frame runs as many fixed-step `on tick(dt)`
//! as the time passed holds, then the game's `view` draws a
//! [`Scene`], and the frame blends the last two scenes by how far into
//! the next tick it is.

use std::collections::BTreeMap;
use std::rc::Rc;

use twila_canvas::{Fit, Item, Rgba, Scene};
use twila_ui_proto::Prop;
use twila_vm::mir::UiKind;
use twila_vm::{Crash, InstanceId, Object, Outcome, Value};

use crate::render::RNode;
use crate::{Runtime, Task};

/// At most this many ticks catch up in one frame: after a long pause the
/// game slows down instead of freezing to run hundreds.
const MAX_STEPS: u32 = 5;

/// A game on screen.
#[derive(Debug, Clone)]
pub struct GameState {
    pub width: f32,
    pub height: f32,
    pub fit: Fit,
    /// Seconds per tick.
    pub step: f64,
    acc: f64,
    prev: Option<Scene>,
    cur: Option<Scene>,
    /// Fingers down: id, and where in game units.
    pub touches: Vec<(u64, f64, f64)>,
    /// Ticks run so far.
    pub ticks: u64,
}

/// A touch from the host, in the canvas view's own units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    Down,
    Move,
    Up,
}

impl Runtime {
    /// The canvas node for game instance `inst` (its settings from
    /// `canvas(...)` on first use).
    pub(crate) fn game_node(&mut self, inst: InstanceId, key: String) -> RNode {
        if !self.games.contains_key(&inst) {
            let g = self.game_settings(inst);
            self.games.insert(inst, g);
        }
        let g = &self.games[&inst];
        let mut n = RNode::new("Canvas", key);
        n.props.insert("game".into(), Prop::Num(inst.0 as f64));
        n.props
            .insert("gameWidth".into(), Prop::Num(g.width as f64));
        n.props
            .insert("gameHeight".into(), Prop::Num(g.height as f64));
        let fit = match g.fit {
            Fit::Contain => "contain",
            Fit::Cover => "cover",
            Fit::Fill => "fill",
        };
        n.props.insert("fit".into(), Prop::Str(fit.into()));
        n
    }

    fn game_settings(&mut self, inst: InstanceId) -> GameState {
        let mut g = GameState {
            width: 360.0,
            height: 640.0,
            fit: Fit::Contain,
            step: 1.0 / 60.0,
            acc: 0.0,
            prev: None,
            cur: None,
            touches: Vec::new(),
            ticks: 0,
        };
        let ui = self.instances[&inst].ui;
        let vm = self.vm.clone();
        if let Some(f) = vm.module.program.ui(ui).canvas {
            self.canvas_args = None;
            let _ = vm.call_fn(f, vec![Value::Instance(inst)], self);
            if let Some(a) = self.canvas_args.take() {
                let num = |i: usize| a.get(i).and_then(Value::as_f64);
                if let Some(w) = num(0) {
                    g.width = w as f32;
                }
                if let Some(h) = num(1) {
                    g.height = h as f32;
                }
                if let Some(Value::Token(t)) = a.get(2) {
                    g.fit = Fit::parse(t);
                }
                if let Some(hz) = num(3).filter(|hz| *hz >= 1.0) {
                    g.step = 1.0 / hz;
                }
            }
        }
        g
    }

    /// The games showing now.
    pub fn games(&self) -> Vec<InstanceId> {
        let mut v: Vec<InstanceId> = self.games.keys().copied().collect();
        v.sort_by_key(|i| i.0);
        v
    }

    /// What game `inst` drew at its last tick.
    pub fn scene(&self, inst: InstanceId) -> Option<&Scene> {
        self.games.get(&inst)?.cur.as_ref()
    }

    /// The game's settings, if it is showing.
    pub fn game(&self, inst: InstanceId) -> Option<&GameState> {
        self.games.get(&inst)
    }

    /// Where the phone is tilted: x and y from -1 to 1 (1 g).
    pub fn set_tilt(&mut self, x: f64, y: f64) {
        self.tilt = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
    }

    /// A finger on game `inst`'s canvas, at (x, y) in game units.
    pub fn game_touch(&mut self, inst: InstanceId, phase: Touch, id: u64, x: f64, y: f64) {
        let Some(g) = self.games.get_mut(&inst) else {
            return;
        };
        g.touches.retain(|t| t.0 != id);
        if phase != Touch::Up {
            g.touches.push((id, x, y));
        }
    }

    /// Run game `inst` on by `dt` seconds and give what to draw: the
    /// scene between its last two ticks. Navigation, stored state and
    /// app state the ticks change go out as usual (`take_ops`).
    pub fn game_frame(&mut self, inst: InstanceId, dt: f64) -> Option<Scene> {
        let g = self.games.get_mut(&inst)?;
        g.acc += dt.clamp(0.0, 0.25);
        let step = g.step;
        if g.cur.is_none() {
            // The first frame shows the game as it starts.
            let scene = self.draw_game(inst);
            self.games.get_mut(&inst)?.cur = scene;
        }
        let mut steps = 0;
        while self.games.get(&inst)?.acc >= step && steps < MAX_STEPS {
            self.games.get_mut(&inst)?.acc -= step;
            steps += 1;
            self.tick(inst, step);
            if !self.games.contains_key(&inst) || self.crash.is_some() {
                // It navigated away or crashed.
                self.end_event();
                return None;
            }
            let scene = self.draw_game(inst);
            let g = self.games.get_mut(&inst)?;
            g.prev = g.cur.take();
            g.cur = scene;
            g.ticks += 1;
        }
        let g = self.games.get_mut(&inst)?;
        if steps == MAX_STEPS {
            g.acc = g.acc.min(step);
        }
        let t = (g.acc / step) as f32;
        let scene = match (&g.prev, &g.cur) {
            (Some(a), Some(b)) => twila_canvas::interpolate(a, b, t),
            (None, Some(b)) => b.clone(),
            _ => return None,
        };
        // Game state changes every tick; only the canvas shows it, so the
        // views don't need to run for it.
        self.changed.retain(|(i, _)| {
            self.instances
                .get(i)
                .is_none_or(|i| self.vm.module.program.ui(i.ui).kind != UiKind::Game)
        });
        self.end_event();
        Some(scene)
    }

    fn tick(&mut self, inst: InstanceId, dt: f64) {
        let ui = self.instances[&inst].ui;
        let vm = self.vm.clone();
        let Some(h) = vm.module.program.ui(ui).handler("tick") else {
            return;
        };
        self.ticking = Some(inst);
        let r = vm.start_fn(h, vec![Value::Instance(inst), Value::Float(dt)], self);
        self.ticking = None;
        match r {
            Ok(Outcome::Done(_)) => {}
            Ok(Outcome::Waiting(fiber, id)) => {
                let screen = self.instances[&inst].screen;
                self.tasks.insert(
                    id,
                    Task {
                        fiber,
                        screen,
                        refresh: None,
                        then: None,
                        crash: None,
                        watch: None,
                    },
                );
            }
            Err(c) => self.crash_now(c),
        }
        self.run_queued();
    }

    fn crash_now(&mut self, c: Crash) {
        self.log.push(format!("crash: {c}"));
        self.report(&c);
        self.crash = Some(c);
        self.dirty = true;
    }

    /// Run the game's `view` and turn it into a scene.
    fn draw_game(&mut self, inst: InstanceId) -> Option<Scene> {
        let g = self.games.get(&inst)?;
        let mut scene = Scene::new(g.width, g.height, g.fit);
        let ui = self.instances.get(&inst)?.ui;
        let vm = self.vm.clone();
        let view = vm.module.program.ui(ui).view?;
        match vm.call_fn(view, vec![Value::Instance(inst)], self) {
            Ok(v) => self.scene_items(&v, &mut scene.items),
            Err(c) => {
                self.crash_now(c);
                return None;
            }
        }
        Some(scene)
    }

    fn scene_items(&mut self, v: &Value, out: &mut Vec<Item>) {
        match v {
            Value::Fragment(items) => {
                for i in items.iter() {
                    self.scene_items(i, out);
                }
            }
            Value::Keyed(_, v) => self.scene_items(v, out),
            Value::View(node) => {
                // Props a view reads state for are closures (spots): run them.
                let props: Vec<(String, Value)> = node
                    .props
                    .iter()
                    .map(|(k, v)| (k.to_string(), self.prop_value(v)))
                    .collect();
                let get = |n: &str| props.iter().find(|p| p.0 == n).map(|p| &p.1);
                self.scene_view(&node.kind, &get, out);
            }
            _ => {}
        }
    }

    fn prop_value(&mut self, v: &Value) -> Value {
        let vm = self.vm.clone();
        let r = match v {
            Value::Closure(c) if vm.module.program.func(c.func).spot => {
                vm.call(v, Vec::new(), self)
            }
            Value::Binding(_) => vm.deref(v.clone(), self),
            _ => Ok(v.clone()),
        };
        r.unwrap_or_else(|c| {
            self.crash_now(c);
            Value::None
        })
    }

    fn scene_view<'a>(
        &mut self,
        kind: &str,
        get: &dyn Fn(&str) -> Option<&'a Value>,
        out: &mut Vec<Item>,
    ) {
        {
            match kind {
                "Background" => {
                    if let Some(image) = get("image").and_then(Value::as_str) {
                        out.push(Item::Background {
                            image: image.to_string(),
                        });
                    }
                }
                "Text" => {
                    let text = get("value").map(|v| v.to_string()).unwrap_or_default();
                    let (x, y) = match get("at") {
                        Some(Value::Point(x, y)) => (*x as f32, *y as f32),
                        _ => (0.0, 0.0),
                    };
                    let size = match get("style") {
                        Some(Value::Token(t)) => self.theme.text_size(t).unwrap_or(match &**t {
                            "display" => 48.0,
                            "title" | "score" => 28.0,
                            "caption" => 13.0,
                            _ => 20.0,
                        }),
                        _ => 20.0,
                    };
                    let color = get("color")
                        .and_then(|c| self.color(c))
                        .unwrap_or(Rgba::WHITE);
                    out.push(Item::Text {
                        text,
                        x,
                        y,
                        size: size as f32,
                        color,
                    });
                }
                "Draw" => {
                    if let Some(v) = get("value") {
                        self.drawn(v.clone(), out);
                    }
                }
                _ => {}
            }
        }
    }

    /// `draw x`: a sprite, shape or particles, or a list of them.
    fn drawn(&mut self, v: Value, out: &mut Vec<Item>) {
        match v {
            Value::List(items) => {
                for i in items.iter() {
                    self.drawn(i.clone(), out);
                }
            }
            Value::Object(o) => {
                let id = Rc::as_ptr(&o) as usize as u64;
                let ob = o.borrow();
                let f = |n: &str| ob.get(n).and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let color = ob
                    .get("color")
                    .and_then(|c| self.color(c))
                    .unwrap_or(Rgba::WHITE);
                let image = ob
                    .get("image")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                match ob.kind {
                    "Sprite" => {
                        if ob.get("visible") == Some(&Value::Bool(false)) {
                            return;
                        }
                        out.push(Item::Sprite {
                            id,
                            image,
                            x: f("x"),
                            y: f("y"),
                            w: f("width"),
                            h: f("height"),
                            rotation: f("rotation").to_radians(),
                            alpha: ob.get("alpha").and_then(Value::as_f64).unwrap_or(1.0) as f32,
                        })
                    }
                    "Shape" if ob.get("shape").and_then(Value::as_str) == Some("circle") => out
                        .push(Item::Circle {
                            id,
                            x: f("x"),
                            y: f("y"),
                            r: f("width") / 2.0,
                            color,
                        }),
                    "Shape" => out.push(Item::Rect {
                        id,
                        x: f("x"),
                        y: f("y"),
                        w: f("width"),
                        h: f("height"),
                        color,
                    }),
                    "Particles" => out.push(Item::Particles {
                        id,
                        image,
                        x: f("x"),
                        y: f("y"),
                        bursts: f("bursts") as u32,
                        count: f("count") as u32,
                        color,
                    }),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A color value or theme token, for drawing.
    fn color(&self, v: &Value) -> Option<Rgba> {
        match v {
            Value::Color(c) => Rgba::hex(c),
            Value::Token(t) => {
                let hex = self
                    .theme
                    .color(t, self.dark)
                    .map(str::to_string)
                    .or_else(|| {
                        Some(
                            match &**t {
                                "primary" => "#0A84FF",
                                "danger" => "#FF453A",
                                "success" => "#30D158",
                                "warning" => "#FF9F0A",
                                "muted" => "#8E8E93",
                                "text" | "white" => "#FFFFFF",
                                "black" => "#000000",
                                _ => return None,
                            }
                            .to_string(),
                        )
                    })?;
                Rgba::hex(&hex)
            }
            _ => None,
        }
    }

    /// `input` inside a game's code.
    pub(crate) fn input(&self) -> Value {
        let touches = self
            .ticking
            .and_then(|g| self.games.get(&g))
            .map(|g| {
                g.touches
                    .iter()
                    .map(|(_, x, y)| {
                        Object::value("Touch", vec![("position", Value::Point(*x, *y))])
                    })
                    .collect()
            })
            .unwrap_or_default();
        Object::value(
            "Input",
            vec![
                ("tilt", Value::Point(self.tilt.0, self.tilt.1)),
                ("touches", Value::list(touches)),
            ],
        )
    }

    /// An image's size in game units (its pixels), if it can be read.
    pub(crate) fn image_size(&mut self, name: &str) -> Option<(f64, f64)> {
        if let Some(s) = self.image_sizes.get(name) {
            return *s;
        }
        let size = self
            .assets
            .as_ref()
            .and_then(|a| a.load(name))
            .and_then(|b| twila_canvas::png_size(&b))
            .map(|(w, h)| (w as f64, h as f64));
        if size.is_none() {
            self.log.push(format!(
                "warning: the image `{name}` isn't in the app's assets; it shows as a 32 x 32 box"
            ));
        }
        self.image_sizes.insert(name.to_string(), size);
        size
    }

    /// Games whose instances are gone stop.
    pub(crate) fn drop_games(&mut self) {
        let instances = &self.instances;
        self.games.retain(|g, _| instances.contains_key(g));
    }

    /// Every game's last scene, as text (headless runs).
    pub fn dump_games(&self) -> BTreeMap<u32, String> {
        self.games
            .iter()
            .filter_map(|(i, g)| Some((i.0, g.cur.as_ref()?.dump())))
            .collect()
    }
}
