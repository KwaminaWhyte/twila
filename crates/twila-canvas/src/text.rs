//! The text atlas: glyphs rasterized once per size into one texture, so a
//! frame's text is quads like any sprite.

use std::collections::HashMap;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

/// Space Grotesk Bold (SIL Open Font License, `fonts/OFL.txt`): scores and
/// labels in games.
const FONT: &[u8] = include_bytes!("../fonts/SpaceGrotesk-Bold.ttf");

/// The atlas's width, and the most rows it grows to.
pub const SIZE: u32 = 1024;
/// Rows it starts with: a score's digits at one size fit in far fewer, and
/// a full 1024 x 1024 atlas is 1 MB on the GPU and 1 MB in the app.
const START_ROWS: u32 = 64;

/// Where a glyph is in the atlas, and how to place it.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    /// Texel rectangle in the atlas.
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// From the pen position on the baseline to the glyph's top left.
    pub left: f32,
    pub top: f32,
    pub advance: f32,
}

/// A placed glyph: where in pixels, and which atlas cell.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub glyph: Glyph,
}

pub struct Atlas {
    font: FontRef<'static>,
    glyphs: HashMap<(char, u32), Option<Glyph>>,
    /// Alpha coverage, `SIZE` x `height`.
    pub pixels: Vec<u8>,
    /// Rows: it doubles when a glyph doesn't fit, up to `SIZE`.
    pub height: u32,
    /// Rows changed since the last upload.
    pub dirty: Option<(u32, u32)>,
    shelf_x: u32,
    shelf_y: u32,
    shelf_h: u32,
}

impl Default for Atlas {
    fn default() -> Atlas {
        Atlas::new()
    }
}

impl Atlas {
    pub fn new() -> Atlas {
        Atlas {
            font: FontRef::try_from_slice(FONT).expect("the bundled font parses"),
            glyphs: HashMap::new(),
            pixels: vec![0; (SIZE * START_ROWS) as usize],
            height: START_ROWS,
            dirty: None,
            shelf_x: 1,
            shelf_y: 1,
            shelf_h: 0,
        }
    }

    /// Lay out `text` at `px` pixels high with its top left at (x, y);
    /// new glyphs go into the atlas.
    pub fn layout(&mut self, text: &str, px: f32, x: f32, y: f32) -> Vec<Placed> {
        let size = px.round().clamp(4.0, 256.0) as u32;
        let font = self.font.clone();
        let scaled = font.as_scaled(PxScale::from(size as f32));
        let ascent = scaled.ascent();
        let line = scaled.height() + scaled.line_gap();
        let mut out = Vec::new();
        let (mut pen_x, mut base) = (x, y + ascent);
        let mut prev = None;
        for ch in text.chars() {
            if ch == '\n' {
                pen_x = x;
                base += line;
                prev = None;
                continue;
            }
            let id = scaled.glyph_id(ch);
            if let Some(p) = prev {
                pen_x += scaled.kern(p, id);
            }
            prev = Some(id);
            let advance = scaled.h_advance(id);
            if let Some(g) = self.glyph(ch, size) {
                out.push(Placed {
                    x: (pen_x + g.left).round(),
                    y: (base + g.top).round(),
                    glyph: g,
                });
            }
            pen_x += advance;
        }
        out
    }

    /// The width of `text` at `px` pixels, for centring.
    pub fn width(&self, text: &str, px: f32) -> f32 {
        let scaled = self.font.as_scaled(PxScale::from(px.round().max(1.0)));
        text.chars()
            .map(|c| scaled.h_advance(scaled.glyph_id(c)))
            .sum()
    }

    fn glyph(&mut self, ch: char, size: u32) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&(ch, size)) {
            return *g;
        }
        let g = self.rasterize(ch, size);
        self.glyphs.insert((ch, size), g);
        g
    }

    fn rasterize(&mut self, ch: char, size: u32) -> Option<Glyph> {
        let font = self.font.clone();
        let scaled = font.as_scaled(PxScale::from(size as f32));
        let glyph = scaled.scaled_glyph(ch);
        let advance = scaled.h_advance(glyph.id);
        let outlined = font.outline_glyph(glyph)?;
        let b = outlined.px_bounds();
        let (w, h) = (b.width().ceil() as u32, b.height().ceil() as u32);
        if w == 0 || h == 0 || w + 2 > SIZE || h + 2 > SIZE {
            return None;
        }
        if self.shelf_x + w + 1 > SIZE {
            self.shelf_x = 1;
            self.shelf_y += self.shelf_h + 1;
            self.shelf_h = 0;
        }
        while self.shelf_y + h + 1 > self.height && self.height < SIZE {
            self.height = (self.height * 2).min(SIZE);
            self.pixels.resize((SIZE * self.height) as usize, 0);
            self.dirty = Some((0, self.height));
        }
        if self.shelf_y + h + 1 > self.height {
            // Full: start again (the next frames re-add what they use).
            self.clear();
        }
        let (gx, gy) = (self.shelf_x, self.shelf_y);
        outlined.draw(|x, y, c| {
            let i = ((gy + y) * SIZE + gx + x) as usize;
            self.pixels[i] = (c.clamp(0.0, 1.0) * 255.0) as u8;
        });
        self.shelf_x += w + 1;
        self.shelf_h = self.shelf_h.max(h);
        self.dirty = Some(match self.dirty {
            Some((a, b)) => (a.min(gy), b.max(gy + h)),
            None => (gy, gy + h),
        });
        Some(Glyph {
            x: gx,
            y: gy,
            w,
            h,
            left: b.min.x,
            top: b.min.y,
            advance,
        })
    }

    fn clear(&mut self) {
        self.glyphs.clear();
        self.pixels.fill(0);
        self.shelf_x = 1;
        self.shelf_y = 1;
        self.shelf_h = 0;
        self.dirty = Some((0, self.height));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out_and_caches_glyphs() {
        let mut a = Atlas::new();
        let placed = a.layout("12s", 28.0, 10.0, 20.0);
        assert_eq!(placed.len(), 3);
        assert!(placed[0].x >= 10.0 && placed[1].x > placed[0].x);
        // Digits sit below the top and above top + size.
        assert!(placed.iter().all(|p| p.y >= 20.0 && p.y < 48.0));
        let dirty = a.dirty.take();
        assert!(dirty.is_some());
        a.layout("21", 28.0, 0.0, 0.0);
        assert!(a.dirty.is_none(), "cached glyphs aren't drawn again");
        assert!(a.width("12s", 28.0) > 20.0);
    }

    #[test]
    fn grows_when_full_and_keeps_what_it_has() {
        let mut a = Atlas::new();
        assert_eq!(a.height, START_ROWS);
        let first = a.layout("A", 40.0, 0.0, 0.0)[0].glyph;
        // Big glyphs at many sizes fill the first rows.
        for size in 30..90 {
            a.layout("WM", size as f32, 0.0, 0.0);
        }
        assert!(a.height > START_ROWS && a.height <= SIZE);
        assert_eq!(a.pixels.len(), (SIZE * a.height) as usize);
        assert_eq!(a.dirty, Some((0, a.height)), "a grown atlas uploads whole");
        // The first glyph is where it was.
        let again = a.layout("A", 40.0, 0.0, 0.0)[0].glyph;
        assert_eq!((again.x, again.y), (first.x, first.y));
    }
}
