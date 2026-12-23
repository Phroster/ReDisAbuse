//! Things made of light: pickups that fly to the player, teleporters, the way out of a level, force
//! fields, and bubbles in the lava. Follows `PickupTransfer.cs`, `PickupPixel.cs`, `Teleport.cs`,
//! `Resurrection.cs`, `ForceField.cs` and `LavaBubbles.cs` of Disabuse.

use std::sync::Arc;

use super::art::Sprite;
use super::lamps::{Bulb, Lamp};
use super::paint::{add, mix, noise, Dice, Tone};
use super::Frame;
use crate::canvas::Canvas;

// ---- pickups -----------------------------------------------------------------------------------

struct Pixel {
    offset: (f32, f32),
    color: u32,
    at: (f32, f32),
    before: (f32, f32),
    /// A few of them miss the player and fall.
    drift: Option<(f32, f32)>,
    delay: i32,
    time: i32,
    spread: f32,
}

/// The pixels of a pickup on their way to the player.
pub struct Transfer {
    origin: (f32, f32),
    light: (f32, f32),
    pixels: Vec<Pixel>,
    /// Goes to the armour, not to the gun.
    suit: bool,
    side: f32,
    tone: Tone,
    color: u32,
    age: i32,
}

const TRANSFER: i32 = 40;

impl Transfer {
    #[allow(clippy::too_many_arguments)]
    pub fn new(sprite: &Sprite, left: i32, top: i32, suit: bool, side: i32, tone: Tone, color: u32) -> Transfer {
        let origin = ((left + sprite.w / 2) as f32, (top + sprite.h / 2) as f32);
        let mut dice = Dice((left * 397 + top) as i64);
        let mut pixels = Vec::new();
        for y in (0..sprite.h).step_by(2) {
            for x in (0..sprite.w).step_by(2) {
                if !sprite.opaque(x, y) {
                    continue;
                }
                let at = ((left + x) as f32, (top + y) as f32);
                let misses = dice.roll() < 1.0 / 22.0;
                let drift = (dice.range(-2.0, 2.0), -dice.range(1.0, 3.0));
                pixels.push(Pixel {
                    offset: (at.0 - origin.0, at.1 - origin.1),
                    color: sprite.pixel(x, y) & 0xffffff,
                    at,
                    before: at,
                    drift: misses.then_some(drift),
                    delay: dice.pick(0, 9),
                    time: dice.pick(12, 21),
                    spread: dice.roll() * 0.88,
                });
            }
        }
        Transfer { origin, light: origin, pixels, suit, side: side as f32, tone, color, age: 0 }
    }

    /// Curls around the figure before it gets faster towards where it goes.
    fn path(&self, target: (f32, f32), t: f32) -> (f32, f32) {
        let arc = 4.0 * t * (1.0 - t);
        let bend = (-24.0 * self.side, if self.suit { -17.0 } else { -10.0 });
        (
            self.origin.0 + (target.0 - self.origin.0) * t * t + bend.0 * arc,
            self.origin.1 + (target.1 - self.origin.1) * t * t + bend.1 * arc,
        )
    }

    /// `target` is the middle of the player. Returns whether there is anything left to see.
    pub fn update(&mut self, target: (i32, i32)) -> bool {
        self.age += 1;
        if self.age >= TRANSFER {
            return false;
        }
        let target = (target.0 as f32, target.1 as f32);
        self.light = self.path(target, ((self.age - 4) as f32 / 16.0).clamp(0.0, 1.0));
        for i in 0..self.pixels.len() {
            let age = self.age - self.pixels[i].delay;
            let time = self.pixels[i].time;
            if age <= 0 {
                continue;
            }
            let t = age as f32 / time as f32;
            let path = self.path(target, t.min(1.0));
            let p = &mut self.pixels[i];
            p.before = p.at;
            if age > time {
                if let Some(d) = &mut p.drift {
                    d.1 += 0.38;
                    p.at = (p.at.0 + d.0, p.at.1 + d.1);
                }
                continue;
            }
            let arc = 4.0 * t * (1.0 - t);
            let (sin, cos) = (t * 5.5 * self.side).sin_cos();
            let (x, y) = p.offset;
            let k = 1.0 - t + arc * p.spread;
            p.at = (path.0 + (x * cos - y * sin) * k, path.1 + (x * sin + y * cos) * k);
        }
        true
    }

