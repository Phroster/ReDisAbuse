//! Lamps, and how far their light gets. Follows `LightSource.cs` and `MapLight.cs` of Disabuse.
//! All places are in pixels of the canvas, which are half as large as the original's.

use std::collections::HashMap;
use std::sync::Arc;

use super::paint::{noise, Tone};
use super::walls::{Blocks, Walls};
use crate::light::Light;
use crate::stage::SCALE;

/// The distance between two points where the light is known.
pub const STEP: i32 = 4;

/// How far light gets into the first wall that it meets.
const BEVEL: f32 = 23.0;

/// How a lamp's light gets weaker with the distance.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fall {
    /// Evenly, to nothing at the edge of its ellipse.
    Soft,
    /// Like the original's lamps, some of which shine to one side only.
    Lamp { kind: u8, xshift: u8, yshift: u8, inner: i32, outer: i32 },
}

/// Where a lamp is and what it can reach without walls.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Reach {
    pub x: i32,
    pub y: i32,
    pub rx: i32,
    pub ry: i32,
    pub fall: Fall,
}

impl Reach {
    pub fn soft(x: i32, y: i32, rx: i32, ry: i32) -> Reach {
        Reach { x, y, rx: rx.max(1), ry: ry.max(1), fall: Fall::Soft }
    }

    /// The strength of the light this far from the lamp, without walls.
    #[inline]
    fn strength(&self, dx: i32, dy: i32) -> f32 {
        match self.fall {
            Fall::Soft => {
                let (u, v) = (dx as f32 / self.rx as f32, dy as f32 / self.ry as f32);
                let rest = 1.0 - u * u - v * v;
                if rest > 0.0 { rest * rest } else { 0.0 }
            }
            Fall::Lamp { kind, xshift, yshift, inner, outer } => {
                // Lamps with a direction are a little soft at their back.
                let beside = match kind {
                    3 | 5 | 8 => -dx,
                    4 | 6 | 7 => dx,
                    _ => 0,
                };
                let behind = match kind {
                    2 | 7 | 8 => -dy,
                    1 | 5 | 6 => dy,
                    _ => 0,
                };
                let edge = (1.0 - beside.max(behind) as f32 / 32.0).clamp(0.0, 1.0);
                let (x, y) = (dx.abs() << xshift, dy.abs() << yshift);
                let distance = x.max(y) + x.min(y) / 2;
                edge * (outer - distance).max(0) as f32 / (outer - inner).max(1) as f32
            }
        }
    }

    /// Follows a ray from a place above the lamp until it meets a wall. The face of that wall is
    /// bright.
    #[inline]
    fn visible(&self, walls: &Walls, dx: i32, dy: i32, above: i32) -> f32 {
        let distance = dx.abs().max((dy + above).abs());
        if distance <= 3 {
            return 1.0;
        }
        let way = ((dx << 12) / distance, ((dy + above) << 12) / distance);
        let (mut x, mut y) = ((self.x << 12) + 2048, ((self.y - above) << 12) + 2048);
        let mut t = 3;
        while t < distance {
            x += 3 * way.0;
            y += 3 * way.1;
            if walls.solid(x >> 12, y >> 12) {
                return (1.0 - (distance - t) as f32 / BEVEL).max(0.0);
            }
            t += 3;
        }
        1.0
    }

    /// The strength of the light at this place.
    #[inline]
    fn trace(&self, walls: &Walls, x: i32, y: i32, heights: i32) -> f32 {
        let (dx, dy) = (x - self.x, y - self.y);
        let strength = self.strength(dx, dy);
        if strength <= 0.0 {
            return 0.0;
        }
        let sum: f32 = (0..heights).map(|i| self.visible(walls, dx, dy, 2 * i)).sum();
        strength * sum / heights as f32
    }

    /// The box that the light can reach: left, top, right and bottom.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let (mut left, mut up, mut right, mut down) = (self.rx, self.ry, self.rx, self.ry);
        if let Fall::Lamp { kind, .. } = self.fall {
            match kind {
                3 | 5 | 8 => left = left.min(32),
                4 | 6 | 7 => right = right.min(32),
                _ => {}
            }
            match kind {
                2 | 7 | 8 => up = up.min(32),
                1 | 5 | 6 => down = down.min(32),
                _ => {}
            }
        }
        (self.x - left, self.y - up, self.x + right, self.y + down)
    }

    fn bake(&self, walls: &Walls) -> Baked {
        let (x1, y1, x2, y2) = self.bounds();
        let (left, top) = (x1.div_euclid(STEP), y1.div_euclid(STEP));
        let (columns, rows) = (x2.div_euclid(STEP) - left + 2, y2.div_euclid(STEP) - top + 2);
        // A lamp on the floor would cut a hard line across every shaft. Give it some height.
        let mut heights = 1;
        if walls.solid(self.x, self.y + 1) && !walls.solid(self.x, self.y) {
            while heights <= 8 && !walls.solid(self.x, self.y - heights * 2) {
                heights += 1;
            }
        }
        let mut strength = Vec::with_capacity((columns * rows) as usize);
        for j in 0..rows {
            for i in 0..columns {
                let (x, y) = ((left + i) * STEP, (top + j) * STEP);
                let n = if heights > 1 && y > self.y && !walls.solid(x, y) { heights } else { 1 };
                strength.push(self.trace(walls, x, y, n));
            }
        }
        Baked { left, top, columns, rows, strength }
    }
}

