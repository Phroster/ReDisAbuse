//! Sparks that fly off, skip once and cool down where they land. Follows `SparkBurst.cs` of
//! Disabuse.

use super::lamps::{Bulb, Lamp};
use super::paint::{mix, noise, Tone};
use super::walls::Space;
use super::Frame;
use crate::canvas::Canvas;

const COUNT: i64 = 20;
const LIFETIME: f32 = 36.0;
const SLOWEST: f32 = 0.6;
const GRAVITY: f32 = 0.18;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    /// Hot metal.
    Hot,
    /// A few of them.
    Few,
    /// Mostly blood.
    Blood,
    /// Blue ones, from broken equipment.
    Electric,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rate: f32,
    cooling: f32,
    bounced: bool,
}

pub struct Burst {
    sort: Sort,
    x: i32,
    y: i32,
    tick: i64,
    sparks: Vec<Spark>,
}

impl Burst {
    /// `normal` points away from the surface that was hit. Without one, sparks fly everywhere.
    pub fn new(x: i32, y: i32, tick: i64, normal: (f32, f32), sort: Sort) -> Burst {
        let count = if matches!(sort, Sort::Electric | Sort::Few) { 4 } else { COUNT };
        let seed = tick * COUNT + x as i64 * 397 + y as i64;
        let sparks = (0..count)
            .map(|i| {
                let n = |k: i64| noise(seed + k * COUNT + i);
                let mut rate = SLOWEST + 0.8 * n(0);
                let (vx, vy);
                if sort == Sort::Electric {
                    (vx, vy) = ((n(1) - 0.5) * 4.5, -1.9 + 2.4 * n(2));
                    rate = 1.0 + rate * 0.6;
                } else if normal == (0.0, 0.0) {
                    let speed = 1.0 + 3.0 * noise(i);
                    let angle = i as f32 * 5.0;
                    (vx, vy) = (angle.cos() * speed, angle.sin() * speed - 1.5);
                } else {
                    let away = 1.3 + 2.6 * n(1);
                    let across = 6.4 * (n(2) - 0.5);
                    // A little lift for hits on the side.
                    let lift = normal.0.abs();
                    (vx, vy) = (normal.0 * away - normal.1 * across, normal.1 * away + normal.0 * across - lift);
                }
                if sort == Sort::Few {
                    rate += 0.9;
                }
                Spark { x: x as f32 + 0.5, y: y as f32 + 0.5, vx, vy, rate, cooling: 0.0, bounced: false }
            })
            .collect();
        Burst { sort, x, y, tick, sparks }
    }

    /// Whether it is another one for the same explosion.
    pub fn close_to(&self, x: i32, y: i32, tick: i64) -> bool {
        (self.x - x).abs() < 40 && (self.y - y).abs() < 40 && tick - self.tick < 8
    }

    pub fn expired(&self) -> bool {
        self.sparks.iter().all(|s| s.cooling >= LIFETIME)
    }

    pub fn update(&mut self, space: &Space) {
        for s in &mut self.sparks {
            s.cooling += s.rate;
            if s.cooling >= LIFETIME {
                continue;
            }
            if space.blocks.covers(s.x as i32, s.y as i32) {
                // A door or a platform has moved over this spark.
                s.cooling = LIFETIME;
                continue;
            }
            if (s.vx, s.vy) == (0.0, 0.0) {
                continue;
            }
            let (dx, dy) = (s.vx, s.vy + GRAVITY / 2.0);
            s.vy += GRAVITY;
            let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
            let (x, y) = (s.x, s.y);
            for step in 1..=steps as i32 {
                let t = step as f32 / steps;
                let next = (x + dx * t, y + dy * t);
                if !space.solid(next.0 as i32, next.1 as i32) {
                    (s.x, s.y) = next;
                    continue;
                }
                // One small skip, then it cools in place.
                let n = if s.bounced { (0.0, 0.0) } else { space.normal(s.x as i32, s.y as i32) };
                let into = s.vx * n.0 + s.vy * n.1;
                (s.vx, s.vy) = if n.1 < -0.4 && into < 0.0 {
                    ((s.vx - 2.0 * into * n.0) * 0.32, (s.vy - 2.0 * into * n.1) * 0.32)
                } else {
                    (0.0, 0.0)
                };
                s.bounced = true;
                break;
            }
        }
    }

    /// The flash at the start.
    pub fn lamp(&self, tick: i64) -> Option<Lamp> {
        let age = (tick - self.tick) as f32;
        let (time, rx, ry, tone) = match self.sort {
            Sort::Hot => (13.0, 112, 100, Tone(1.55, 0.74, 0.32)),
            Sort::Few => (6.0, 60, 46, Tone(1.55, 0.74, 0.32) * 0.56),
            Sort::Electric => (6.0, 54, 48, Tone(0.25, 0.65, 1.2)),
            Sort::Blood => return None,
        };
        let power = 1.0 - age / time;
        (age >= 0.0 && power > 0.0)
            .then(|| Lamp::new(self.x, self.y, rx, ry, tone).with(Bulb::Shot(0xff9a3c)).dimmed(power))
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        for (i, s) in self.sparks.iter().enumerate() {
            let age = s.cooling;
            if age >= LIFETIME {
                continue;
            }
            let (x, y) = (s.x as i32 - frame.x, s.y as i32 - frame.y);
            if x < -12 || y < -12 || x > on.w + 12 || y > on.h + 12 {
                continue;
            }
            let alpha = (((LIFETIME - age) * 255.0 / 8.0) as i32).min(255);
            let color = match self.sort {
                Sort::Electric => {
                    on.glow(x, y, 7, 6, 0x409fff, 80.0 - 3.0 * age);
                    mix(0xf4ffff, 0x529aff, (age * 255.0 / LIFETIME) as i32)
                }
                Sort::Blood if i % 5 != 0 => mix(0xff392c, 0x650c19, (age * 11.0) as i32),
                sort => {
                    if sort == Sort::Few {
                        on.glow(x, y, 6, 5, 0xff8315, 100.0 - 4.0 * age);
                    } else {
                        on.glow(x, y, 10, 9, 0xff8315, 185.0 - 6.5 * age);
                    }
                    color_at(age)
                }
            };
            for v in y..y + 2 {
                for u in x..x + 3 {
                    on.touch(u, v, color, alpha);
                }
            }
        }
    }
}

/// Hot metal on its way from white to gray.
pub fn color_at(age: f32) -> u32 {
    const HOT: u32 = 0xffffef;
    const YELLOW: u32 = 0xffdf48;
    const EMBER: u32 = 0xff711e;
    const ASH: u32 = 0x817773;
    let between = |a, b, from: f32, time: f32| mix(a, b, ((age - from) * 255.0 / time) as i32);
    match age {
        a if a < 6.0 => HOT,
        a if a < 12.0 => between(HOT, YELLOW, 6.0, 6.0),
        a if a < 18.0 => between(YELLOW, EMBER, 12.0, 6.0),
        a if a < 28.0 => between(EMBER, ASH, 18.0, 10.0),
        _ => ASH,
    }
}
