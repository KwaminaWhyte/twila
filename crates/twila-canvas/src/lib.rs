//! 2D game renderer: sprite batching, text atlas, shapes, particles.
//!
//! A `game`'s view draws a [`Scene`]: a list of [`Item`]s in game units
//! (the `canvas(width:, height:)` the game asked for). The runtime makes
//! one per tick; [`interpolate`] blends the last two for frames between
//! ticks. With the `gpu` feature, [`gpu::Renderer`] draws scenes with
//! `wgpu` (Metal on iOS, Vulkan or GLES on Android).

#[cfg(feature = "gpu")]
pub mod gpu;
pub mod particles;
#[cfg(feature = "gpu")]
pub mod text;

/// How the game's area fits the view it's shown in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// All of it shows; bars fill the rest.
    #[default]
    Contain,
    /// It fills the view; edges may be cut.
    Cover,
    /// Stretched to the view.
    Fill,
}

impl Fit {
    pub fn parse(s: &str) -> Fit {
        match s {
            "cover" => Fit::Cover,
            "fill" => Fit::Fill,
            _ => Fit::Contain,
        }
    }

    /// Scale (x, y) and offset (x, y) from game units to view units.
    pub fn transform(self, game: (f32, f32), view: (f32, f32)) -> Transform {
        let (sx, sy) = (view.0 / game.0.max(1.0), view.1 / game.1.max(1.0));
        let (sx, sy) = match self {
            Fit::Contain => (sx.min(sy), sx.min(sy)),
            Fit::Cover => (sx.max(sy), sx.max(sy)),
            Fit::Fill => (sx, sy),
        };
        Transform {
            scale: (sx, sy),
            offset: ((view.0 - game.0 * sx) / 2.0, (view.1 - game.1 * sy) / 2.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub scale: (f32, f32),
    pub offset: (f32, f32),
}

impl Transform {
    /// A point in view units, in game units (touches).
    pub fn to_game(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.offset.0) / self.scale.0,
            (y - self.offset.1) / self.scale.1,
        )
    }
}

/// Straight (not premultiplied) RGBA, 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba(pub [f32; 4]);

impl Rgba {
    pub const WHITE: Rgba = Rgba([1.0, 1.0, 1.0, 1.0]);
    pub const BLACK: Rgba = Rgba([0.0, 0.0, 0.0, 1.0]);

    /// `#RGB`, `#RRGGBB` or `#RRGGBBAA`.
    pub fn hex(s: &str) -> Option<Rgba> {
        let h = s.strip_prefix('#')?;
        let n = |i: usize, len: usize| u8::from_str_radix(h.get(i..i + len)?, 16).ok();
        let c = |v: u8| v as f32 / 255.0;
        match h.len() {
            3 => {
                let d = |i| n(i, 1).map(|v| c(v * 17));
                Some(Rgba([d(0)?, d(1)?, d(2)?, 1.0]))
            }
            6 | 8 => Some(Rgba([
                c(n(0, 2)?),
                c(n(2, 2)?),
                c(n(4, 2)?),
                if h.len() == 8 { c(n(6, 2)?) } else { 1.0 },
            ])),
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let [r, g, bl, a] = self.0;
        if a >= 1.0 {
            format!("#{:02X}{:02X}{:02X}", b(r), b(g), b(bl))
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", b(r), b(g), b(bl), b(a))
        }
    }
}

/// One thing a game draws. Positions are in game units; a sprite's or a
/// shape's `x`, `y` is its centre (as `hits` sees it), text's is its top
/// left. `id` follows a scene object from tick to tick, for
/// interpolation and particles (0: none).
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// Fills the canvas.
    Background { image: String },
    Sprite {
        id: u64,
        image: String,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rotation: f32,
        alpha: f32,
    },
    Rect {
        id: u64,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
    },
    Circle {
        id: u64,
        x: f32,
        y: f32,
        r: f32,
        color: Rgba,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    },
    /// An emitter: `bursts` counts every `burst(...)` so far, the last
    /// one of `count` particles.
    Particles {
        id: u64,
        image: String,
        x: f32,
        y: f32,
        bursts: u32,
        count: u32,
        color: Rgba,
    },
}

/// What a game shows after a tick.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub fit: Fit,
    /// Behind everything, and in the bars `Fit::Contain` leaves.
    pub clear: Rgba,
    pub items: Vec<Item>,
}

impl Scene {
    pub fn new(width: f32, height: f32, fit: Fit) -> Scene {
        Scene {
            width,
            height,
            fit,
            clear: Rgba::BLACK,
            items: Vec::new(),
        }
    }

    /// The images it draws, for loading ahead.
    pub fn images(&self) -> impl Iterator<Item = &str> {
        self.items.iter().filter_map(|i| match i {
            Item::Background { image } | Item::Sprite { image, .. } => Some(image.as_str()),
            Item::Particles { image, .. } if !image.is_empty() => Some(image.as_str()),
            _ => None,
        })
    }

