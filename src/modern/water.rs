//! Puddles that mirror the lamps and everybody who walks through them, and the tracks of wet boots.
//! Follows `WetPatch.cs`, `WetFloor.cs` and `BootTracks.cs` of Disabuse.

use std::collections::{HashMap, VecDeque};

use super::actor::Actor;
use super::lighting::Lighting;
use super::paint::{add_light, mix, noise, shine, Dice, Tone};
use super::steam::Vent;
use super::walls::{Space, Walls, TILE};
use super::{Frame, INSET};
use crate::canvas::Canvas;

/// How many rows of the floor can be wet.
const DEPTH: i32 = 12;

pub struct Patch {
    left: i32,
    floor: i32,
    w: i32,
    ceiling: i32,
    /// The time between two drops from the ceiling, and how long one falls.
    period: i64,
    fall: i64,
    wet: Vec<u8>,
    gloss: Vec<u8>,
}

/// Where Disabuse has them in its first level: the middle, the row of tiles above the floor and half
/// of the width.
const FIRST_LEVEL: [(i32, i32, i32); 15] = [
    (758, 5, 52),
    (202, 25, 61),
    (864, 25, 49),
    (1476, 25, 56),
    (2198, 28, 54),
    (3890, 38, 43),
    (2408, 43, 57),
    (1423, 56, 49),
    (1612, 74, 46),
    (1432, 83, 55),
    (1764, 97, 48),
    (2792, 97, 64),
    (3896, 97, 47),
    (3672, 110, 56),
    (4252, 110, 65),
];

impl Patch {
    fn new(walls: &Walls, centre: i32, floor: i32, radius: i32) -> Patch {
        let (left, w) = (centre - radius, 2 * radius);
        let mut ceiling = floor - 1;
        while ceiling > 0 && !walls.solid(centre, ceiling - 1) {
            ceiling -= 1;
        }
        let mut patch = Patch {
            left,
            floor,
            w,
            ceiling,
            period: 98 + (noise(centre as i64) * 75.0) as i64,
            fall: (((floor + INSET - ceiling) as f32 / 0.16).sqrt()).ceil() as i64,
            wet: vec![0; (w * DEPTH) as usize],
            gloss: vec![0; (w * DEPTH) as usize],
        };
        for u in 0..w {
            let x = (left + u) as f32;
            let offset = (u - radius) as f32 / radius as f32;
            let middle = 5.5 + (x * 0.11).sin() + 0.7 * (x * 0.27).sin();
            let extent = 5.0 * (1.0 - offset * offset) + (x * 0.18).cos() + 0.6 * (x * 0.49).sin();
            for v in 0..DEPTH {
                let i = (v * w + u) as usize;
                let grain = noise(((left + u) / 2 + 7919 * v) as i64);
                let edge = extent - (v as f32 - middle).abs() + 1.6 * (grain - 0.5);
                let edge = edge.min(u.min(w - 1 - u) as f32 * 0.45 - 0.7);
                patch.wet[i] = (255.0 * (edge + 0.5).clamp(0.0, 1.0)) as u8;
                patch.gloss[i] = (45.0 + 153.0 * grain + if edge < 1.0 { 50.0 } else { 0.0 }) as u8;
            }
        }
        patch
    }

    pub fn contains(&self, x: i32, floor: i32) -> bool {
        let u = x - self.left;
        floor == self.floor && u >= 0 && u < self.w && self.wet[(INSET * self.w + u) as usize] > 0
    }

