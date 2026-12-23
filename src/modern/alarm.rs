//! Red light in level one while a floor gives way. Follows `EmergencyLights.cs` of Disabuse.

use std::f32::consts::{PI, TAU};

use super::lamps::{exposed, Bakery, Bulb, Lamp};
use super::paint::Tone;
use super::things::{lamp, Role, Things};
use super::walls::Walls;
use crate::engine::Engine;

/// The level that has these lamps.
const LEVEL: &str = "levels/level01.spe";
/// How long the light goes on, in ticks.
const LIFE: i64 = 360;
/// The lamps in the walls of the shaft: where they are and where they look when the beam does not
/// swing.
const WALLS: [(i32, i32, f32, f32); 2] = [(1864, 1806, 0.44, 0.94), (2336, 2060, PI + 0.19, 0.98)];
/// The lamps in the ceiling of the lower deck.
const CEILING: [(i32, i32); 3] = [(2610, 2704), (3060, 2704), (3570, 2704)];
/// The green strips that turn red: the row, the first and the last column, and their floor.
const STRIPS: [(i32, i32, i32, usize); 3] = [(1677, 1740, 2340, 0), (2217, 1440, 1800, 0), (2907, 2460, 4140, 1)];

/// A floor that breaks.
struct Deck {
    /// The row of its plates in the level, and the columns between which they are.
    y: i32,
    left: i32,
    right: i32,
    plates: usize,
    /// When its alarm began.
    start: Option<i64>,
}

impl Deck {
    fn new(y: i32, left: i32, right: i32) -> Deck {
        Deck { y, left, right, plates: 0, start: None }
    }

    /// Counts the plates that are still there. Also returns whether something has set them off.
    fn look(&self, e: &Engine, things: &Things) -> (usize, bool) {
        let (mut plates, mut armed) = (0, false);
        for id in e.all_objects() {
            let o = &e.objs[id];
            if o.y != self.y || !(self.left..=self.right).contains(&o.x) || things.of(o).role != Role::HiddenWall {
                continue;
            }
            plates += 1;
            // The delay between the player's step and the blast.
            let gate = o.objs.first().and_then(|id| e.objs.get(*id));
            armed |= gate.is_some_and(|g| g.xvel > 0 || g.aistate != 0);
        }
        (plates, armed)
    }

    fn age(&self, tick: i64) -> i64 {
        self.start.map_or(-1, |start| tick - start)
    }
}

/// How strong the light is after this many ticks.
fn fade(age: i64) -> f32 {
    (age as f32 / 15.0).min((LIFE - age) as f32 / 75.0).clamp(0.0, 1.0)
}

/// The floor over the shaft, and the one over the hatch.
pub struct Alarm([Deck; 2]);

impl Alarm {
    /// Call this after loading a level.
    pub fn enter(e: &Engine, things: &Things) -> Alarm {
        let mut decks = [Deck::new(854, 885, 1185), Deck::new(1454, 1200, 2070)];
        if e.level.start == LEVEL {
            for d in &mut decks {
                d.plates = d.look(e, things).0;
            }
        }
        Alarm(decks)
    }

    /// Looks whether a floor is about to go. A shot can also break it before the player gets there.
    pub fn step(&mut self, e: &Engine, things: &Things, tick: i64) {
        for d in self.0.iter_mut().filter(|d| d.plates > 0 && d.start.is_none()) {
            let (plates, armed) = d.look(e, things);
            if armed || plates < d.plates {
                d.start = Some(tick);
            }
        }
    }

    /// Adds the beams that sweep through the rooms.
    pub fn lamps(&self, lamps: &mut Vec<Lamp>, bakery: &mut Bakery, walls: &Walls, tick: i64) {
        let mut add = |(x, y): (i32, i32), reach: i32, angle: f32, power: f32| {
            let (x, y) = exposed(walls, x, y);
            let lamp = lamp(x, y, 0, reach, Tone(2.55, 0.085, 0.04), Bulb::Beacon((angle.cos(), angle.sin())));
            lamps.push(lamp.baked(bakery, walls).dimmed(power));
        };
        let [shaft, hatch] = [0, 1].map(|i| self.0[i].age(tick));
        if fade(shaft) > 0.0 {
            let swing = (shaft as f32 * TAU / 100.0).sin();
            for (x, y, middle, reach) in WALLS {
                add((x, y), 444, middle + swing * reach, fade(shaft));
            }
        }
        if fade(hatch) > 0.0 {
            for (i, place) in CEILING.into_iter().enumerate() {
                let swing = (hatch as f32 * TAU / 106.0 + i as f32 * 1.2).sin();
                add(place, 350, PI / 2.0 + swing * 1.04, fade(hatch));
            }
        }
    }

    /// Turns the green strips near the floor red. A wave of light runs along them.
    pub fn strip(&self, lamp: Lamp, tick: i64) -> Lamp {
        if !matches!(lamp.bulb, Bulb::Strip(_)) || self.0.iter().all(|d| d.start.is_none()) {
            return lamp;
        }
        let (x, y) = (lamp.reach.x, lamp.reach.y);
        let row = STRIPS.iter().find(|(row, left, right, _)| (y - row).abs() < 8 && (*left..*right).contains(&x));
        let Some(&(.., deck)) = row else { return lamp };
        let age = self.0[deck].age(tick);
        if fade(age) == 0.0 {
            return lamp;
        }
        let wave = 0.5 + 0.5 * ((age as f32 + x as f32 / 8.0) * TAU / 86.0).cos();
        lamp.warned(fade(age), 0.22 + 0.78 * wave * wave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_comes_and_goes() {
        assert_eq!([fade(-1), fade(0), fade(LIFE), fade(LIFE + 9)], [0.0; 4]);
        assert_eq!(fade(100), 1.0);
    }
}
