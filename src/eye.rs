//! Where the window looks between two steps of the game. The original moves 15 times in a second;
//! this moves everything on the screen smoothly from each place to the next.

use std::collections::HashMap;

use crate::engine::Engine;
use crate::items::{TILE_H, TILE_W};
use crate::object::{LightId, ObjId};

/// Nothing runs this far in one step. It must have been a teleporter.
const JUMP: i32 = 100;

type Place = (i32, i32);

/// Where things were at the last step and where they were at the one before.
#[derive(Default)]
pub struct Motion {
    before: HashMap<ObjId, Place>,
    now: HashMap<ObjId, Place>,
    lights_before: HashMap<LightId, Place>,
    lights_now: HashMap<LightId, Place>,
    /// The centre of the original's view.
    center_before: Place,
    center_now: Place,
    /// What an object is part of, such as the player's gun and arms.
    part_of: HashMap<ObjId, ObjId>,
}

/// How far back something still is, `part` of the way between its last two places.
fn lag(before: Option<&Place>, now: Place, part: f32) -> (f32, f32) {
    match before {
        Some(&(x, y)) if (x - now.0).abs() < JUMP && (y - now.1).abs() < JUMP => {
            ((x - now.0) as f32 * (1.0 - part), (y - now.1) as f32 * (1.0 - part))
        }
        _ => (0.0, 0.0),
    }
}

fn center(e: &Engine) -> Place {
    let Some(v) = e.players.first() else { return (0, 0) };
    (v.xoff() + (v.cx2 - v.cx1 + 1) / 2, v.yoff() + (v.cy2 - v.cy1 + 1) / 2)
}

impl Motion {
    /// Forgets where everything was, as after loading a level.
    pub fn reset(&mut self, e: &Engine) {
        *self = Motion::default();
        self.step(e);
        self.center_before = self.center_now;
    }

    /// Takes note of where everything is after a step of the game.
    pub fn step(&mut self, e: &Engine) {
        std::mem::swap(&mut self.before, &mut self.now);
        std::mem::swap(&mut self.lights_before, &mut self.lights_now);
        self.now.clear();
        self.now.extend(e.draws.iter().filter_map(|d| {
            let o = e.objs.get(d.owner)?;
            Some((d.owner, (o.x, o.y)))
        }));
        self.lights_now.clear();
        self.lights_now.extend(e.lights.iter().map(|l| (l.id, (l.x, l.y))));
        self.center_before = std::mem::replace(&mut self.center_now, center(e));
        self.part_of.clear();
        if let Some(focus) = e.focus() {
            self.part_of.extend(e.objs[focus].objs.iter().map(|&o| (o, focus)));
        }
    }

    /// What to add to the place of an object to get where it is right now.
    pub fn lag(&self, id: ObjId, part: f32) -> (f32, f32) {
        let id = self.part_of.get(&id).copied().unwrap_or(id);
        self.now.get(&id).map_or((0.0, 0.0), |&now| lag(self.before.get(&id), now, part))
    }

    /// How far something has moved in the last step.
    pub fn moved(&self, id: ObjId) -> (i32, i32) {
        let (dx, dy) = self.lag(id, 0.0);
        (-dx as i32, -dy as i32)
    }

    pub fn light_lag(&self, id: LightId, part: f32) -> (f32, f32) {
        self.lights_now.get(&id).map_or((0.0, 0.0), |&now| lag(self.lights_before.get(&id), now, part))
    }
}

/// What the window shows of the level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    /// The top left corner, in the level.
    pub x: f32,
    pub y: f32,
    /// The size, in pixels of the level.
    pub w: i32,
    pub h: i32,
    /// How much of the time between two steps has passed, from 0 to 1.
    pub part: f32,
}

impl Eye {
    /// Looks at the same middle as the original's view, but never past the edge of the level.
    pub fn new(e: &Engine, motion: &Motion, w: i32, h: i32, part: f32) -> Eye {
        let (x, y) = motion.center_now;
        let (dx, dy) = lag(Some(&motion.center_before), motion.center_now, part);
        let (right, bottom) = ((e.level.fg_w * TILE_W - w).max(0), (e.level.fg_h * TILE_H - h).max(0));
        Eye {
            x: (x as f32 + dx - w as f32 / 2.0).clamp(0.0, right as f32),
            y: (y as f32 + dy - h as f32 / 2.0).clamp(0.0, bottom as f32),
            w,
            h,
            part,
        }
    }
}