    /// Mirrors a figure that is already on the canvas. Only the bottom of it fits into the puddle.
    pub fn reflect(&self, on: &mut Canvas, frame: &Frame, a: &Actor) {
        let s = &a.stance;
        // Two rows of the figure become one of the water. As it rises, its feet come closer.
        let lift = self.floor - s.y;
        let outside = s.x + a.w - a.centre <= self.left || s.x - a.centre >= self.left + self.w;
        if outside || lift < 0 || lift >= (DEPTH - s.inset) * 2 {
            return;
        }
        let strength = if s.alpha < 255 { 0.55 * s.alpha as f32 / 255.0 } else { 1.0 };
        let (left, top) = (self.left - frame.x, self.floor - frame.y);
        let feet = s.y + s.inset - frame.y;
        for v in s.inset..DEPTH {
            let (row, height) = (top + v, (v - s.inset) * 2 - lift);
            let source = feet - 1 - height;
            if height < 0 || row < 0 || row >= on.h || source < 0 || source >= on.h {
                continue;
            }
            let shift = if v - s.inset < 2 { 0 } else { (noise((self.left + v) as i64) * 3.0) as i32 - 1 };
            let fade = 1.0 - 0.45 * (v - s.inset) as f32 / (DEPTH - s.inset) as f32;
            for u in (-left).max(0)..self.w.min(on.w - left) {
                let i = (v * self.w + u) as usize;
                let (column, sx) = (left + u + shift, self.left + u + shift - s.x + a.centre);
                if self.wet[i] == 0 || column < 0 || column >= on.w || sx < 0 || sx >= a.w {
                    continue;
                }
                let at = (a.feet - 1 - height) * a.w + sx;
                if at < 0 || a.pixels[at as usize] == 0 {
                    continue;
                }
                let alpha = self.wet[i] as f32 * (0.48 + self.gloss[i] as f32 * 0.0007) * fade * strength;
                let mirrored = on.pixels[(source * on.w + column) as usize];
                on.touch(left + u, row, mirrored, alpha as i32);
            }
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, light: &Lighting, space: &Space, tick: i64) {
        let (left, top) = (self.left - frame.x, self.floor - frame.y);
        if left >= on.w || left + self.w <= 0 || top + DEPTH <= 0 {
            return;
        }
        let age = (tick + self.left as i64) % self.period - self.fall - 18;
        let x = self.left + self.w / 2;
        let drip = (33..360).contains(&(self.floor - self.ceiling)) && !space.blocks.covers(x, self.floor - 1);
        if drip && age < 0 && self.ceiling - frame.y < on.h {
            // The drop hangs from the ceiling until it gets too heavy.
            let fall = (age + self.fall).max(0);
            let y = self.ceiling + (0.16 * (fall * fall) as f32) as i32;
            if !space.blocks.covers(x, y) {
                let tail = (fall / 5).min(6) as i32;
                let opacity = ((age + self.fall + 18) * 11).min(190) as i32;
                for i in -tail..=1 {
                    for j in 0..2 {
                        let alpha = if i < 0 { opacity / 3 } else { opacity } >> j;
                        on.touch(x - frame.x + j, y - frame.y + i, 0x78878b, alpha);
                    }
                }
            }
        }
        if top >= on.h {
            return;
        }

        // Put the light of each lamp near it on one strip, then break it up over the floor.
        let mut mirror = vec![Tone::BLACK; self.w as usize];
        light.floor_shine(&mut mirror, frame, space, self.left, self.floor);
        for v in (-top).max(0)..DEPTH.min(on.h - top) {
            let shift = (noise((self.left + v) as i64) * 9.0) as i32 - 4;
            for u in (-left).max(0)..self.w.min(on.w - left) {
                let i = (v * self.w + u) as usize;
                if self.wet[i] == 0 {
                    continue;
                }
                let p = &mut on.pixels[((top + v) * on.w + left + u) as usize];
                let glint = mirror[(u + shift).clamp(0, self.w - 1) as usize] * self.gloss[i] as f32;
                *p = mix(*p, add_light(mix(*p, 0, 115), glint), self.wet[i] as i32);
            }
        }
        if drip && (0..26).contains(&age) {
            self.ripple(on, left, top, age as i32);
        }
    }

    /// Bends what the puddle shows, in a ring around the drop.
    fn ripple(&self, on: &mut Canvas, left: i32, top: i32, age: i32) {
        let columns = (-left).max(0)..self.w.min(on.w - left);
        let rows = (-top).max(0)..DEPTH.min(on.h - top);
        // Read the old pixels, so that the two sides of the wave do not mix.
        let mut water = vec![0; (self.w * DEPTH) as usize];
        for v in rows.clone() {
            for u in columns.clone() {
                water[(v * self.w + u) as usize] = on.pixels[((top + v) * on.w + left + u) as usize];
            }
        }
        for v in rows.clone() {
            for u in columns.clone() {
                let (dx, dy) = (u - self.w / 2, (v - INSET) * 5);
                let distance = ((dx * dx + dy * dy) as f32).sqrt();
                let phase = (distance - age as f32 * 0.88) / 4.0;
                if phase.abs() >= 1.0 {
                    continue;
                }
                // The front and the back of the wave bend it in opposite directions.
                let side = phase.signum() as i32;
                let sx = (u + 3 * dx.signum() * side).clamp(columns.start, columns.end - 1);
                let sy = (v + dy.signum() * side).clamp(rows.start, rows.end - 1);
                let (i, from) = ((v * self.w + u) as usize, (sy * self.w + sx) as usize);
                let strength = (phase * std::f32::consts::PI).sin().abs() * (1.0 - age as f32 / 26.0);
                let alpha = self.wet[i].min(self.wet[from]) as f32 * strength;
                on.pixels[((top + v) * on.w + left + u) as usize] = mix(water[i], water[from], alpha as i32);
            }
        }
    }
}

/// Finds the places for puddles in a level.
pub fn place(walls: &Walls, vents: &[Vent], first: bool) -> Vec<Patch> {
    let free = |x: i32, floor: i32, radius: i32| {
        !vents.iter().any(|v| (v.y - INSET - floor).abs() < 12 && (v.x - x).abs() < radius + 15)
    };
    if first {
        let floors = FIRST_LEVEL.map(|(x, row, radius)| (x, walls.floor_below(x, row * TILE.1), radius));
        // Only where the level is the one that Disabuse has.
        let same = floors.iter().zip(FIRST_LEVEL).all(|(f, (_, row, _))| f.1 - row * TILE.1 <= 2 * TILE.1);
        if same {
            let places = floors.into_iter().filter(|&(x, floor, radius)| free(x, floor, radius));
            return places.map(|(x, floor, radius)| Patch::new(walls, x, floor, radius)).collect();
        }
    }

    // In all other levels, let the dice find long flat floors.
    let mut patches = Vec::new();
    for j in 2..walls.h / TILE.1 {
        let mut i = 0;
        while i < walls.w / TILE.0 {
            let (start, top) = (i, j * TILE.1);
            // A floor of whole tiles with room for somebody above it.
            let flat = |i: i32| {
                [4, 30, 56].iter().all(|&d| {
                    let x = i * TILE.0 + d;
                    walls.solid(x, top) && (1..=60).step_by(10).all(|h| !walls.solid(x, top - h))
                })
            };
            while i < walls.w / TILE.0 && flat(i) {
                i += 1;
            }
            let length = (i - start) * TILE.0;
            i += 1;
            let mut dice = Dice((start * 977 + j * 7919) as i64);
            if length < 180 || dice.roll() > 0.10 + length as f32 / 4000.0 {
                continue;
            }
            let radius = dice.pick(43, 66);
            let x = start * TILE.0 + radius + 8 + dice.pick(0, length - 2 * radius - 15);
            if free(x, top, radius) {
                patches.push(Patch::new(walls, x, top, radius));
            }
        }
    }
    patches
}

const STEPS: i32 = 5;
const DRY: i64 = 10 * 60;

struct Mark {
    x: i32,
    y: i32,
    alpha: i32,
    tick: i64,
    glint: bool,
}

/// Boots leave marks that get fainter with each step. Water dries, blood stays.
#[derive(Default)]
pub struct Tracks {
    blood: HashMap<(i32, i32), i32>,
    water: VecDeque<Mark>,
    left: i32,
    wet_until: i64,
}

/// Follows slopes without going over an edge or up a wall.
fn surface(walls: &Walls, x: i32, feet: i32) -> Option<i32> {
    if walls.solid(x, feet - 12) {
        return None;
    }
    (feet - 11..=feet + 12).find(|&y| walls.solid(x, y))
}

impl Tracks {
    pub fn update(&mut self, tick: i64) {
        while self.water.front().is_some_and(|m| tick - m.tick >= DRY) {
            self.water.pop_front();
        }
        if self.wet_until > 0 && tick >= self.wet_until {
            (self.left, self.wet_until) = (0, 0);
        }
    }

