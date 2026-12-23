//! Shots that shine and light the walls on their way. Follows `PlasmaBolt.cs`, `EnemyShot.cs`,
//! `SpecialShot.cs` and `ProjectileEffects.cs` of Disabuse. The scripts draw shots as lines and dots.

use super::beams::arc;
use super::lamps::{Bulb, Lamp};
use super::paint::{mix, noise, Tone};
use super::smoke::Puff;
use super::sparks::{Burst, Sort};
use super::walls::Space;
use super::Frame;
use crate::canvas::Canvas;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue {
    /// The player's laser.
    Red,
    Orange,
    Yellow,
    /// The plasma gun.
    Violet,
    Blue,
    /// Burning fuel.
    Fire,
}

impl Hue {
    /// The scripts know their shots by the colour of their lines.
    pub fn of(rgb: u32) -> Hue {
        let (r, g, b) = (rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255);
        if b > r + 24 {
            Hue::Blue
        } else if b > g + 24 && r > g + 24 {
            Hue::Violet
        } else if g * 5 > r * 4 {
            Hue::Yellow
        } else if g * 4 > r {
            Hue::Orange
        } else {
            Hue::Red
        }
    }

    fn flash_color(self) -> u32 {
        match self {
            Hue::Red => 0xff5030,
            Hue::Orange => 0xff6a30,
            Hue::Yellow => 0xffc850,
            Hue::Violet => 0xc868ff,
            Hue::Blue => 0x78b4ff,
            Hue::Fire => 0xff8a2c,
        }
    }

    fn tone(self) -> Tone {
        match self {
            Hue::Red => Tone(1.48, 0.20, 0.11),
            Hue::Orange => Tone(1.18, 0.27, 0.08),
            Hue::Yellow => Tone(1.1, 0.77, 0.16),
            Hue::Violet => Tone(0.95, 0.30, 1.35),
            Hue::Blue => Tone(0.40, 0.80, 1.45),
            Hue::Fire => Tone(1.35, 0.62, 0.14),
        }
    }
}

/// One shot of a laser, right now. The place is in pixels of the canvas.
#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    pub x: f32,
    pub y: f32,
    /// Where it goes, one pixel long.
    pub way: (f32, f32),
    pub hue: Hue,
}

/// Pools of light along a line, brighter at its head.
fn trail_of_light(on: &mut Canvas, head: (f32, f32), tail: (f32, f32), radius: i32, color: u32) {
    for (t, strength) in [(1.0, 44.0), (0.5, 68.0), (0.0, 94.0)] {
        let x = head.0 + (tail.0 - head.0) * t;
        let y = head.1 + (tail.1 - head.1) * t;
        on.glow(x as i32, y as i32, radius, radius, color, strength);
    }
}

impl Bolt {
    pub fn lamp(&self) -> Lamp {
        let (x, y) = (self.x as i32, self.y as i32);
        let (rx, ry, tone) = match self.hue {
            Hue::Red => (126, 116, self.hue.tone() * 1.31),
            _ => (92, 84, self.hue.tone()),
        };
        Lamp::new(x, y, rx, ry, tone).with(Bulb::Shot(self.hue.flash_color()))
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        let head = (self.x - frame.x as f32, self.y - frame.y as f32);
        let back = |d: f32| (head.0 - self.way.0 * d, head.1 - self.way.1 * d);
        let mut line = |from: (f32, f32), shift: i32, color: u32, size: i32| {
            let (x1, y1, x2, y2) = (from.0 as i32, from.1 as i32, head.0 as i32, head.1 as i32);
            on.streak(x1 - shift, y1 - shift, x2 - shift, y2 - shift, color, size);
        };
        if self.hue == Hue::Red {
            line(back(12.0), 1, 0xe7190a, 3);
            line(back(6.0), 0, 0xffd8ba, 2);
            on.rect(head.0 as i32 - 1, head.1 as i32 - 1, 4, 4, 0xffffff);
            trail_of_light(on, head, back(12.0), 14, 0xff2414);
        } else {
            let (glow, rim, core) = if self.hue == Hue::Yellow {
                (0xffbb19, 0xbc9008, 0xffffc8)
            } else {
                (0xff4920, 0xff1600, 0xff9140)
            };
            line(back(16.0), 1, rim, 3);
            line(back(16.0), 0, core, 1);
            on.rect(head.0 as i32 - 1, head.1 as i32 - 1, 3, 3, 0xffffec);
            trail_of_light(on, head, back(16.0), 12, glow);
        }
    }
}

/// Lightning from a gun to what it hits.
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub hue: Hue,
    /// From 1 down to 0, as it fades.
    pub power: f32,
    pub spread: f32,
}