    /// One line per item, for headless runs and tests.
    pub fn dump(&self) -> String {
        let mut out = format!("Canvas {}x{} {:?}\n", self.width, self.height, self.fit);
        let r = |v: f32| (v * 10.0).round() / 10.0;
        for i in &self.items {
            let line = match i {
                Item::Background { image } => format!("background {image}"),
                Item::Sprite {
                    image, x, y, w, h, ..
                } => format!(
                    "sprite {image} at ({}, {}) {}x{}",
                    r(*x),
                    r(*y),
                    r(*w),
                    r(*h)
                ),
                Item::Rect {
                    x, y, w, h, color, ..
                } => format!(
                    "rect at ({}, {}) {}x{} {}",
                    r(*x),
                    r(*y),
                    r(*w),
                    r(*h),
                    color.to_hex()
                ),
                Item::Circle {
                    x,
                    y,
                    r: rad,
                    color,
                    ..
                } => format!(
                    "circle at ({}, {}) radius {} {}",
                    r(*x),
                    r(*y),
                    r(*rad),
                    color.to_hex()
                ),
                Item::Text {
                    text, x, y, size, ..
                } => {
                    format!("text {text:?} at ({}, {}) size {}", r(*x), r(*y), r(*size))
                }
                Item::Particles {
                    image,
                    x,
                    y,
                    bursts,
                    ..
                } => format!(
                    "particles {image} at ({}, {}) bursts {bursts}",
                    r(*x),
                    r(*y)
                ),
            };
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
        out
    }
}

/// The scene `t` of the way from `a` to `b` (0..=1): objects in both
/// (by `id`) move between where they were and where they are.
pub fn interpolate(a: &Scene, b: &Scene, t: f32) -> Scene {
    if t >= 1.0 || a.items.is_empty() {
        return b.clone();
    }
    let lerp = |p: f32, q: f32| p + (q - p) * t;
    let before: std::collections::HashMap<u64, (f32, f32)> = a
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Sprite { id, x, y, .. }
            | Item::Rect { id, x, y, .. }
            | Item::Circle { id, x, y, .. }
            | Item::Particles { id, x, y, .. }
                if *id != 0 =>
            {
                Some((*id, (*x, *y)))
            }
            _ => None,
        })
        .collect();
    let mut s = b.clone();
    for i in &mut s.items {
        if let Item::Sprite { id, x, y, .. }
        | Item::Rect { id, x, y, .. }
        | Item::Circle { id, x, y, .. }
        | Item::Particles { id, x, y, .. } = i
            && let Some(&(px, py)) = before.get(id)
        {
            *x = lerp(px, *x);
            *y = lerp(py, *y);
        }
    }
    s
}

/// A PNG's width and height, from its header.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Some((be(16), be(20)))
}

/// Where a game's images, sounds and fonts come from: the folder beside
/// the app's `.twl` file in dev, the app bundle in release builds.
pub trait Assets {
    fn load(&self, name: &str) -> Option<Vec<u8>>;

    /// Whether there's an asset by this name.
    fn has(&self, name: &str) -> bool {
        self.load(name).is_some()
    }
}

/// The dark mode twin of an asset's name: `logo~dark.png` for `logo.png`
/// (ADR-047). `None` for a web address or a file the phone gave.
pub fn dark_name(name: &str) -> Option<String> {
    if name.is_empty() || name.contains("://") || name.starts_with('/') || name.contains("~dark") {
        return None;
    }
    let file = name.rsplit('/').next().unwrap_or(name);
    Some(match file.rfind('.').filter(|i| *i > 0) {
        Some(i) => {
            let at = name.len() - file.len() + i;
            format!("{}~dark{}", &name[..at], &name[at..])
        }
        None => format!("{name}~dark"),
    })
}

/// Assets in a folder.
pub struct Folder(pub std::path::PathBuf);

impl Assets for Folder {
    fn load(&self, name: &str) -> Option<Vec<u8>> {
        if name.contains("..") {
            return None;
        }
        std::fs::read(self.0.join(name)).ok()
    }

    fn has(&self, name: &str) -> bool {
        !name.contains("..") && self.0.join(name).is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_assets_dark_twin() {
        assert_eq!(dark_name("logo.png").as_deref(), Some("logo~dark.png"));
        assert_eq!(
            dark_name("brand/logo.v2.png").as_deref(),
            Some("brand/logo.v2~dark.png")
        );
        assert_eq!(dark_name("logo").as_deref(), Some("logo~dark"));
        assert_eq!(dark_name("logo~dark.png"), None);
        assert_eq!(dark_name("https://x.example/logo.png"), None);
        assert_eq!(dark_name("/var/mobile/photo.jpg"), None);
    }

    #[test]
    fn fit_contain_letterboxes() {
        let t = Fit::Contain.transform((360.0, 640.0), (720.0, 1600.0));
        assert_eq!(t.scale, (2.0, 2.0));
        assert_eq!(t.offset, (0.0, 160.0));
        assert_eq!(t.to_game(360.0, 800.0), (180.0, 320.0));
        let c = Fit::Cover.transform((360.0, 640.0), (720.0, 1600.0));
        assert_eq!(c.scale, (2.5, 2.5));
    }

    #[test]
    fn colors() {
        assert_eq!(Rgba::hex("#fff"), Some(Rgba::WHITE));
        assert_eq!(Rgba::hex("#FF000080").unwrap().to_hex(), "#FF000080");
        assert_eq!(Rgba::hex("nope"), None);
    }

    #[test]
    fn interpolates_by_id() {
        let mut a = Scene::new(10.0, 10.0, Fit::Contain);
        let sprite = |id, x| Item::Sprite {
            id,
            image: "s.png".into(),
            x,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            rotation: 0.0,
            alpha: 1.0,
        };
        a.items = vec![sprite(1, 0.0)];
        let mut b = a.clone();
        b.items = vec![sprite(1, 10.0), sprite(2, 4.0)];
        let m = interpolate(&a, &b, 0.25);
        assert_eq!(m.items, vec![sprite(1, 2.5), sprite(2, 4.0)]);
    }
}