    fn power(&self) -> f32 {
        let age = self.age as f32;
        if age <= 20.0 { 0.6 + age * 0.025 } else { 1.1 * ((TRANSFER as f32 - age) / 20.0).powi(2) }
    }

    pub fn lamp(&self) -> Lamp {
        Lamp::new(self.light.0 as i32, self.light.1 as i32, 92, 78, self.tone).dimmed(self.power())
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        let view = (frame.x as f32, frame.y as f32);
        for p in &self.pixels {
            let age = self.age - p.delay;
            let past = age - p.time;
            if past > 0 && (p.drift.is_none() || past > 11) {
                continue;
            }
            let at = (p.at.0 - view.0, p.at.1 - view.1);
            let (x, y) = (at.0 as i32, at.1 as i32);
            if age <= 0 {
                on.rect(x, y, 2, 2, p.color);
                continue;
            }
            let mut color = mix(p.color, self.color, (age * 24).min(125));
            color = mix(color, 0xfff5d8, (age * 8).min(180));
            let trail = (p.before.0 - p.at.0, p.before.1 - p.at.1);
            for i in 1..=3 {
                let k = i as f32 * 0.22;
                on.touch((at.0 + trail.0 * k) as i32, (at.1 + trail.1 * k) as i32, self.color, 135 - i * 32);
            }
            if past > 0 {
                color = mix(color, 0x29140e, past * 21);
            }
            let size = if past > 4 || p.spread < 0.42 { 1 } else { 2 };
            on.rect(x, y, size, size, color);
        }
        let (x, y) = (self.light.0 as i32 - frame.x, self.light.1 as i32 - frame.y);
        on.glow(x, y, 36, 32, self.color, 62.0 * self.power());
    }
}

// ---- teleporters -------------------------------------------------------------------------------

const CYAN: u32 = 0x47faff;
const WHITE: u32 = 0xe4ffff;

/// What somebody looked like, so that they can come apart. The place is the corner of the picture.
#[derive(Clone)]
pub struct Pose {
    pub w: i32,
    pub pixels: Vec<u32>,
    pub left: i32,
    pub top: i32,
}

impl Pose {
    /// The pixels that are not empty, two by two: their number, colour and place in the level.
    fn dots(&self) -> impl Iterator<Item = (i64, u32, f32, f32)> + '_ {
        let (w, h) = (self.w, self.pixels.len() as i32 / self.w.max(1));
        (0..h).step_by(2).flat_map(move |y| (0..w).step_by(2).map(move |x| (x, y))).filter_map(move |(x, y)| {
            let i = (y * w + x) as usize;
            let p = self.pixels[i];
            (p != 0).then_some((i as i64, p & 0xffffff, (self.left + x) as f32, (self.top + y) as f32))
        })
    }

    /// The highest and the lowest row with anything in it, in the level.
    fn rows(&self) -> (f32, f32) {
        let row = |i: usize| (self.top + i as i32 / self.w.max(1)) as f32;
        let first = self.pixels.iter().position(|&p| p != 0).map_or(0.0, row);
        let last = self.pixels.iter().rposition(|&p| p != 0).map_or(0.0, row);
        (first, last + 1.0)
    }
}

/// Somebody leaves one teleporter or arrives at another.
pub struct Crossing {
    /// The middle of the light.
    x: i32,
    y: i32,
    pose: Pose,
    arrives: bool,
    age: i32,
}