    /// A boot comes down. `in_blood` tells whether there is fresh blood.
    pub fn step(
        &mut self,
        walls: &Walls,
        patches: &[Patch],
        (x, feet): (i32, i32),
        side: i32,
        tick: i64,
        in_blood: impl Fn(i32, i32) -> bool,
    ) {
        let Some(floor) = surface(walls, x, feet) else { return };
        let in_water = |x, y| patches.iter().any(|p| p.contains(x, y));
        if in_blood(x, floor + INSET) {
            (self.left, self.wet_until) = (STEPS, 0);
            return;
        }
        if in_water(x, floor) {
            (self.left, self.wet_until) = (STEPS, tick + DRY);
            return;
        }
        if self.left == 0 {
            return;
        }
        let strength = 50 * self.left;
        self.left -= 1;
        let seed = (x * 397 + floor) as i64 + tick;
        for u in -9..9 {
            let x = x + u * side;
            let Some(y) = surface(walls, x, floor) else { continue };
            if in_water(x, y) {
                continue;
            }
            // Break up the ends and leave a stronger mark under the boot.
            let grain = noise(seed + (u as i64 + 9) / 2);
            let edge = ((9.5 - (u as f32 + 0.5).abs()) / 3.0).min(1.0);
            let mut alpha = (strength as f32 * edge * (0.55 + 0.45 * grain)) as i32;
            if u == -3 || u == -2 {
                alpha /= 3;
            }
            self.mark(x, y + INSET, alpha, tick, grain > 0.8 || u == 3 || u == 4);
            if grain > 0.25 {
                self.mark(x, y + INSET + 1, alpha * 4 / 5, tick, false);
            }
        }
    }

    fn mark(&mut self, x: i32, y: i32, alpha: i32, tick: i64, glint: bool) {
        if self.wet_until > 0 {
            self.water.push_back(Mark { x, y, alpha, tick, glint });
        } else {
            let old = self.blood.entry((x, y)).or_insert(0);
            *old = alpha.max(*old);
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, light: &Lighting, tick: i64) {
        let shows = |x: i32, y: i32| frame.sees((x, y, x, y));
        for m in self.water.iter().filter(|m| shows(m.x, m.y)) {
            let alpha = m.alpha as i64 * (DRY - (tick - m.tick)) / DRY;
            let color = if m.glint {
                shine(0x718698, Tone::gray(0.35) + light.light_at(m.x, m.y - INSET), 0.0)
            } else {
                0x020911
            };
            on.touch(m.x - frame.x, m.y - frame.y, color, alpha as i32);
        }
        for (&(x, y), &alpha) in self.blood.iter().filter(|(p, _)| shows(p.0, p.1)) {
            let color = shine(0x77101a, Tone::gray(0.72) + light.light_at(x, y - INSET) * 0.54, 0.0);
            on.touch(x - frame.x, y - frame.y, color, alpha);
        }
    }
}
