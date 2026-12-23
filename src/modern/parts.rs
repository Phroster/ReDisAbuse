//! Metal that comes off guns and robots: it spins, bounces, breaks and comes to rest. Follows
//! `SpriteFragment.cs`, `DeathPart.cs`, `ArmourShard.cs`, `TurretWreck.cs` and the plates of
//! `WallDebris.cs` of Disabuse.

use std::sync::Arc;

use super::actor::{Actors, Stance};
use super::art::{Sprite, OPAQUE};
use super::occlusion::Occlusion;
use super::paint::{mix, noise, Dice};
use super::smoke::Puff;
use super::sparks::{Burst, Sort};
use super::walls::{Space, Walls};
use super::{Frame, INSET};
use crate::canvas::Canvas;

/// How many of the original's pixels a splinter has, and how many a plate of a gun.
const SPLINTER: usize = 42;
const PLATE: usize = 120;

type Turns = [Arc<Sprite>; 4];

/// A picture and the same after each quarter turn.
fn quarter_turns(sprite: Sprite) -> Turns {
    let turned = |s: &Sprite| {
        let mut pixels = vec![0; s.pixels.len()];
        for y in 0..s.h {
            for x in 0..s.w {
                pixels[(x * s.h + s.h - 1 - y) as usize] = s.pixel(x, y);
            }
        }
        Sprite::new(s.h, s.w, pixels)
    };
    let b = turned(&sprite);
    let c = turned(&b);
    let d = turned(&c);
    [sprite, b, c, d].map(Arc::new)
}

/// A piece of a picture. The offset goes from the middle of the lower edge of the whole to that of
/// the piece.
struct Fragment {
    dx: i32,
    dy: i32,
    turns: Turns,
}

impl Fragment {
    fn new(source: &Sprite, cells: &[(i32, i32)]) -> Fragment {
        let left = cells.iter().map(|c| c.0).min().unwrap_or(0);
        let top = cells.iter().map(|c| c.1).min().unwrap_or(0);
        let w = cells.iter().map(|c| c.0).max().unwrap_or(0) - left + 2;
        let h = cells.iter().map(|c| c.1).max().unwrap_or(0) - top + 2;
        let mut pixels = vec![0; (w * h) as usize];
        for &(x, y) in cells {
            double(&mut pixels, w, x - left, y - top, source.pixel(x, y));
        }
        let (dx, dy) = (left + (w - source.w) / 2, top + h - source.h);
        Fragment { dx, dy, turns: quarter_turns(Sprite::new(w, h, pixels)) }
    }
}

/// Sets one of the original's pixels, which is two by two of ours.
pub fn double(pixels: &mut [u32], w: i32, x: i32, y: i32, color: u32) {
    for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        if let Some(p) = pixels.get_mut(((y + j) * w + x + i) as usize) {
            *p = color;
        }
    }
}