/// How long it takes to go apart, and how long the light then needs to go out.
const HALF: i32 = 22;
const FADE: i32 = 48;

impl Crossing {
    pub fn new(x: i32, y: i32, pose: Pose, arrives: bool) -> Crossing {
        Crossing { x, y, pose, arrives, age: if arrives { HALF } else { 0 } }
    }

    pub fn update(&mut self) -> bool {
        self.age += 1;
        self.age < if self.arrives { 2 * HALF + FADE } else { HALF }
    }

    fn phase(&self) -> i32 {
        (HALF - (self.age - HALF).abs()).max(0)
    }

    fn power(&self) -> f32 {
        if self.age < HALF {
            self.age as f32 / HALF as f32
        } else {
            ((2 * HALF + FADE - self.age) as f32 / (HALF + FADE) as f32).max(0.0).powi(2)
        }
    }

    /// The figure can be seen above this row of the level. Once it is complete, there is none.
    pub fn scan(&self) -> Option<f32> {
        if self.age >= 2 * HALF {
            return None;
        }
        let (top, bottom) = self.pose.rows();
        Some((bottom - (self.phase() - 4) as f32 * (bottom - top) / 11.0).clamp(top, bottom + 8.0))
    }

    pub fn lamp(&self) -> Lamp {
        let tone = Tone(0.63, 1.95, 2.36);
        Lamp::new(self.x, self.y, 226, 180, tone).with(Bulb::Shot(CYAN)).dimmed(self.power())
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        let (x, y) = (self.x - frame.x, self.y - frame.y);
        if x < -240 || x > on.w + 240 || y < -200 || y > on.h + 200 {
            return;
        }
        on.glow(x, y, 107, 85, 0x28e8ff, 59.0 * self.power());
        if self.arrives {
            self.sparks(on, x, y);
        }
        if self.age >= 2 * HALF {
            return;
        }
        refract(on, x, y, self.phase());
        let (top, bottom) = self.pose.rows();
        let size = (bottom - top).max(1.0);
        let scan = bottom - (self.phase() - 4) as f32 * size / 11.0;
        let middle = self.pose.left + self.pose.w / 2 - frame.x;
        if scan >= top && scan <= bottom {
            on.glow(middle, scan as i32 - frame.y, 56, 10, CYAN, 162.0);
            on.glow(middle, scan as i32 - frame.y, 36, 3, WHITE, 235.0);
        }
        for (i, color, px, py) in self.pose.dots() {
            let age = (self.phase() - 4) as f32 - (bottom - py) * 11.0 / size;
            if age < 0.0 {
                continue;
            }
            let seed = noise(i);
            let t = age / (6.0 + seed * 6.0);
            if t >= 1.0 {
                continue;
            }
            let (sin, cos) = (i as f32 * 2.4 + 4.8 * t).sin_cos();
            let arc = 4.0 * t * (1.0 - t);
            let k = arc * (6.0 + seed * 33.0);
            let u = px + (self.x as f32 - px) * t * t + cos * k;
            let v = py + (self.y as f32 - py) * t * t + sin * 0.62 * k;
            let color = mix(mix(color, CYAN, (65.0 + t * 180.0) as i32), WHITE, (190.0 * (1.0 - arc)) as i32);
            let size = if seed < 0.65 { 1 } else { 2 };
            on.rect(u as i32 - frame.x, v as i32 - frame.y, size, size, color);
        }
        let flash = (self.phase() - 16).max(0) as f32;
        on.glow(x, y, 82, 9, WHITE, flash * 32.0);
        on.glow(x, y, 36, 39, CYAN, flash * 27.0);
    }

