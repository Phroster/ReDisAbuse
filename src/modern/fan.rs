//! Ventilators in the ceiling, with light falling through their blades. Follows `VentilationFan.cs`
//! of Disabuse. Only its first level has them.

use std::sync::Arc;

use super::art::{Sprite, OPAQUE};
use super::occlusion::Occlusion;
use super::paint::{mix, noise};
use super::walls::{Space, Walls};
use super::Frame;
use crate::canvas::Canvas;

const SIZE: usize = 66;
const VISIBLE: usize = SIZE / 2;
const FRAMES: usize = 144;
const REACH: usize = 112;
const SPREAD: usize = 156;
const WIDTH: usize = SIZE + SPREAD;

/// The pictures that all fans share: the blades in all positions for a fifth of a turn, after which
/// they look the same, and the light below them.
pub struct Blades {
    images: Vec<Sprite>,
    rays: Vec<Vec<u8>>,
}

fn steel(value: f32) -> u32 {
    let n = value.clamp(0.0, 249.0) as u32;
    OPAQUE | n << 16 | (n + 3) << 8 | (n + 6)
}

/// The frame around the blades. Nothing is outside, and zero is where the blades can be seen.
fn housing(x: f32, y: f32, radius: f32, grain: f32) -> Option<f32> {
    let edge = (33.0 - x.abs().max(y)).min((58.0 - x.abs() - y) * 0.71);
    let bright = x + y < 0.0;
    let pick = |a: f32, b: f32| if bright { a } else { b };
    Some(if edge < 0.0 {
        return None;
    } else if edge < 1.0 {
        10.0
    } else if edge < 3.0 {
        pick(93.0, 28.0) + grain
    } else if radius > 29.0 {
        let (dx, dy) = (x.abs() - 24.0, y - 24.0);
        if dx * dx + dy * dy < 5.0 {
            if dy > 0.0 && dx != 0.5 { 110.0 } else { 14.0 }
        } else {
            52.0 - y * 0.24 + grain
        }
    } else if radius > 26.0 {
        pick(17.0, 82.0) + grain
    } else if radius < 3.0 {
        pick(91.0, 52.0) + grain
    } else if radius < 6.0 {
        (if radius > 4.0 { pick(108.0, 24.0) } else { 40.0 }) + grain
    } else {
        // Narrow bars with a bright upper edge.
        match y as i32 % 8 {
            4 => 63.0 + grain,
            5 => 16.0 + grain,
            _ => 0.0,
        }
    })
}

impl Blades {
    fn new() -> Blades {
        let mut images = vec![vec![0; SIZE * VISIBLE]; FRAMES];
        let mut rays = vec![vec![0u8; WIDTH * REACH]; FRAMES];
        for y in 0..VISIBLE {
            for x in 0..SIZE {
                let (u, v) = (x as f32 - VISIBLE as f32 + 0.5, y as f32 + 0.5);
                let shade = 0.24 + 0.53 * (v / VISIBLE as f32).sqrt();
                let radius = u.hypot(v);
                let index = y * SIZE + x;
                let grain = noise(index as i64) * 8.0 - 4.0;
                let Some(rim) = housing(u, v, radius, grain) else { continue };
                if rim > 0.0 {
                    images.iter_mut().for_each(|im| im[index] = steel(rim * shade));
                    continue;
                }
                // The blades sweep back towards their tips. The grille throws its shadow on them.
                let angle = v.atan2(u) * 5.0 / std::f32::consts::TAU + radius * radius * 0.00046 + 1.0;
                let mut light = ((26.0 - radius) / 4.0).clamp(0.25, 1.0) * 0.8;
                if y % 8 >= 6 {
                    light *= 0.55;
                }
                for i in 0..FRAMES {
                    let blade = (angle - i as f32 / FRAMES as f32) % 1.0;
                    let cover = ((0.46 - (2.0 * blade - 1.0).abs()) * radius * 0.55 + 0.5).clamp(0.0, 1.0);
                    let face = 60.0 + 68.0 * (blade - 0.25) + if blade < 0.33 { 34.0 } else { 0.0 };
                    images[i][index] = steel((9.0 + light * cover * face + grain) * shade);
                    rays[i][y * WIDTH + SPREAD + x] = (255.0 * (1.0 - cover) * light) as u8;
                }
            }
        }
        rays.iter_mut().for_each(|r| bake(r));
        let images = images.into_iter().map(|p| Sprite::new(SIZE as i32, VISIBLE as i32, p)).collect();
        Blades { images, rays }
    }
}

