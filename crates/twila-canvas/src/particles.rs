//! Particles: each `burst(count)` of an emitter throws `count` particles
//! out from where it is; they fall, slow and fade. They are only drawn,
//! never seen by the game's code, so they live here and not in the VM.

use std::collections::HashMap;

use crate::{Item, Rgba, Scene};

/// How long a particle lives, in seconds.
pub const LIFE: f32 = 0.9;
const GRAVITY: f32 = 380.0;
const DRAG: f32 = 1.6;
/// Bursts one emitter starts in one frame, at most.
const MAX_BURSTS_A_FRAME: u32 = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub size: f32,
    pub image: String,
    pub color: Rgba,
}

/// Every emitter's live particles.
#[derive(Default)]
pub struct System {
    seen: HashMap<u64, u32>,
    pub live: Vec<Particle>,
    seed: u32,
}

impl System {
    /// Start the bursts `scene` adds and move every particle on by `dt`.
    pub fn step(&mut self, scene: &Scene, dt: f32) {
        for item in &scene.items {
            let Item::Particles {
                id,
                image,
                x,
                y,
                bursts,
                count,
                color,
            } = item
            else {
                continue;
            };
            let seen = self.seen.insert(*id, *bursts).unwrap_or(0);
            // Ticks can outrun frames (a 120 Hz tick on a 60 Hz screen, or
            // catching up after a stall): every burst since the last frame
            // throws its particles, up to a few at once.
            let new = bursts.saturating_sub(seen).min(MAX_BURSTS_A_FRAME);
            if new > 0 {
                for _ in 0..(count * new).min(400) {
                    let a = self.rand() * std::f32::consts::TAU;
                    let speed = 60.0 + self.rand() * 220.0;
                    let size = 3.0 + self.rand() * 5.0;
                    self.live.push(Particle {
                        x: *x,
                        y: *y,
                        vx: a.cos() * speed,
                        vy: a.sin() * speed - 80.0,
                        age: 0.0,
                        size,
                        image: image.clone(),
                        color: *color,
                    });
                }
            }
        }
        let k = (1.0 - DRAG * dt).max(0.0);
        for p in &mut self.live {
            p.age += dt;
            p.vy += GRAVITY * dt;
            p.vx *= k;
            p.vy *= k;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.live.retain(|p| p.age < LIFE);
    }

    /// The particles as sprites (with an image) or circles.
    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        self.live.iter().map(|p| {
            let fade = 1.0 - p.age / LIFE;
            if p.image.is_empty() {
                let mut c = p.color;
                c.0[3] *= fade;
                Item::Circle {
                    id: 0,
                    x: p.x,
                    y: p.y,
                    r: p.size / 2.0,
                    color: c,
                }
            } else {
                Item::Sprite {
                    id: 0,
                    image: p.image.clone(),
                    x: p.x,
                    y: p.y,
                    w: p.size * 2.0,
                    h: p.size * 2.0,
                    rotation: 0.0,
                    alpha: fade,
                }
            }
        })
    }

    /// 0..1, the same run after run (xorshift).
    fn rand(&mut self) -> f32 {
        if self.seed == 0 {
            self.seed = 0x9E37_79B9;
        }
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fit;

    #[test]
    fn a_burst_lives_then_fades() {
        let mut s = Scene::new(100.0, 100.0, Fit::Contain);
        s.items.push(Item::Particles {
            id: 7,
            image: String::new(),
            x: 50.0,
            y: 50.0,
            bursts: 1,
            count: 12,
            color: Rgba::WHITE,
        });
        let mut sys = System::default();
        sys.step(&s, 1.0 / 60.0);
        assert_eq!(sys.live.len(), 12);
        // The same burst count adds nothing.
        sys.step(&s, 1.0 / 60.0);
        assert_eq!(sys.live.len(), 12);
        for _ in 0..60 {
            sys.step(&s, 1.0 / 60.0);
        }
        assert!(sys.live.is_empty());
    }

    #[test]
    fn bursts_between_frames_all_show() {
        let burst = |bursts| {
            let mut s = Scene::new(100.0, 100.0, Fit::Contain);
            s.items.push(Item::Particles {
                id: 7,
                image: String::new(),
                x: 50.0,
                y: 50.0,
                bursts,
                count: 10,
                color: Rgba::WHITE,
            });
            s
        };
        let mut sys = System::default();
        sys.step(&burst(1), 1.0 / 60.0);
        assert_eq!(sys.live.len(), 10);
        // Two ticks burst before the next frame.
        sys.step(&burst(3), 1.0 / 60.0);
        assert_eq!(sys.live.len(), 30);
    }
}
