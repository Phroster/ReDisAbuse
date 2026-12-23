//! Blood on the wall and on the floor. Follows `WallBlood.cs` and `BloodPool.cs` of Disabuse.

use super::lighting::Lighting;
use super::paint::{add_light, mix, noise, shine, Tone};
use super::walls::{Space, Walls};
use super::{Frame, INSET};
use crate::canvas::Canvas;

/// More than this many drops are never visible at once.
const PLENTY: usize = 6000;

struct Drop {
    x: i32,
    y: i32,
    start: i64,
    radius: i32,
    run: i32,
    color: u32,
}

/// Drops stick to the wall at the back, run down and get darker.
#[derive(Default)]
pub struct WallBlood(Vec<Drop>);

impl WallBlood {
    pub fn spray(&mut self, walls: &Walls, x: i32, y: i32, tick: i64, direction: f32, fatal: bool) {
        let mut seed = tick * 397 ^ x as i64 * 7919 ^ y as i64;
        let mut n = || {
            seed += 1;
            noise(seed - 1)
        };
        for _ in 0..if fatal { 26 } else { 13 } {
            let scatter = n();
            let dx = (direction * 21.0 + (n() - 0.5) * (24.0 + 68.0 * scatter)) as i32;
            let dy = ((n() - 0.73) * (22.0 + 50.0 * scatter)) as i32;
            if walls.solid(x + dx, y + dy) {
                continue;
            }
            let radius = if scatter > 0.5 { 1 } else { 2 + (n() * 2.0) as i32 };
            let run = if radius < 3 || n() < 0.48 { 0 } else { 5 + (n() * 21.0) as i32 };
            let color = mix(0x63070d, 0xc4130b, (n() * 255.0) as i32);
            let start = tick + 1 + ((dx.abs() + dy.abs()) / 9) as i64;
            self.0.push(Drop { x: x + dx, y: y + dy, start, radius, run, color });
        }
        if self.0.len() > PLENTY {
            self.0.drain(..PLENTY / 4);
        }
    }

    /// Call this before the light, so that passing shots light the drops.
    pub fn draw(&self, on: &mut Canvas, frame: &Frame, walls: &Walls, tick: i64) {
        // Nothing sticks to a window.
        let wall = |x, y| !walls.solid(x, y) && !walls.glass(x, y);
        for d in &self.0 {
            let (age, x, y, r) = (tick - d.start, d.x - frame.x, d.y - frame.y, d.radius);
            if age < 0 || x < -r || x >= on.w + r || y < -r - d.run || y >= on.h + r {
                continue;
            }
            let length = (d.run as i64).min(age / 5) as i32;
            let color = mix(d.color, 0x690b11, (age / 2).min(255) as i32);
            for v in -r..=r + length {
                if v > 0 && !wall(d.x, d.y + v) {
                    break;
                }
                let half = if v <= r {
                    ((r * r - v * v) as f32).sqrt() as i32
                } else {
                    (v >= r + length - 1) as i32
                };
                for u in -half..=half {
                    let edge = u.abs() == half;
                    if edge && v <= r && noise((d.x + u + 397 * (d.y + v)) as i64) < 0.42 {
                        continue;
                    }
                    if wall(d.x + u, d.y + v) {
                        on.touch(x + u, y + v, color, if edge { 152 } else { 216 });
                    }
                }
            }
        }
    }
}

/// How long blood stays wet.
const WET: i64 = 15 * 60;

struct Cell {
    x: i32,
    y: i32,
    arrival: i64,
    color: u32,
    gloss: f32,
}

/// Seeps over the floor below a body. Each cell of two by two pixels fills once.
pub struct Pool {
    x: i32,
    floor: i32,
    start: i64,
    radius: i32,
    last: i64,
    cells: Vec<Cell>,
}