    /// A few pixels fly past as the figure comes together.
    fn sparks(&self, on: &mut Canvas, x: i32, y: i32) {
        let age = (self.age - HALF) as f32;
        for i in 0..34 {
            let seed = noise(i + self.x as i64 * 43);
            let t = age / (23.0 + seed * 26.0);
            if t >= 1.0 {
                continue;
            }
            let u = x + ((i as f32 * 2.4).cos() * (35.0 + seed * 58.0) * t * (2.0 - t)) as i32;
            let v = y + (t * (19.0 - (1.0 - t) * (95.0 + 190.0 * seed))) as i32;
            on.touch(u, v, CYAN, (235.0 * (1.0 - t)) as i32);
            if i % 3 == 0 {
                on.glow(u, v, 5, 4, CYAN, 88.0 * (1.0 - t));
            }
        }
    }
}

/// Pulls the room towards the light, then sends a wave outwards.
fn refract(on: &mut Canvas, x: i32, y: i32, phase: i32) {
    const RADIUS: i32 = 104;
    let strength = ((phase - 5) as f32 / 12.0).clamp(0.0, 1.0);
    let (left, right) = ((x - RADIUS).max(0), (x + RADIUS).min(on.w));
    if strength == 0.0 || left >= right {
        return;
    }
    for j in (y - RADIUS).max(0)..(y + RADIUS).min(on.h) {
        let row = &mut on.pixels[(j * on.w + left) as usize..(j * on.w + right) as usize];
        let old = row.to_vec();
        for (i, p) in row.iter_mut().enumerate() {
            let (dx, dy) = ((left + i as i32 - x) as f32, (j - y) as f32);
            let r = dx.hypot(dy) / RADIUS as f32;
            if r < 1.0 {
                let wave = 0.33 + 0.18 * (16.0 * r + phase as f32 * 0.6).sin();
                let shift = (dx * strength * (1.0 - r) * wave).round() as i32;
                *p = old[(i as i32 + shift).clamp(0, old.len() as i32 - 1) as usize];
            }
        }
    }
}

/// Puts the player back together at a station, or where the level starts.
pub struct Rebirth {
    pub x: i32,
    hand: (i32, i32),
    pose: Pose,
    age: i32,
}

/// The scan is done after this many ticks.
const RELEASE: i32 = 72;

impl Rebirth {
    /// `hand` is where the pixels come from.
    pub fn new(x: i32, hand: (i32, i32), pose: Pose) -> Rebirth {
        Rebirth { x, hand, pose, age: 0 }
    }

    pub fn update(&mut self) -> bool {
        self.age += 1;
        self.age < 90
    }

    fn power(&self) -> f32 {
        (self.age as f32 / 12.0).min((90 - self.age) as f32 / 30.0).clamp(0.0, 1.0)
    }

    /// The row up to which the figure is there already.
    pub fn scan(&self) -> f32 {
        let (top, bottom) = self.pose.rows();
        (bottom - (self.age - 14) as f32 * (bottom - top) / 48.0).clamp(top, bottom)
    }

    pub fn rebuilding(&self) -> bool {
        self.age < RELEASE
    }