/// The light of a lamp that does not move, worked out once.
pub struct Baked {
    left: i32,
    top: i32,
    columns: i32,
    rows: i32,
    strength: Vec<f32>,
}

impl Baked {
    #[inline]
    fn at(&self, i: i32, j: i32) -> f32 {
        let (i, j) = (i - self.left, j - self.top);
        if i >= 0 && j >= 0 && i < self.columns && j < self.rows {
            self.strength[(j * self.columns + i) as usize]
        } else {
            0.0
        }
    }
}

/// What can be seen of the lamp itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bulb {
    None,
    /// Green paint at the foot of a wall. In an alarm it turns red, from 0 to 1.
    Strip(f32),
    /// A red lens in a wall.
    Lens,
    /// The screen of a station where the game can be saved, and the button below it.
    Screen,
    Button,
    /// A red warning light that shines in this direction.
    Beacon((f32, f32)),
    /// A shot or a spark of this colour.
    Shot(u32),
}

#[derive(Clone)]
pub struct Lamp {
    pub reach: Reach,
    pub tone: Tone,
    pub bulb: Bulb,
    /// How bright the bulb is right now, from 0 to 1.
    pub power: f32,
    /// Light without a visible source throws no shadows of figures.
    pub fill: bool,
    baked: Option<Arc<Baked>>,
}

impl Lamp {
    pub fn new(x: i32, y: i32, rx: i32, ry: i32, tone: Tone) -> Lamp {
        Lamp { reach: Reach::soft(x, y, rx, ry), tone, bulb: Bulb::None, power: 1.0, fill: false, baked: None }
    }

    pub fn fill(reach: Reach, tone: Tone) -> Lamp {
        Lamp { reach, tone, bulb: Bulb::None, power: 1.0, fill: true, baked: None }
    }

    pub fn with(self, bulb: Bulb) -> Lamp {
        Lamp { bulb, ..self }
    }

    pub fn shaped(mut self, fall: Fall) -> Lamp {
        self.reach.fall = fall;
        self
    }

    pub fn dimmed(self, power: f32) -> Lamp {
        Lamp { tone: self.tone * power, power: self.power * power, ..self }
    }

    /// Turns the paint at the foot of a wall red, from 0 to 1, and gives it this power.
    pub fn warned(self, how: f32, power: f32) -> Lamp {
        let tone = self.tone.lerp(Tone(1.85, 0.056, 0.025) * power, how);
        Lamp { tone, power: self.power + (power - self.power) * how, bulb: Bulb::Strip(how), ..self }
    }

    /// Remembers where the light goes. Only for lamps that stay where they are.
    pub fn baked(mut self, bakery: &mut Bakery, walls: &Walls) -> Lamp {
        self.baked = Some(bakery.get(walls, self.reach));
        self
    }

    /// The light at a place whose coordinates are multiples of `STEP`.
    #[inline]
    pub fn at(&self, walls: &Walls, x: i32, y: i32) -> f32 {
        let light = match &self.baked {
            Some(b) => b.at(x / STEP, y / STEP),
            None => self.reach.trace(walls, x, y, 1),
        };
        match self.bulb {
            Bulb::Beacon(way) if light > 0.0 => light * self.beam(way, x, y),
            _ => light,
        }
    }

    /// How much of a beacon's light goes to this place. A little of it goes everywhere.
    fn beam(&self, way: (f32, f32), x: i32, y: i32) -> f32 {
        let (dx, dy) = ((x - self.reach.x) as f32, (y - self.reach.y) as f32);
        let (along, across) = (dx * way.0 + dy * way.1, dx * way.1 - dy * way.0);
        let width = 12.0 + along.max(0.0) * 0.48;
        let cone = (1.0 - across * across / (width * width)).max(0.0);
        let near = (1.0 - (dx * dx + dy * dy) / 3600.0).max(0.0);
        0.06 + 0.55 * near + cone * cone * (1.0 + along / 18.0).clamp(0.0, 1.0)
    }

    /// The light at any place.
    pub fn anywhere(&self, walls: &Walls, blocks: &Blocks, x: i32, y: i32) -> f32 {
        let light = match &self.baked {
            Some(b) => {
                let (i, j) = (x.div_euclid(STEP), y.div_euclid(STEP));
                let (u, v) = (x.rem_euclid(STEP) as f32 / STEP as f32, y.rem_euclid(STEP) as f32 / STEP as f32);
                let row = |j| b.at(i, j) * (1.0 - u) + b.at(i + 1, j) * u;
                row(j) * (1.0 - v) + row(j + 1) * v
            }
            None => self.reach.trace(walls, x, y, 1),
        };
        let light = match self.bulb {
            Bulb::Beacon(way) if light > 0.0 => light * self.beam(way, x, y),
            _ => light,
        };
        if light > 0.0 { light * blocks.lets_through(self.reach.x, self.reach.y, x, y) } else { 0.0 }
    }

