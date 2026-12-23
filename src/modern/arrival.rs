//! How something appears out of thin air: a line of light goes up through it and pulls motes onto
//! its picture. Follows `TransportBeam.cs` of Disabuse.

use std::sync::Arc;

use super::art::{Sprite, OPAQUE};
use super::lamps::Lamp;
use super::paint::{mix, noise, Tone};
use super::Frame;
use crate::canvas::Canvas;

const CYAN: u32 = 0x41eeff;
const WHITE: u32 = 0xdbffff;

/// How many ticks it takes a robot to appear, and a step.
pub const ROBOT: i64 = 60;
pub const STEP: i64 = 42;

pub struct Arrival {
    pub sprite: Arc<Sprite>,
    pub left: i32,
    pub top: i32,
    /// From 0 up to 1.
    pub phase: f32,
    /// Which of the figures this is. Nothing for what hangs on the wall.
    pub figure: Option<usize>,
}

impl Arrival {
    fn power(&self) -> f32 {
        ((self.phase + 0.04) * 6.0).min((1.0 - self.phase) * 5.0).clamp(0.0, 1.0)
    }

    fn scan(&self) -> i32 {
        (self.sprite.h as f32 * (1.18 - self.phase * 1.4)) as i32
    }

    pub fn lamp(&self) -> Lamp {
        let (w, h) = (self.sprite.w, self.sprite.h);
        let tone = Tone(0.19, 0.92, 1.36);
        Lamp::new(self.left + w / 2, self.top + self.scan(), w + 35, h + 64, tone).dimmed(self.power())
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        let (left, top) = (self.left - frame.x, self.top - frame.y);
        let (w, h) = (self.sprite.w, self.sprite.h);
        let (power, scan) = (self.power(), self.scan());
        on.glow(left + w / 2, top + scan, w * 2 / 3, 15, CYAN, 105.0 * power);
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2).filter(|&x| self.sprite.opaque(x, y)) {
                let seed = (y * w + x) as i64 * 7 + 1;
                let grain = noise(seed);
                let distance = (y - scan).abs();
                if distance <= 2 || (distance as f32) < 13.0 * grain {
                    let (color, alpha) = if distance <= 2 { (WHITE, 245.0) } else { (CYAN, 160.0) };
                    let color = mix(self.sprite.pixel(x, y) & !OPAQUE, color, (power * alpha) as i32);
                    on.rect(left + x, top + y, 2, 2, color);
                }
                if grain > 0.23 {
                    continue;
                }
                // Each mote lands when the line gets to its row, and glitters for a moment.
                let arrives = (1.18 - y as f32 / h as f32) / 1.4 + (grain - 0.115) * 0.55;
                let t = (arrives - self.phase) / 0.36;
                if !(-0.22..=1.0).contains(&t) {
                    continue;
                }
                let strength = power * if t < 0.0 { 1.0 + t / 0.22 } else { ((1.0 - t) * 3.0).min(1.0) };
                let fall = t.max(0.0);
                let u = left + x + ((noise(seed + 1) - 0.5) * 105.0 * fall * fall) as i32;
                let v = top + y - ((28.0 + noise(seed + 2) * 88.0) * fall) as i32;
                if u < 0 || v < 0 || u >= on.w || v >= on.h {
                    continue;
                }
                let color = if grain < 0.08 { WHITE } else { CYAN };
                let length = 1 + (fall * 6.0) as i32;
                for i in 0..length {
                    on.touch(u, v - i, color, (255.0 * strength * (length - i) as f32 / length as f32) as i32);
                }
                if grain < 0.08 {
                    on.glow(u, v, 4, 6, CYAN, 120.0 * strength);
                }
            }
        }
    }
}