    pub fn lamp(&self) -> Lamp {
        Lamp::new(self.x, self.scan() as i32, 142, 96, Tone(0.28, 1.3, 1.65)).dimmed(self.power())
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        const CYAN: u32 = 0x38e8ff;
        const WHITE: u32 = 0xdeffff;
        let power = self.power();
        if power <= 0.0 {
            return;
        }
        let (top, bottom) = self.pose.rows();
        let (x, line) = (self.x - frame.x, self.scan() as i32 - frame.y);
        on.glow(self.hand.0 - frame.x, self.hand.1 - frame.y, 26, 22, CYAN, power * 130.0);
        on.glow(x, bottom as i32 - frame.y, 64, 9, CYAN, power * 110.0);
        on.glow(x, line, 58, 16, CYAN, power * 83.0);
        let age = self.age as f32;
        let beam = ((age - 6.0) / 12.0).min((70.0 - age) / 10.0).clamp(0.0, 1.0);
        on.glow(x, line, 46, 3, WHITE, beam * 235.0);
        // Each dot arrives just as the scan reaches its row.
        for (i, _, px, py) in self.pose.dots() {
            let arrival = 14.0 + 48.0 * (bottom - py) / (bottom - top).max(1.0);
            if age < arrival - 20.0 || age > arrival + 5.0 {
                continue;
            }
            let seed = noise(i);
            let t = 1.0 - (arrival - age) / (12.0 + seed * 8.0);
            if t <= 0.0 {
                continue;
            }
            let (mut u, mut v) = (px, py);
            if t < 1.0 {
                let arc = 4.0 * t * (1.0 - t);
                let drift = if i % 4 == 0 { 1.0 } else { -1.0 } * (12.0 + seed * 37.0);
                u = self.hand.0 as f32 + (px - self.hand.0 as f32) * t + drift * arc;
                v = self.hand.1 as f32 + (py - self.hand.1 as f32) * t - seed * 40.0 * arc;
            }
            let color = mix(CYAN, WHITE, (180.0 * seed) as i32);
            let alpha = if t < 1.0 { t * 0.82 } else { 0.82 * (1.0 - (age - arrival) / 5.0) };
            let size = if seed < 0.5 || t >= 1.0 { 2 } else { 1 };
            for j in 0..size {
                for i in 0..size {
                    on.touch(u as i32 + i - frame.x, v as i32 + j - frame.y, color, (255.0 * alpha) as i32);
                }
            }
        }
    }
}

// ---- light that is always there ----------------------------------------------------------------

/// Motes that go up in spirals from the way out of a level to the machine above it. `age` is how long
/// somebody has been leaving.
pub fn exit_motes(on: &mut Canvas, x: i32, bottom: i32, height: i32, tick: i64, age: i32) {
    if x < -64 || x >= on.w + 64 || bottom < 0 || bottom >= on.h + 120 {
        return;
    }
    let fade = ((HALF + 15 - age) as f32 / 15.0).clamp(0.0, 1.0);
    if fade == 0.0 {
        return;
    }
    let tick = tick + (age * age / 12) as i64;
    for i in 0..32 {
        let period = 46 + (noise(i + 1) * 54.0) as i64;
        let clock = tick + i * 37;
        let t = (clock % period) as f32 / period as f32;
        let seed = i + 32 * (clock / period);
        let radius = (24.0 + 30.0 * noise(seed)) * (1.0 - 0.78 * t);
        let angle = i as f32 * 2.4 + t * 3.2;
        let u = x + (angle.cos() * radius) as i32;
        let v = bottom - 8 - (height as f32 * t + angle.sin() * radius * 0.09) as i32;
        if u < 0 || u >= on.w || v < 0 || v >= on.h {
            continue;
        }
        let strength = fade * (6.0 * t.min(1.0 - t)).min(1.0);
        let (color, size) = if i % 3 == 0 { (WHITE, 2) } else { (0x78caff, 1) };
        let length = size + age / 6;
        for j in 0..length {
            on.touch(u, v + j, color, (230.0 * strength * (length - j) as f32 / length as f32) as i32);
        }
        on.glow(u, v, 4, 5, 0x389aff, 93.0 * strength);
    }
}

/// A force field between two heights.
pub fn force_field(on: &mut Canvas, frame: &Frame, x: i32, top: i32, bottom: i32, tick: i64) {
    let (u, top, bottom) = (x - frame.x, top - frame.y, bottom - frame.y);
    if u < -40 || u >= on.w + 40 || top > on.h || bottom < 0 {
        return;
    }
    on.glow(u, (top + bottom) / 2, 27, bottom - top, 0x827eff, 102.0);
    arc(on, (u, top), (u, bottom), x as i64 + tick / 3 * 431, 13.0, [0x474569, 0x8b93bf, 0xd5e4ff]);
    on.glow(u, top, 18, 12, 0x728aff, 168.0);
    on.glow(u, bottom, 18, 12, 0x728aff, 168.0);
}