    /// Lets the button of a station pulse, and one in ten of the green strips fail now and then.
    pub fn at_tick(self, tick: i64) -> Lamp {
        match self.bulb {
            Bulb::Button => {
                let pulse = 0.55 + 0.45 * (std::f32::consts::TAU * (tick % 90) as f32 / 90.0).cos();
                self.dimmed(pulse)
            }
            Bulb::Strip(_) => {
                let seed = self.reach.x as i64 + self.reach.y as i64 * 8192 + 8433;
                if noise(seed) >= 0.1 {
                    return self;
                }
                let period = 275 + (noise(seed + 1) * 210.0) as i64;
                let age = (tick + (noise(seed + 303) * period as f32) as i64) % period;
                let t = age as f32;
                // A short dip, half a recovery, then a longer one.
                let power = match age {
                    0..=2 => 1.0 - t * 0.29,
                    3..=6 => 0.13,
                    7..=10 => 0.13 + (t - 7.0) * 0.17,
                    11..=13 => 0.81 - (t - 11.0) * 0.24,
                    14..=21 => 0.09,
                    22..=33 => 0.09 + (t - 22.0) * (0.91 / 12.0),
                    _ => return self,
                };
                self.dimmed(power)
            }
            _ => self,
        }
    }
}

/// Keeps the light of all lamps that do not move.
#[derive(Default)]
pub struct Bakery {
    baked: HashMap<Reach, (Arc<Baked>, u32)>,
    clock: u32,
}

/// More lamps than any level has, so that only the places of things that move are forgotten.
const PLENTY: usize = 800;

impl Bakery {
    pub fn get(&mut self, walls: &Walls, reach: Reach) -> Arc<Baked> {
        self.clock = self.clock.wrapping_add(1);
        if self.baked.len() > PLENTY {
            // Throws the older half away.
            let mut used: Vec<u32> = self.baked.values().map(|(_, used)| *used).collect();
            used.sort_unstable();
            let old = used[used.len() / 2];
            self.baked.retain(|_, (_, used)| *used > old);
        }
        let entry = self.baked.entry(reach).or_insert_with(|| (Arc::new(reach.bake(walls)), 0));
        entry.1 = self.clock;
        entry.0.clone()
    }

    /// Forgets everything, because the walls are no longer the same.
    pub fn clear(&mut self) {
        self.baked.clear();
    }

    /// Works on many lamps at the same time, so that a new level does not stutter.
    pub fn prepare(&mut self, walls: &Walls, mut all: Vec<Reach>) {
        all.retain(|r| !self.baked.contains_key(r));
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        let size = all.len().div_ceil(threads).max(1);
        let done: Vec<(Reach, Baked)> = std::thread::scope(|s| {
            let work: Vec<_> = all
                .chunks(size)
                .map(|part| s.spawn(move || part.iter().map(|r| (*r, r.bake(walls))).collect::<Vec<_>>()))
                .collect();
            work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
        });
        let clock = self.clock;
        self.baked.extend(done.into_iter().map(|(r, b)| (r, (Arc::new(b), clock))));
    }
}

/// Moves a lamp out of the wall that it is set into, to the side where it can be seen.
pub fn exposed(walls: &Walls, x: i32, y: i32) -> (i32, i32) {
    if !walls.solid(x, y) {
        return (x, y);
    }
    (1..=32)
        .flat_map(|i| [(x, y - i), (x, y + i), (x - i, y), (x + i, y)])
        .find(|&(x, y)| !walls.solid(x, y))
        .unwrap_or((x, y))
}

/// What one of the original's lamps reaches, or nothing if it gives no light.
pub fn reach_of(walls: &Walls, l: &Light) -> Option<Reach> {
    if l.outer <= l.inner || l.kind > 8 {
        return None;
    }
    let (xshift, yshift) = (l.xshift.clamp(0, 8) as u8, l.yshift.clamp(0, 8) as u8);
    let (inner, outer) = (l.inner * SCALE, l.outer * SCALE);
    let (x, y) = exposed(walls, l.x * SCALE, l.y * SCALE);
    let fall = Fall::Lamp { kind: l.kind as u8, xshift, yshift, inner, outer };
    Some(Reach { x, y, rx: (outer >> xshift).max(1), ry: (outer >> yshift).max(1), fall })
}

/// The original only stores how bright a lamp is. Those that shine all around get a cooler colour.
pub fn tone_of(l: &Light) -> Tone {
    if l.kind == 0 { Tone(0.31, 0.55, 0.83) } else { Tone(0.48, 0.54, 0.62) }
}