/// Follows each gap away from a light above the right edge, one row at a time, so that the shadows of
/// the blades get wider on their way.
fn bake(rays: &mut [u8]) {
    let mut row = [0f32; WIDTH + 2];
    for y in 0..REACH {
        let fade = 1.0 - y as f32 / REACH as f32;
        let backlight = 44.0 + (y as f32 * 3.0).min(30.0);
        let depth = 43.0 + y as f32;
        for x in 0..WIDTH {
            let gap = rays[y * WIDTH + x] as f32 / 255.0;
            let source = x as f32 + (WIDTH - x) as f32 / depth;
            let column = (source as usize).min(WIDTH);
            row[x] = row[column] + (row[column + 1] - row[column]) * (source - column as f32) + gap;
            // Let the wider gaps make separate shafts of light.
            let alpha = backlight * gap * fade + 0.81 * row[x] * row[x] * fade * (2.0 - fade);
            rays[y * WIDTH + x] = (alpha * 0.65).min(255.0) as u8;
        }
        let mut before = 0.0;
        for x in 0..WIDTH {
            let now = row[x];
            row[x] = now * 0.86 + (before + row[x + 1]) * 0.07;
            before = now;
        }
    }
}

pub struct Fan {
    centre: i32,
    ceiling: i32,
    phase: f64,
    speed: f64,
    blades: Arc<Blades>,
}

/// The fans of a level: the middle, the ceiling, where its blades start and its turns per minute.
pub fn place(walls: &Walls, first: bool) -> Vec<Fan> {
    const PLACES: [(i32, i32, f64, f64); 5] = [
        (720, 30, 0.0, 6.5),
        (2100, 660, 31.0, 3.5),
        (1320, 1560, 95.0, 8.0),
        (2760, 2700, 58.0, 2.0),
        (3810, 3120, 117.0, 5.0),
    ];
    let same = PLACES.iter().all(|&(x, y, ..)| walls.solid(x, y - 1) && !walls.solid(x, y + 8));
    if !first || !same {
        return Vec::new();
    }
    let blades = Arc::new(Blades::new());
    PLACES.map(|(centre, ceiling, phase, speed)| Fan { centre, ceiling, phase, speed, blades: blades.clone() }).into()
}

impl Fan {
    fn left(&self) -> i32 {
        self.centre - VISIBLE as i32
    }

    fn turn(&self, tick: i64) -> usize {
        const TICKS_PER_BLADE: f64 = 60.0 * 60.0 / 5.0;
        (self.phase + tick as f64 * self.speed * FRAMES as f64 / TICKS_PER_BLADE) as usize % FRAMES
    }

    /// How much the fan pulls at steam from here, to the right.
    pub fn draft(&self, space: &Space, x: i32, y: i32) -> f32 {
        let (dx, dy) = (x - self.centre, y - self.ceiling);
        if !(48..=240).contains(&dy) || dx.abs() >= 180 {
            return 0.0;
        }
        let open = (12..dy - 8).step_by(6).all(|h| !space.solid(self.centre + dx * h / dy, self.ceiling + h));
        if !open {
            return 0.0;
        }
        let way = (dx as f32 / 32.0).clamp(-1.0, 1.0);
        let reach = (1.0 - dx.abs() as f32 / 180.0) * ((240 - dy) as f32 / 110.0).clamp(0.0, 1.0);
        way * reach * self.speed as f32 * 0.012
    }

    /// Call this before the light.
    pub fn draw(&self, on: &mut Canvas, frame: &Frame, occlusion: &mut Occlusion, tick: i64) {
        let image = &self.blades.images[self.turn(tick)];
        occlusion.add(image, self.left(), self.ceiling);
        image.draw(on, self.left() - frame.x, self.ceiling - frame.y);
    }

    /// Call this after it.
    pub fn draw_light(&self, on: &mut Canvas, frame: &Frame, tick: i64) {
        let (left, top) = (self.left() - SPREAD as i32 - frame.x, self.ceiling - frame.y);
        let (w, h) = (WIDTH as i32, REACH as i32);
        if left >= on.w || left + w <= 0 || top >= on.h || top + h <= 0 {
            return;
        }
        let rays = &self.blades.rays[self.turn(tick)];
        for y in (-top).max(0)..h.min(on.h - top) {
            for x in (-left).max(0)..w.min(on.w - left) {
                let alpha = rays[(y * w + x) as usize];
                if alpha != 0 {
                    let p = &mut on.pixels[((top + y) * on.w + left + x) as usize];
                    *p = mix(*p, 0x94c3e6, alpha as i32);
                }
            }
        }
    }
}