/// Cuts a picture into pieces of about the same size. The edges have teeth, as torn metal does.
fn split(source: &Sprite, most: usize) -> Vec<Fragment> {
    fn divide(source: &Sprite, mut cells: Vec<(i32, i32)>, most: usize, pieces: &mut Vec<Fragment>) {
        if cells.len() <= most {
            if !cells.is_empty() {
                pieces.push(Fragment::new(source, &cells));
            }
            return;
        }
        let span = |of: fn(&(i32, i32)) -> i32| {
            cells.iter().map(of).max().unwrap_or(0) - cells.iter().map(of).min().unwrap_or(0)
        };
        let wide = span(|c| c.0) >= span(|c| c.1);
        // Neighbouring plates break at different angles.
        let slope = if (pieces.len() + cells.len()).is_multiple_of(2) { 3 } else { -4 };
        cells.sort_by_key(|&(x, y)| {
            let (along, across) = if wide { (x, y) } else { (y, -x) };
            5 * along + slope * across + ((across & 14) - 8).abs() * 2
        });
        let rest = cells.split_off(cells.len() / 2);
        divide(source, cells, most, pieces);
        divide(source, rest, most, pieces);
    }
    let places = (0..source.h).step_by(2).flat_map(|y| (0..source.w).step_by(2).map(move |x| (x, y)));
    let mut pieces = Vec::new();
    divide(source, places.filter(|&(x, y)| source.opaque(x, y)).collect(), most, &mut pieces);
    pieces
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Metal {
    /// Breaks once more when it hits something.
    Plate,
    Splinter,
    /// Came off a robot, and makes sparks where it lands.
    Shard,
}

/// One piece that flies around.
pub struct Part {
    metal: Metal,
    turns: Turns,
    turn: usize,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    radius: i32,
    /// How many ticks each quarter turn takes. Below zero it turns the other way.
    spin: i32,
    age: i32,
    life: i32,
    born: i32,
    bounces: i32,
    first_bounce: i32,
    resting: bool,
}

impl Part {
    fn new(metal: Metal, turns: Turns, (x, y): (f32, f32), (dx, dy): (f32, f32), spin: i32) -> Part {
        let (age, life) = if metal == Metal::Shard { (1, 240) } else { (0, 180) };
        let radius = turns[0].h / 2;
        Part {
            metal,
            turns,
            turn: 0,
            x,
            y,
            dx,
            dy,
            radius,
            spin,
            age,
            life,
            born: 1,
            bounces: 0,
            first_bounce: 0,
            resting: false,
        }
    }

    /// Moves it on by one tick, and returns how hard it hits the floor, if it does.
    fn fly(&mut self, space: &Space) -> f32 {
        if self.resting {
            let (x, y) = (self.x as i32, self.y as i32);
            if space.solid(x, y) {
                // A platform on its way up takes it along.
                if !space.walls.solid(x, y) {
                    let rise = (0..4).take_while(|i| space.blocks.covers(x, y - i - 1)).count();
                    self.y -= rise as f32;
                }
                return 0.0;
            }
        }
        self.resting = false;
        // The first contact slows the tumble down.
        let mut time = self.age - self.born;
        if self.first_bounce > 0 {
            time -= (self.age - self.first_bounce) / 2;
        }
        self.turn = (time / self.spin & 3) as usize;
        self.dy = (self.dy + 0.36).min(12.0);
        let steps = self.dx.abs().max(self.dy.abs()).ceil() as i32;
        for _ in 0..steps {
            let x = self.x + self.dx / steps as f32;
            let nose = x as i32 + self.dx.signum() as i32 * self.radius / 2;
            if space.solid(nose, self.y as i32 - self.radius) {
                self.dx *= -0.45;
            } else {
                self.x = x;
            }
            let y = self.y + self.dy / steps as f32;
            let column = self.x as i32;
            if self.dy < 0.0 {
                if space.solid(column, y as i32 - 2 * self.radius) {
                    self.dy *= -0.25;
                } else {
                    self.y = y;
                }
                continue;
            }
            if !space.solid(column, y as i32 - 1) {
                self.y = y;
                continue;
            }
            let speed = self.dy;
            self.y = (y as i32 - 1) as f32;
            self.bounces += 1;
            if self.bounces >= 2 || speed < 2.0 {
                // It lies down on its longer side.
                let next = (self.turn + 1) % 4;
                if self.turns[next].h < self.turns[self.turn].h {
                    self.turn = next;
                }
                self.resting = true;
                (self.dx, self.dy) = (0.0, 0.0);
            } else {
                self.first_bounce = self.age;
                (self.dx, self.dy) = (self.dx * 0.53, self.dy * -0.29);
            }
            return speed;
        }
        0.0
    }

    /// What it breaks into when it hits the floor.
    fn shatter(&self, speed: f32) -> Vec<Part> {
        let pieces = split(&self.turns[self.turn], SPLINTER);
        if pieces.len() < 2 {
            return Vec::new();
        }
        let scatter = |(i, f): (usize, Fragment)| {
            let mut dice = Dice(self.x as i64 * 397 + self.age as i64 * 31 + 3 * i as i64);
            let side = match f.dx {
                0 if i % 2 == 0 => -1,
                0 => 1,
                dx => dx.signum(),
            };
            // Some of the impact goes to the sides.
            let dx = self.dx + side as f32 * speed * dice.range(0.15, 0.42);
            let dy = self.dy + speed * dice.range(-0.16, 0.09);
            let spin = side * dice.pick(3, 7);
            let at = (self.x + f.dx as f32, self.y + f.dy as f32);
            let part = Part::new(Metal::Splinter, f.turns, at, (dx, dy), spin);
            Part { age: self.age, born: self.age, ..part }
        };
        pieces.into_iter().enumerate().map(scatter).collect()
    }

    fn show(&self, actors: &mut Actors, frame: &Frame) {
        let (x, y) = (self.x as i32, self.y as i32);
        if !frame.sees((x - 40, y - 40, x + 40, y + 40)) {
            return;
        }
        let fade = if self.metal == Metal::Shard { 6 } else { 5 };
        let alpha = ((self.life - self.age) * fade).clamp(0, 255);
        let sprite = &self.turns[self.turn];
        // A long sliver can stand on its end when it bounces.
        let bottom = if self.resting { y } else { (y - self.radius + sprite.h / 2).min(y + INSET) };
        let inset = if self.resting { INSET } else { 0 };
        let stance = Stance { x, y: bottom, inset, grounded: self.resting, alpha, loose: true, ..Stance::default() };
        actors.add(stance, &[(sprite.clone(), x - sprite.w / 2, bottom + inset - sprite.h)]);
    }
}

/// Everything that lies around or is still in the air.
#[derive(Default)]
pub struct Parts(Vec<Part>);

/// More pieces than this never lie around at the same time.
const MOST: usize = 400;

impl Parts {
    /// Blows the housing of a gun apart. (x, y) is its middle, and `open` a place next to it that is
    /// not in the wall.
    pub fn burst(&mut self, space: &Space, housing: &Sprite, (x, y): (i32, i32), open: (i32, i32), tick: i64) {
        let mut dice = Dice(x as i64 * 71 + y as i64 + tick * 397);
        for f in split(housing, PLATE) {
            let (dx, dy) = (f.dx, housing.h / 2 + f.dy);
            // Half of the housing can be in the wall.
            let at = if space.solid(x + dx, y + dy) { open } else { (x + dx, y + dy) };
            let speed = (dx as f32 * 0.14 + dice.range(-1.5, 1.5), dy as f32 * 0.12 - dice.range(0.0, 4.0));
            let spin = if dx < 0 { -1 } else { 1 } * dice.pick(3, 7);
            self.0.push(Part::new(Metal::Plate, f.turns, (at.0 as f32, at.1 as f32), speed, spin));
        }
    }

    /// Tears a piece of armour off. (u, v) is where it was in the picture of the robot, and (x, y) the
    /// same place in the level.
    pub fn tear(&mut self, from: &Sprite, (u, v): (i32, i32), (x, y): (i32, i32), speed: (f32, f32), plate: bool) {
        let (w, h) = if plate { (18, 12) } else { (8, 6) };
        let variant = (x + y).rem_euclid(3);
        let edge = [0xffcf87, 0xc6d8ed, 0xc59266][variant as usize];
        let inside = |dx: i32, dy: i32| {
            if !plate {
                return dy >= -3 && (dx - dy / 2).abs() <= 4;
            }
            on_plate(dx, dy) && (variant != 1 || dx + dy < 5) && (variant != 2 || dx - dy > -6)
        };
        let mut pixels = vec![0; (w * h) as usize];
        for j in (0..h).step_by(2) {
            for i in (0..w).step_by(2) {
                let (dx, dy) = (i - w / 2, j - h / 2);
                if !inside(dx, dy) {
                    continue;
                }
                let color = from.pixel((u + dx).clamp(0, from.w - 1), (v + dy).clamp(0, from.h - 1));
                let color = match color {
                    // The torn edge shines even on the dark side of the armour.
                    _ if !inside(dx, dy - 2) => edge,
                    0 => 0x353e4a,
                    c => c,
                };
                double(&mut pixels, w, i, j, color | OPAQUE);
            }
        }
        let turns = quarter_turns(Sprite::new(w, h, pixels));
        let spin = if speed.0 < 0.0 { -3 } else { 3 };
        self.0.push(Part::new(Metal::Shard, turns, (x as f32, (y + h / 2) as f32), speed, spin));
    }

    pub fn update(&mut self, space: &Space, tick: i64, bursts: &mut Vec<Burst>) {
        let mut splinters = Vec::new();
        self.0.retain_mut(|p| {
            p.age += 1;
            if p.age >= p.life {
                return false;
            }
            let speed = p.fly(space);
            if p.metal == Metal::Shard && speed > 5.0 {
                bursts.push(Burst::new(p.x as i32, p.y as i32 - 2, tick, (0.0, -1.0), Sort::Few));
            }
            if p.metal == Metal::Plate && speed > 3.5 && p.bounces == 1 {
                let pieces = p.shatter(speed);
                if !pieces.is_empty() {
                    splinters.extend(pieces);
                    return false;
                }
            }
            true
        });
        self.0.extend(splinters);
        let extra = self.0.len().saturating_sub(MOST);
        self.0.drain(..extra);
    }

    /// Adds the pieces of guns, or those of robots, to the figures.
    pub fn show(&self, actors: &mut Actors, frame: &Frame, armor: bool) {
        self.0.iter().filter(|p| (p.metal == Metal::Shard) == armor).for_each(|p| p.show(actors, frame));
    }
}

/// The outline of a plate of armour, around its middle.
pub fn on_plate(dx: i32, dy: i32) -> bool {
    (-6..=4).contains(&dy) && (dx + dy / 2).abs() + dy.abs() <= 10
}

/// Where plates come off a robot: from the object's column, forward, and from the top of its picture.
pub const JUGGERNAUT: [(i32, i32); 3] = [(10, 32), (-22, 22), (-8, 46)];
/// These stay on the housing behind the cutters, which move.
pub const CLEANER: [(i32, i32); 3] = [(-22, 44), (-52, 12), (-46, 84)];

/// How many plates a robot has lost.
pub fn lost(hp: i32, most: i32) -> usize {
    (4 * (most - hp).max(0) / most.max(1)).min(3) as usize
}

/// Draws the holes that lost plates leave into the picture of a robot. `x` is its column in there.
pub fn holed(sprite: &Sprite, x: i32, side: i32, plates: &[(i32, i32)]) -> Sprite {
    let mut s = sprite.clone();
    for (i, &(dx, dy)) in plates.iter().enumerate() {
        for v in (-6..=4).step_by(2) {
            for u in (-9..=7).step_by(2).filter(|&u| on_plate(u, v)) {
                let at = (x + dx * side + if side > 0 { u } else { -u - 2 }) & !1;
                if !s.opaque(at, dy + v) {
                    continue;
                }
                let color = if !on_plate(u, v + 2) {
                    0x77818b
                } else if u == if i == 1 { -v } else { v } + 1 {
                    0xff7024
                } else if v == 0 {
                    0x434652
                } else {
                    0x090d16
                };
                double(&mut s.pixels, sprite.w, at, dy + v, color | OPAQUE);
            }
        }
    }
    s
}

// ---- guns --------------------------------------------------------------------------------------

/// How long the wreck of a gun smokes.
const COOLING: i64 = 300;

/// What stays on the wall of a gun: its burnt socket.
pub struct Wreck {
    socket: Sprite,
    left: i32,
    top: i32,
    /// A place next to it that is not in the wall.
    pub open: (i32, i32),
    /// When it blew up. Nothing for one that was already there.
    start: Option<i64>,
    seed: i64,
    smokes: bool,
}

impl Wreck {
    /// Returns the wreck, and the part of the picture that flies off.
    pub fn new(walls: &Walls, gun: &Sprite, left: i32, top: i32, start: Option<i64>) -> (Wreck, Sprite) {
        let (x, y) = (left + gun.w / 2, top + gun.h / 2);
        let open = way_out(walls, x, y);
        // Smoke goes up from the open side, but never through a ceiling.
        let sideways = (open.0 - x).abs() > (open.1 - y).abs();
        let smokes = !walls.solid(open.0, open.1 - 40) && (sideways || !walls.solid(x, y - 34));
        let seed = x as i64 * 397 + y as i64;
        let phase = noise(seed) * std::f32::consts::TAU;
        let mut shell = gun.pixels.clone();
        let mut socket = vec![0; gun.pixels.len()];
        for v in (0..gun.h).step_by(2) {
            for u in (0..gun.w).step_by(2) {
                let metal = gun.pixel(u, v) & !OPAQUE;
                if !gun.opaque(u, v) {
                    continue;
                }
                let dx = (u + 1) as f32 * 2.0 / gun.w as f32 - 1.0;
                let dy = (v + 1) as f32 * 2.0 / gun.h as f32 - 1.0;
                let r = dx.hypot(dy);
                let angle = dy.atan2(dx) + phase;
                let grain = noise(seed + (v * gun.w + u) as i64);
                // Parts of the rim are gone, and shreds of different length are left of the rest.
                let edge = 0.71 + 0.21 * (angle * 3.0).sin() + 0.14 * (angle * 7.0).cos() + 0.16 * grain;
                let color = if r > edge {
                    double(&mut shell, gun.w, u, v, 0);
                    if r - edge < 0.075 { mix(metal, 0xc9aca1, 70) } else { mix(metal, 0x1b1516, 84) }
                } else if r < 0.85 + grain * 0.07 {
                    // Soot, with a little bare copper in the middle.
                    let winding = 0.38 + 0.08 * (angle * 3.0).sin() + 0.04 * grain;
                    if (r - winding).abs() < 0.055 && (angle * 2.0 + r * 5.0).sin() > 0.1 {
                        mix(0x743620, 0xe69856, (grain * 205.0) as i32)
                    } else {
                        mix(0x0a090d, metal, if r < 0.26 { 22 } else { (grain * 72.0) as i32 })
                    }
                } else {
                    continue;
                };
                double(&mut socket, gun.w, u, v, color | OPAQUE);
            }
        }
        let socket = Sprite::new(gun.w, gun.h, socket);
        (Wreck { socket, left, top, open, start, seed, smokes }, Sprite::new(gun.w, gun.h, shell))
    }

    /// It smokes for a while, and now and then something in it burns out.
    pub fn update(&self, frame: &Frame, tick: i64, bursts: &mut Vec<Burst>, puffs: &mut Vec<Puff>) {
        let (x, y) = self.open;
        let Some(age) = self.start.map(|s| tick - s).filter(|a| *a < COOLING) else { return };
        if !frame.sees((x - 80, y - 160, x + 80, y + 50)) {
            return;
        }
        let heat = 1.0 - age as f32 / COOLING as f32;
        let cycle = age / 66;
        if cycle < 4 && age % 66 == 20 + (noise(self.seed + cycle) * 37.0) as i64 {
            bursts.push(Burst::new(x, y, tick, (0.0, 0.0), Sort::Electric));
        }
        if self.smokes && noise(self.seed + tick) < heat * 0.48 {
            let puff = Puff::wisp(x, y - 2, tick, heat * 3.0);
            puffs.push(Puff { opacity: puff.opacity * heat * 1.35, soot: 0.16 + puff.soot * 0.55, ..puff });
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, occlusion: &mut Occlusion) {
        if frame.sees((self.left, self.top, self.left + self.socket.w, self.top + self.socket.h)) {
            occlusion.add(&self.socket, self.left, self.top);
            self.socket.draw(on, self.left - frame.x, self.top - frame.y);
        }
    }
}

/// Guns are often half in a wall. Goes from the middle of one to where it is open.
fn way_out(walls: &Walls, x: i32, y: i32) -> (i32, i32) {
    let (mut dx, mut dy) = (0.0, 0.0);
    for i in 0..16 {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        if !walls.solid(x + (cos * 24.0) as i32, y + (sin * 24.0) as i32) {
            (dx, dy) = (dx + cos, dy + sin);
        }
    }
    let length = dx.hypot(dy);
    if length < 0.5 {
        return (x, y);
    }
    (x + (dx / length * 16.0).round() as i32, y + (dy / length * 16.0).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(w: i32, h: i32) -> Sprite {
        Sprite::new(w, h, (0..w * h).map(|i| (i / 2 % w / 2 + 1) as u32 | OPAQUE).collect())
    }

    #[test]
    fn four_quarter_turns_lead_back() {
        let s = block(12, 6);
        let turns = quarter_turns(s.clone());
        assert_eq!((turns[1].w, turns[1].h), (6, 12));
        assert_eq!(quarter_turns((*turns[3]).clone())[1].pixels, s.pixels);
    }

    #[test]
    fn nothing_gets_lost_when_metal_breaks() {
        let s = block(60, 40);
        let pieces = split(&s, SPLINTER);
        assert!(pieces.len() > 8);
        let count = |s: &Sprite| s.pixels.iter().filter(|p| **p != 0).count();
        assert_eq!(pieces.iter().map(|p| count(&p.turns[0])).sum::<usize>(), count(&s));
        assert!(pieces.iter().all(|p| count(&p.turns[0]) <= SPLINTER * 4));
    }

    #[test]
    fn robots_lose_their_plates_one_by_one() {
        assert_eq!([50, 38, 37, 25, 12, 0].map(|hp| lost(hp, 50)), [0, 0, 1, 2, 3, 3]);
        assert_eq!(lost(60, 50), 0);
    }
}
