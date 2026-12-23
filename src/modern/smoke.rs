//! Smoke and dust. Follows `SmokePuff.cs` and `LandingDust.cs` of Disabuse, and `SmokeLayer.cs` of
//! DTC.Core, which came with this note:
//!
//! Code authored by Dean Edis (DeanTheCoder).
//! Anyone is free to copy, modify, use, compile, or distribute this software,
//! either in source code form or as a compiled binary, for any non-commercial
//! purpose.
//!
//! If you modify the code, please retain this copyright header,
//! and consider contributing back to the repository or letting us know
//! about your modifications. Your contributions are valued!
//!
//! THE SOFTWARE IS PROVIDED AS IS, WITHOUT WARRANTY OF ANY KIND.

use rayon::prelude::*;

use super::lighting::{smoke_color, Lighting};
use super::paint::{ellipse, mix, noise};
use super::Frame;
use crate::canvas::Canvas;

/// Smoke that drifts away from where it came from.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub x: f32,
    pub y: f32,
    pub tick: i64,
    /// How many ticks it lasts.
    pub life: i64,
    pub drift: f32,
    pub scale: f32,
    pub opacity: f32,
    pub soot: f32,
}

impl Puff {
    /// A faint wisp from something broken. `damage` goes up to 4.
    pub fn wisp(x: i32, y: i32, tick: i64, damage: f32) -> Puff {
        let seed = tick * 8 + x as i64 * 7919;
        let n = |k: i64| noise(seed + k);
        // The density comes in loose clusters.
        let t = tick as f32;
        let density = 0.75 + 0.25 * (t * 0.18 + (t * 0.05).sin()).sin();
        Puff {
            x: x as f32 + n(0) * 7.0 - 3.5,
            y: y as f32 + n(1) * 8.0 - 4.0,
            tick,
            life: 65 + (n(2) * 55.0) as i64,
            drift: n(3) * 36.0 - 18.0,
            scale: 0.60 + 0.12 * damage + n(4) * 0.56,
            opacity: density * (0.09 + 0.045 * damage + n(5) * 0.14),
            soot: 0.12 + n(6) * 0.76,
        }
    }

    pub fn expired(&self, tick: i64) -> bool {
        tick - self.tick >= self.life
    }

    fn draw(&self, layer: &mut Layer, frame: &Frame, tick: i64) {
        let age = tick - self.tick;
        if age <= 0 || age >= self.life {
            return;
        }
        let p = age as f32 / self.life as f32;
        let phase = noise(self.tick + self.x as i64) * std::f32::consts::TAU;
        let x = self.x - frame.x as f32 + self.drift * p + (phase + p * 4.0).sin() * p * 7.0;
        let y = self.y - frame.y as f32 - age as f32 / 120.0 * 44.0 * self.scale.sqrt();
        let strength = 180.0 * self.opacity * (age as f32 / 5.0).min(1.0) * (1.0 - p).powf(0.8);
        let soot = 255.0 * self.soot * (1.0 - p).powf(1.5);
        layer.ellipse(x, y, (5.0 + p * 12.0) * self.scale, (6.0 + p * 15.0) * self.scale, strength, soot as u32);
    }
}

/// What goes up to both sides when somebody lands.
#[derive(Clone, Copy, Debug)]
pub struct Dust {
    pub x: i32,
    pub y: i32,
    pub tick: i64,
    pub strength: f32,
}

const DUST_LIFE: i64 = 54;

impl Dust {
    pub fn expired(&self, tick: i64) -> bool {
        tick - self.tick >= DUST_LIFE
    }

    fn draw(&self, layer: &mut Layer, frame: &Frame, tick: i64) {
        let age = (tick - self.tick) as f32;
        if age < 0.0 {
            return;
        }
        let k = self.strength;
        let seed = self.tick * 53 + self.x as i64 * 7;
        for i in 0..2 * (2 + (5.0 * k) as i64) {
            let n = |offset: i64| noise(seed + i * 4 + offset);
            let t = (age + 1.0) / (DUST_LIFE as f32 * (0.6 + 0.4 * n(0)));
            if t >= 1.0 {
                continue;
            }
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let spread = (1.0 - (1.0 - t).powi(4)) * (12.0 + 23.0 * k);
            let x = (self.x - frame.x) as f32 + side * (5.0 + (0.25 + n(1)) * spread);
            let y = (self.y - frame.y) as f32 - 3.0 - t * (10.0 + 20.0 * n(2));
            let size = (7.0 + 12.0 * t) * (0.65 + n(3) * 0.7);
            let alpha = 143.0 * k * ((age + 1.0) / 4.0).min(1.0) * (1.0 - t) * (1.0 - t * t);
            layer.ellipse(x, y, size * 1.4, size * (0.67 + t * 0.35), alpha, 22);
        }
    }
}

/// Adds up all smoke on the screen before it gets its light.
#[derive(Default)]
pub struct Layer {
    w: i32,
    h: i32,
    /// How thick and how dark it is.
    pixels: Vec<(u8, u8)>,
    any: bool,
}

impl Layer {
    pub fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, strength: f32, soot: u32) {
        if x + rx < 0.0 || y + ry < 0.0 || x - rx > self.w as f32 || y - ry > self.h as f32 {
            return;
        }
        let pixels = &mut self.pixels;
        ellipse((self.w, self.h), x, y, rx, ry, strength, |i, opacity| {
            let p = &mut pixels[i];
            let rest = p.0 as u32 * (255 - opacity) / 255;
            let sum = rest + opacity;
            *p = (sum as u8, ((p.1 as u32 * rest + soot * opacity) / sum) as u8);
        });
        self.any = true;
    }

    /// Draws smoke and dust in the light of the room.
    pub fn draw(&mut self, on: &mut Canvas, frame: &Frame, light: &Lighting, puffs: &[Puff], dust: &[Dust], tick: i64) {
        if (self.w, self.h) != (on.w, on.h) {
            *self = Layer { w: on.w, h: on.h, pixels: vec![(0, 0); on.pixels.len()], any: false };
        }
        puffs.iter().for_each(|p| p.draw(self, frame, tick));
        dust.iter().for_each(|d| d.draw(self, frame, tick));
        if !self.any {
            return;
        }
        let w = on.w as usize;
        let lines = on.pixels.par_chunks_mut(w).zip(self.pixels.par_chunks_mut(w)).with_min_len(32).enumerate();
        lines.for_each(|(y, (line, smoke))| {
            for (x, (p, s)) in line.iter_mut().zip(smoke).enumerate() {
                if s.0 != 0 {
                    let (opacity, soot) = std::mem::take(s);
                    let lit = light.on_smoke(frame.x + x as i32, frame.y + y as i32, smoke_color(soot as i32));
                    *p = mix(*p, lit, opacity as i32);
                }
            }
        });
        self.any = false;
    }
}