/// Four strands of lightning between two points, from the darkest colour to the brightest.
pub fn arc(on: &mut Canvas, from: (i32, i32), to: (i32, i32), seed: i64, spread: f32, colors: [u32; 3]) {
    let (dx, dy) = ((to.0 - from.0) as f32, (to.1 - from.1) as f32);
    let length = dx.hypot(dy);
    let steps = (length / 4.0).ceil().clamp(1.0, 400.0) as i32;
    let normal = (-dy / length.max(1.0), dx / length.max(1.0));
    let mut dice = Dice(seed);
    for strand in 0..4 {
        let mut last = from;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let stray = if i == steps { 0.0 } else { dice.roll() * spread - spread / 2.0 };
            let next = (
                (from.0 as f32 + dx * t + normal.0 * stray) as i32,
                (from.1 as f32 + dy * t + normal.1 * stray) as i32,
            );
            let (color, size) = match strand {
                3 => (colors[2], 1),
                2 => (colors[1], 2),
                _ => (colors[0], 2),
            };
            on.streak(last.0, last.1, next.0, next.1, color, size);
            last = next;
        }
    }
}

/// Bubbles that rise in a pool of lava and burst. They depend on nothing but the time.
pub fn lava_bubbles(on: &mut Canvas, x: i32, y: i32, side: i32, id: i64, tick: i64) {
    if x < -100 || x >= on.w + 100 || y < -30 || y >= on.h + 70 {
        return;
    }
    let mut dice = Dice(id * 7919);
    let period = 54 + (dice.roll() * 22.0) as i64;
    let clock = tick + (dice.roll() * period as f32) as i64;
    dice.0 += clock / period * 37;
    let age = (clock % period) as i32 - (dice.roll() * 7.0) as i32;
    if age < 0 {
        return;
    }
    let depth = 2 + (dice.roll() * 10.0) as i32;
    let x = x + side * (9 + (dice.roll() * 42.0) as i32 - depth);
    let y = y + depth;
    let rise = 10 + (dice.roll() * 7.0) as i32;
    let radius = 5 + (dice.roll() * 5.0) as i32;
    if age < rise {
        let r = 1 + radius * age / rise;
        on.glow(x, y, r * 3, r * 2, 0xff790d, 110.0);
        for i in -r..=r {
            let h = (((r * r - i * i) as f32).sqrt() * 0.8) as i32;
            let (size, color) = if i < 0 { (2, 0xffec84) } else { (1, 0xff9619) };
            on.rect(x + i, y - h, 1, h + 1, 0xd92804);
            on.rect(x + i, y - h, 1, size, color);
        }
        return;
    }
    let t = age - rise;
    if t < 12 {
        on.glow(x, y, radius * 2 + t, 6, 0xffb620, (216 - t * 18) as f32);
    }
    for _ in 0..2 + (dice.roll() * 4.0) as i32 {
        let speed = dice.roll() * 1.8 - 0.9;
        let flight = 16 + (dice.roll() * 20.0) as i32;
        if t >= flight {
            continue;
        }
        let u = x + (speed * (t + 3) as f32).round() as i32;
        let up = (0.15 * t as f32 + 0.65 * radius as f32 / flight as f32) * (flight - t) as f32;
        let v = y - up.round() as i32;
        let heat = 255 - t * 210 / flight;
        on.glow(u, v, 7, 7, 0xff5905, heat as f32 / 2.0);
        on.rect(u, v, 2, 2, mix(0xff3600, 0xfff699, heat));
    }
}

/// A picture that shines with its own light in a beam.
pub fn beam(on: &mut Canvas, sprite: &Arc<Sprite>, x: i32, y: i32, strength: u32) {
    sprite.each(on, x, y, |s, d| *d = add(*d, s, strength));
}
