//! Fire that rolls around corners. Follows `FloorFire.cs` and `MovingFire.cs` of Disabuse, and
//! `FireField.cs` of DTC.Core, which came with this note:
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

use super::lamps::{Bulb, Lamp};
use super::lighting::Lighting;
use super::paint::{mix, noise, shine, Dice, Tone};
use super::walls::Space;
use super::Frame;
use crate::canvas::Canvas;

/// Speed to the right and down in cells for each step, heat and smoke.
type Gas = [f32; 4];

#[inline]
fn lerp(a: &Gas, b: &Gas, t: f32) -> Gas {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A small simulation of burning gas. The outermost cells are open.
struct Field {
    w: usize,
    h: usize,
    flow: Vec<Gas>,
    next: Vec<Gas>,
    /// What can still burn. It stays where it is.
    fuel: Vec<f32>,
    pressure: Vec<f32>,
    work: Vec<f32>,
    solid: Vec<bool>,
    seed: i64,
    tick: i64,
}

impl Field {
    fn new(w: usize, h: usize, seed: i64) -> Field {
        let n = w * h;
        Field {
            w,
            h,
            flow: vec![[0.0; 4]; n],
            next: vec![[0.0; 4]; n],
            fuel: vec![0.0; n],
            pressure: vec![0.0; n],
            work: vec![0.0; n],
            solid: vec![false; n],
            seed,
            tick: 0,
        }
    }

    fn clear(&mut self) {
        self.flow.fill([0.0; 4]);
        self.next.fill([0.0; 4]);
        self.pressure.fill(0.0);
        self.fuel.fill(0.0);
        self.tick = 0;
    }

    /// Lights some fuel and pushes hot gas away from the middle.
    fn ignite(&mut self, x: f32, y: f32, radius: f32, strength: f32) {
        if radius <= 0.0 || strength <= 0.0 {
            return;
        }
        let right = ((x + radius) as i32).min(self.w as i32 - 2);
        let bottom = ((y + radius) as i32).min(self.h as i32 - 2);
        for j in ((y - radius) as i32).max(1)..=bottom {
            for i in ((x - radius) as i32).max(1)..=right {
                let k = j as usize * self.w + i as usize;
                let (dx, dy) = ((i as f32 - x) / radius, (j as f32 - y) / radius);
                let falloff = 1.0 - dx * dx - dy * dy;
                if self.solid[k] || falloff <= 0.0 {
                    continue;
                }
                let n = noise(self.seed + k as i64 + self.tick * 7919);
                let amount = strength * falloff * (0.25 + 1.2 * n);
                self.fuel[k] = (self.fuel[k] + amount * n * 1.5).min(1.3);
                let cell = &mut self.flow[k];
                cell[0] += (3.4 * dx + 2.0 * n - 1.0) * amount;
                cell[1] += (3.4 * dy - 0.26) * amount;
                cell[2] = (cell[2] + amount * 1.55).min(1.75);
                cell[3] = (cell[3] + amount * 0.77).min(1.0);
            }
        }
    }

    fn step(&mut self, wind: f32) {
        let (w, h) = (self.w, self.h);
        for j in 1..h - 1 {
            for k in j * w + 1..(j + 1) * w - 1 {
                if self.solid[k] {
                    continue;
                }
                let before = self.flow[k];
                // Look back by one cell at most, so that gas cannot get through a thin wall.
                let (dx, dy) = (-before[0].clamp(-1.0, 1.0), -before[1].clamp(-1.0, 1.0));
                let p = k - (dx < 0.0) as usize - if dy < 0.0 { w } else { 0 };
                let (u, v) = (if dx < 0.0 { dx + 1.0 } else { dx }, if dy < 0.0 { dy + 1.0 } else { dy });
                let a = lerp(&self.flow[p], &self.flow[p + 1], u);
                let b = lerp(&self.flow[p + w], &self.flow[p + w + 1], u);
                let mut cell = lerp(&a, &b, v);
                let burn = self.fuel[k].min(0.027);
                self.fuel[k] -= burn;
                cell[2] = (cell[2] * 0.927 - 0.006 + burn * 2.6).clamp(0.0, 2.0);
                cell[3] = (cell[3] * 0.989 - 0.001 + burn * 1.2 + cell[2] * 0.024).clamp(0.0, 1.4);
                cell[0] += (wind - cell[0]) * 0.045;
                cell[1] = cell[1] * 0.94 - 0.049 * cell[2] - 0.009 * cell[3];
                self.next[k] = cell;
            }
        }

        // Bring back the small eddies that get lost between the cells.
        let next = &mut self.next;
        for j in 1..h - 1 {
            for k in j * w + 1..(j + 1) * w - 1 {
                self.work[k] = 0.5 * (next[k + 1][1] - next[k - 1][1] - next[k + w][0] + next[k - w][0]);
            }
        }
        for j in 1..h - 1 {
            for k in j * w + 1..(j + 1) * w - 1 {
                if self.solid[k] {
                    continue;
                }
                let dx = self.work[k + 1].abs() - self.work[k - 1].abs();
                let dy = self.work[k + w].abs() - self.work[k - w].abs();
                let force = 0.45 * self.work[k] / (dx * dx + dy * dy + 0.0001).sqrt();
                next[k][0] += dy * force;
                next[k][1] -= dx * force;
            }
        }
        self.project();
        std::mem::swap(&mut self.flow, &mut self.next);
        self.tick += 1;
    }

    /// Lets the gas flow around things instead of through them.
    fn project(&mut self) {
        let (w, h) = (self.w, self.h);
        let (next, p, work, solid) = (&mut self.next, &mut self.pressure, &mut self.work, &self.solid);
        for j in 1..h - 1 {
            for k in j * w + 1..(j + 1) * w - 1 {
                work[k] = 0.5 * (next[k + 1][0] - next[k - 1][0] + next[k + w][1] - next[k - w][1]);
            }
        }
        for _ in 0..3 {
            for j in 1..h - 1 {
                for k in j * w + 1..(j + 1) * w - 1 {
                    if !solid[k] {
                        p[k] = 0.25 * (p[k - 1] + p[k + 1] + p[k - w] + p[k + w] - work[k]);
                    }
                }
            }
        }
        for j in 1..h - 1 {
            for k in j * w + 1..(j + 1) * w - 1 {
                if solid[k] {
                    continue;
                }
                let cell = &mut next[k];
                cell[0] = (cell[0] - 0.5 * (p[k + 1] - p[k - 1])).clamp(-1.0, 1.0);
                cell[1] = (cell[1] - 0.5 * (p[k + w] - p[k - w])).clamp(-1.0, 1.0);
                let beside = if cell[0] > 0.0 { k + 1 } else { k - 1 };
                let below = if cell[1] > 0.0 { k + w } else { k - w };
                if cell[0] != 0.0 && solid[beside] {
                    cell[0] = 0.0;
                }
                if cell[1] != 0.0 && solid[below] {
                    cell[1] = 0.0;
                }
            }
        }
    }
}

/// The size of a cell of the gas, in pixels.
const CELL: i32 = 4;
const LIFE: i32 = 158;

/// From soot over red and orange to yellow.
fn color(heat: f32, smoke: f32) -> u32 {
    let between = |a, b, from: f32, k: f32| mix(a, b, ((heat - from) * k) as i32);
    if heat < 0.18 {
        between(mix(0x756b64, 0x18151a, (smoke * 221.0) as i32), 0x721908, 0.0, 1416.0)
    } else if heat < 0.44 {
        between(0x721908, 0xe33406, 0.18, 980.0)
    } else if heat < 0.83 {
        between(0xe33406, 0xff9916, 0.44, 653.0)
    } else {
        between(0xff9916, 0xffed84, 0.83, 410.0)
    }
}

/// The same for what burns white and blue.
fn cold_color(heat: f32, smoke: f32) -> u32 {
    let between = |a, b, from: f32, k: f32| mix(a, b, ((heat - from) * k) as i32);
    if heat < 0.18 {
        between(mix(0x7a8494, 0x161a22, (smoke * 221.0) as i32), 0x153a78, 0.0, 1416.0)
    } else if heat < 0.44 {
        between(0x153a78, 0x3d8bf0, 0.18, 980.0)
    } else if heat < 0.83 {
        between(0x3d8bf0, 0xb4e2ff, 0.44, 653.0)
    } else {
        between(0xb4e2ff, 0xffffff, 0.83, 410.0)
    }
}

/// The fire of one explosion, or of a few close to each other.
pub struct Fire {
    left: i32,
    top: i32,
    field: Field,
    opacity: Vec<f32>,
    age: i32,
    cold: bool,
}

impl Fire {
    /// Makes room for a fire between two places.
    pub fn new(space: &Space, (x1, y1): (i32, i32), (x2, y2): (i32, i32), cold: bool) -> Fire {
        let (left, top) = (x1 - 72, y1 - 140);
        let (w, h) = ((x2 + 72 - left) / CELL, (y2 + 100 - top) / CELL);
        let mut field = Field::new(w as usize, h as usize, x1 as i64 * 31 + y1 as i64);
        let mut opacity = vec![0.0; (w * h) as usize];
        for j in 1..h - 1 {
            for i in 1..w - 1 {
                let (x, y) = (left + i * CELL, top + j * CELL);
                // Smoke also rolls over the front of walls, but not far.
                let mut shown = 1.0;
                if space.walls.solid(x, y) {
                    let dx = 0.max(x1 - x).max(x - x2) as f32 / 44.0;
                    let dy = ((y1 - y) as f32 / 104.0).max((y - y2) as f32 / 64.0).max(0.0);
                    let t = (1.0 - dx * dx - dy * dy).max(0.0);
                    shown = t * t * (3.0 - 2.0 * t);
                }
                let k = (j * w + i) as usize;
                opacity[k] = shown;
                field.solid[k] = shown == 0.0 || space.blocks.covers(x, y);
            }
        }
        Fire { left, top, field, opacity, age: LIFE, cold }
    }

    pub fn active(&self) -> bool {
        self.age < LIFE
    }

    /// Whether another explosion here can feed this fire.
    pub fn takes(&self, x: i32, y: i32, cold: bool) -> bool {
        let (right, bottom) = (self.left + self.field.w as i32 * CELL, self.top + self.field.h as i32 * CELL);
        self.active()
            && self.cold == cold
            && x >= self.left + 36
            && x < right - 36
            && y >= self.top + 70
            && y < bottom - 36
    }

    /// `radius` is in cells.
    pub fn ignite(&mut self, x: i32, y: i32, radius: f32, strength: f32) {
        self.age = 0;
        let place = |v: i32, from: i32| (v - from) as f32 / CELL as f32;
        self.field.ignite(place(x, self.left), place(y, self.top), radius, strength);
    }

    /// Sets a whole box on fire, from many points.
    pub fn ignite_box(&mut self, (x1, y1, x2, y2): (i32, i32, i32, i32)) {
        let mut dice = Dice((x1 * 11 + y1) as i64);
        let (w, h) = (x2 - x1, y2 - y1);
        let count = if w * h > 3000 { 7 } else { 3 };
        for i in 0..count {
            let across = (i as f32 + dice.roll()) / count as f32;
            let down = dice.roll();
            let (x, y) = (x1 + (across * w as f32) as i32, y1 + (down * h as f32) as i32);
            let radius = 4.0 + dice.roll() * 4.0;
            self.ignite(x, y, radius, 0.56 + dice.roll() * 0.46);
        }
    }

    pub fn update(&mut self) {
        if self.active() {
            self.field.step(-0.065);
            self.age += 1;
            if self.age == LIFE {
                self.field.clear();
            }
        }
    }

    /// One moving lamp for each strip, where the flames are hottest.
    pub fn lamps(&self, lamps: &mut Vec<Lamp>) {
        if self.age > 80 {
            return;
        }
        const STRIP: usize = 18;
        let f = &self.field;
        for start in (1..f.w - 1).step_by(STRIP) {
            let (mut power, mut x, mut y) = (0.0, 0.0, 0.0);
            for j in (1..f.h - 1).step_by(2) {
                for i in (start..(start + STRIP).min(f.w - 1)).step_by(2) {
                    let heat = f.flow[j * f.w + i][2];
                    power += heat;
                    x += i as f32 * heat;
                    y += j as f32 * heat;
                }
            }
            if power < 0.3 {
                continue;
            }
            let tone = if self.cold { Tone(0.42, 0.86, 1.7) } else { Tone(1.8, 0.68, 0.16) };
            let place = |v: f32, from: i32| from + (v * CELL as f32 / power) as i32;
            let lamp = Lamp::new(place(x, self.left), place(y, self.top), 148, 132, tone);
            lamps.push(lamp.with(Bulb::Shot(0xff9125)).dimmed((power / 30.0).min(1.35)));
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, light: &Lighting) {
        let f = &self.field;
        let (left, top) = (self.left - frame.x, self.top - frame.y);
        let (w, h) = (f.w as i32, f.h as i32);
        if !self.active() || left >= on.w || left + w * CELL <= 0 || top >= on.h || top + h * CELL <= 0 {
            return;
        }
        let fade = ((LIFE - self.age) as f32 / 28.0).min(1.0);
        if self.age < 80 {
            self.shimmer(on, left, top);
        }
        let rows = (-top / CELL).max(0)..(h - 1).min((on.h - top) / CELL + 1);
        let columns = (-left / CELL).max(0)..(w - 1).min((on.w - left) / CELL + 1);
        for j in rows {
            for i in columns.clone() {
                let (x, y) = (left + i * CELL, top + j * CELL);
                let k = (j * w + i) as usize;
                let corners = [k, k + 1, k + f.w, k + f.w + 1].map(|k| (f.flow[k][2], f.flow[k][3]));
                if corners.iter().map(|c| c.0 + c.1).sum::<f32>() < 0.024 {
                    continue;
                }
                let [a, b, c, d] = corners;
                let opacity = fade * self.opacity[k];
                // The same doubled pixels as the art has.
                for v in (0..CELL).step_by(2) {
                    for u in (0..CELL).step_by(2) {
                        let (s, t) = (u as f32 / CELL as f32, v as f32 / CELL as f32);
                        let between = |a: f32, b: f32, c: f32, d: f32| {
                            let (top, bottom) = (a + (b - a) * s, c + (d - c) * s);
                            top + (bottom - top) * t
                        };
                        let heat = between(a.0, b.0, c.0, d.0);
                        let smoke = between(a.1, b.1, c.1, d.1);
                        let flame = ((heat - 0.12) * 2.7).clamp(0.0, 1.0);
                        let alpha = (opacity * (186.0 * smoke.min(1.0)).max(flame * 240.0)) as i32;
                        if alpha < 2 {
                            continue;
                        }
                        let mut rgb = if self.cold { cold_color(heat, smoke) } else { color(heat, smoke) };
                        // Cooling smoke takes on the colour of lamps near it.
                        if heat < 0.18 {
                            let near = light.light_at(frame.x + x + u, frame.y + y + v);
                            let red = (near.0 - near.1.max(near.2)).clamp(0.0, 1.0);
                            let tint = shine(rgb, Tone(1.55, 0.26, 0.19), 0.0);
                            rgb = mix(rgb, tint, (red * (1.0 - heat / 0.18) * 255.0) as i32);
                        }
                        for py in y + v..y + v + 2 {
                            for px in x + u..x + u + 2 {
                                on.touch(px, py, rgb, alpha);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Hot air bends what is behind it.
    fn shimmer(&self, on: &mut Canvas, left: i32, top: i32) {
        let f = &self.field;
        let w = on.w as usize;
        for j in 0..f.h as i32 - 7 {
            let y = top + j * CELL;
            let wave = (j as f32 * 0.74 + self.age as f32 * 0.42).sin() * 2.8;
            if y < 0 || y + CELL > on.h || wave.abs() < 0.5 {
                continue;
            }
            for v in 0..CELL {
                let line = &mut on.pixels[(y + v) as usize * w..][..w];
                // Read the old pixels, so that none gets smeared over several columns.
                let old = line.to_vec();
                for i in 1..f.w as i32 - 1 {
                    let x = left + i * CELL;
                    if x < 3 || x + CELL + 3 > on.w {
                        continue;
                    }
                    let heat = f.flow[(j + 6) as usize * f.w + i as usize][2];
                    let shift = (wave * heat.min(1.0)).round() as i32;
                    if shift != 0 {
                        let from = (x + shift) as usize;
                        line[x as usize..(x + CELL) as usize].copy_from_slice(&old[from..from + CELL as usize]);
                    }
                }
            }
        }
    }
}

const CENTRE: i32 = 16;
const BASE: i32 = 24;

/// A small fire around something that flies or burns.
pub struct Torch(Field);

impl Torch {
    pub fn new(seed: i64) -> Torch {
        Torch(Field::new(2 * CENTRE as usize + 1, BASE as usize + 15, seed))
    }

    /// Something burning flies in this direction.
    pub fn travel(&mut self, dx: f32, dy: f32) {
        let length = dx.hypot(dy).max(0.01);
        let (dx, dy) = (dx / length, dy / length);
        let (x, y) = (CENTRE as f32, BASE as f32);
        self.0.step(-dx);
        self.0.ignite(x - 6.0 * dx, y - 6.0 * dy, 3.4, 0.4);
        self.0.ignite(x, y, 5.1, 0.95);
    }

    /// Three small flames on somebody's back.
    pub fn flicker(&mut self, tick: i64) {
        self.0.step(0.0);
        for i in -1..=1 {
            let phase = tick as f32 * 0.37 + i as f32 * 2.1;
            let x = (CENTRE + i * 6) as f32 + phase.sin() * 2.0;
            let y = (BASE - 3) as f32 + (phase * 0.61).cos() * 5.0;
            self.0.ignite(x, y, 3.2, 0.35 + (phase * 0.73).sin() * 0.17);
        }
    }

    pub fn draw(&self, on: &mut Canvas, x: i32, y: i32, strength: f32, flying: bool) {
        if x < -32 || x >= on.w + 32 || y < -28 || y >= on.h + 48 {
            return;
        }
        on.glow(x, y, 30, 24, 0xff7813, 75.0 * strength);
        let f = &self.0;
        for j in 1..f.h as i32 - 1 {
            for i in 1..f.w as i32 - 1 {
                let gas = &f.flow[(j * f.w as i32 + i) as usize];
                let (heat, smoke) = (gas[2], gas[3]);
                if heat < 0.12 {
                    continue;
                }
                let (dx, dy) = (i - CENTRE, j - BASE);
                let (u, v) = ((dx * dx) as f32, (dy * dy) as f32);
                // A tight white core in flight. On somebody's back, the flames climb up.
                let far = if flying { (u + v) / 96.0 } else { u / 225.0 + v / if dy < 0 { 529.0 } else { 144.0 } };
                let fade = ((1.0 - far) * 1.6).clamp(0.0, 1.0);
                let alpha = (strength * fade * ((heat - 0.12) * 430.0).min(255.0)) as i32;
                if alpha < 2 {
                    continue;
                }
                let mut rgb = color((heat * 0.66).max(0.13), smoke);
                if flying && far < 0.12 {
                    rgb = mix(rgb, 0xfff9ce, (238.0 * (1.0 - far / 0.12)) as i32);
                }
                for py in y + 2 * dy..y + 2 * dy + 2 {
                    for px in x + 2 * dx..x + 2 * dx + 2 {
                        on.touch(px, py, rgb, alpha);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_rises_and_goes_out() {
        let mut f = Field::new(40, 60, 7);
        f.ignite(20.0, 45.0, 6.0, 1.0);
        let centre = |f: &Field| {
            let (mut sum, mut y) = (0.0, 0.0);
            for (k, gas) in f.flow.iter().enumerate() {
                sum += gas[2];
                y += gas[2] * (k / f.w) as f32;
            }
            (sum, y / sum)
        };
        let (heat, start) = centre(&f);
        assert!(heat > 10.0);
        (0..20).for_each(|_| f.step(0.0));
        assert!(centre(&f).1 < start, "{:?}", centre(&f));
        (0..300).for_each(|_| f.step(0.0));
        assert!(centre(&f).0 < 0.5 || centre(&f).0.is_nan());
    }
}