impl Spark {
    pub fn lamps(&self, lamps: &mut Vec<Lamp>) {
        let (dx, dy) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let n = ((dx as f32).hypot(dy as f32) / 110.0).ceil().clamp(1.0, 6.0) as i32;
        for i in 0..=n {
            let (x, y) = (self.from.0 + dx * i / n, self.from.1 + dy * i / n);
            let lamp = Lamp::new(x, y, 112, 102, self.hue.tone() * 0.8);
            lamps.push(lamp.with(Bulb::Shot(self.hue.flash_color())).dimmed(self.power));
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, tick: i64) {
        let from = (self.from.0 - frame.x, self.from.1 - frame.y);
        let to = (self.to.0 - frame.x, self.to.1 - frame.y);
        let colors = match self.hue {
            Hue::Violet => [0x5a1f78, 0xb04ce0, 0xffdcff],
            _ => [0x27407e, 0x6ea8ff, 0xf2fbff],
        };
        let power = (self.power * 255.0) as i32;
        let colors = colors.map(|c| mix(0x0b111b, c, power));
        let seed = self.from.0 as i64 * 31 + tick / 2 * 977;
        arc(on, from, to, seed, self.spread, colors);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let n = ((dx as f32).hypot(dy as f32) / 18.0).ceil().clamp(1.0, 60.0) as i32;
        for i in 0..=n {
            let (x, y) = (from.0 + dx * i / n, from.1 + dy * i / n);
            on.glow(x, y, 15, 13, self.hue.flash_color(), 70.0 * self.power);
        }
        on.glow(to.0, to.1, 22, 20, self.hue.flash_color(), 150.0 * self.power);
    }
}

/// The light at the end of a gun.
#[derive(Clone, Copy, Debug)]
pub struct Flash {
    pub x: i32,
    pub y: i32,
    pub tick: i64,
    pub hue: Hue,
}

const FLASH: i64 = 5;

impl Flash {
    pub fn expired(&self, tick: i64) -> bool {
        tick - self.tick >= FLASH
    }

    pub fn lamp(&self, tick: i64) -> Option<Lamp> {
        let age = tick - self.tick;
        (0..FLASH).contains(&age).then(|| {
            let lamp = Lamp::new(self.x, self.y, 100, 94, self.hue.tone());
            lamp.with(Bulb::Shot(self.hue.flash_color())).dimmed(1.0 - age as f32 / FLASH as f32)
        })
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, tick: i64) {
        let age = tick - self.tick;
        if (0..FLASH).contains(&age) {
            let strength = (186 - age * 37) as f32;
            on.glow(self.x - frame.x, self.y - frame.y, 30, 21, self.hue.flash_color(), strength);
        }
    }
}

/// A shot has hit something hard.
pub fn impact(space: &Space, x: i32, y: i32, tick: i64, small: bool, bursts: &mut Vec<Burst>, smoke: &mut Vec<Puff>) {
    let normal = space.normal(x, y);
    bursts.push(Burst::new(x, y, tick, normal, if small { Sort::Few } else { Sort::Hot }));
    let seed = tick * 5 + x as i64 * 397 + y as i64;
    let n = |k: i64| noise(seed + k);
    if !small && n(9) > 0.65 {
        return;
    }
    let size = if small { 0.8 } else { 1.0 };
    smoke.push(Puff {
        x: x as f32 + 4.0 * normal.0,
        y: y as f32 + 4.0 * normal.1,
        tick,
        life: if small { 52 } else { 76 } + (42.0 * n(0)) as i64,
        drift: 12.0 * normal.0 + 32.0 * n(1) - 16.0,
        scale: size * (1.10 + 0.65 * n(2)),
        opacity: 0.60 + 0.35 * n(3),
        soot: 0.18 + 0.52 * n(4),
    });
}

/// The smoke behind a rocket. `dx` is its speed.
pub fn exhaust(x: f32, y: f32, tick: i64, dx: f32) -> Puff {
    let seed = tick * 397 + x as i64;
    let n = |k: i64| noise(seed + k);
    Puff {
        x,
        y,
        tick,
        life: 42 + (16.0 * n(0)) as i64,
        drift: -dx + 10.0 * n(1) - 5.0,
        scale: 0.69 + 0.32 * n(2),
        opacity: 0.45 + 0.18 * n(3),
        soot: 0.20 + 0.53 * n(4),
    }
}

/// The flame of a rocket that flies this way.
pub fn rocket_flame(on: &mut Canvas, x: i32, y: i32, way: (f32, f32)) {
    let at = |d: f32| (x - (way.0 * d) as i32, y - (way.1 * d) as i32);
    let (near, far) = (at(10.0), at(22.0));
    on.streak(near.0 - 1, near.1 - 1, far.0 - 1, far.1 - 1, 0xff9921, 3);
    on.glow(near.0, near.1, 24, 16, 0xff6a12, 170.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_tell_their_shots_apart() {
        // The colours in `fire_object`, as far as the palette has them.
        assert_eq!(Hue::of(0xff0000), Hue::Red);
        assert_eq!(Hue::of(0xff8040), Hue::Orange);
        assert_eq!(Hue::of(0xffffc8), Hue::Yellow);
        assert_eq!(Hue::of(0xd76bd7), Hue::Violet);
        assert_eq!(Hue::of(0x939bc3), Hue::Blue);
    }
}