impl Pool {
    pub fn new(space: &Space, x: i32, floor: i32, start: i64, large: bool) -> Pool {
        let radius = if large { 94 } else { 68 };
        let mut pool = Pool { x, floor, start, radius, last: 0, cells: Vec::new() };
        let seed = (x * 397 + floor) as i64;
        let n = |k: i32| noise(seed + k as i64);
        let phase = n(0) * std::f32::consts::TAU;
        // Follow the floor to both sides, up to a wall or an edge.
        for side in [-1, 1] {
            let mut y = floor;
            let mut u: i32 = if side < 0 { -2 } else { 0 };
            while u.abs() < radius {
                let next = space.walls.floor_below(x + u, y - 2);
                if next > y + 2 || space.walls.solid(x + u, next - 1) {
                    break;
                }
                y = next;
                let column = u + radius;
                let at = u as f32;
                let centre = 6.5 + 1.8 * (phase + at * 0.11).sin() + 1.5 * (n(column / 8 + 400) - 0.5);
                let width = 5.1 + (phase + at * 0.22).sin() + n(column / 6) * 1.5;
                for v in (0..14).step_by(2) {
                    let index = column * 17 + v;
                    let dx = at / if large { 84.0 } else { 60.0 };
                    let dy = (v as f32 + 1.0 - centre) / width;
                    let edge = dx * dx + dy * dy + 0.23 * (n(index) - 0.5);
                    if edge > 1.0 && n(index + 1) > 0.08 {
                        continue;
                    }
                    // A few drops land early. The rest seeps out slowly.
                    let arrival = if edge > 1.0 {
                        15 + (n(index + 2) * 24.0) as i64
                    } else {
                        18 + (edge.max(0.0) * if large { 160.0 } else { 260.0 } + 14.0 * n(index + 2)) as i64
                    };
                    pool.last = pool.last.max(arrival);
                    let shade = n(column / 4 + 71 * v) * 0.5 + 0.35 * dy.abs();
                    let color = mix(0x25050c, 0x8c101c, (shade * 255.0) as i32);
                    let grain = n(index + 3);
                    pool.cells.push(Cell { x: x + u, y: y + v, arrival, color, gloss: 8.0 + 82.0 * grain * grain });
                }
                u += 2 * side;
            }
        }
        pool
    }

    pub fn near(&self, x: i32, y: i32) -> bool {
        (self.x - x).abs() < 60 && (self.floor - y).abs() < 12
    }

    /// Whether a boot here gets wet.
    pub fn wets(&self, x: i32, y: i32, tick: i64) -> bool {
        let age = tick - self.start;
        if (self.x - x).abs() > self.radius + 8 || (self.floor - y).abs() > self.radius || age >= self.last + WET {
            return false;
        }
        self.cells.iter().any(|c| {
            (c.x - x).abs() <= 8 && (c.y - y).abs() <= 2 && age > c.arrival && age < c.arrival + WET
        })
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, light: &Lighting, space: &Space, tick: i64) {
        let (age, r) = (tick - self.start, self.radius);
        let (u, v) = (self.x - frame.x, self.floor - frame.y);
        if age < 0 || u < -r || u > on.w + r || v < -r || v > on.h + r {
            return;
        }
        let wet = age < self.last + WET;
        let mut mirror = vec![Tone::BLACK; 2 * r as usize];
        if wet {
            light.floor_shine(&mut mirror, frame, space, self.x - r, self.floor);
        }
        for c in self.cells.iter().filter(|c| c.arrival < age) {
            let elapsed = age - c.arrival;
            let alpha = elapsed.min(13) as i32 * 17;
            let mut color = shine(c.color, Tone::gray(0.63) + light.light_at(c.x, c.y - INSET) * 0.54, 0.0);
            if wet && elapsed < WET {
                let gloss = c.gloss * (1.0 - elapsed as f32 / WET as f32);
                color = add_light(color, mirror[(c.x - self.x + r) as usize] * gloss);
            }
            let (x, y) = (c.x - frame.x, c.y - frame.y);
            for v in y..y + 2 {
                for u in x..x + 2 {
                    on.touch(u, v, color, alpha);
                }
            }
        }
    }
}
