//! A level: its map, the lists of objects, what they run into, and one step of the game.
//! Follows `level.cpp` and `collide.cpp`. Loading and saving are in `levelfile.rs`.

use std::rc::Rc;

use crate::engine::Engine;
use crate::intersect::setback;
use crate::items::{Boundary, ForeTile, TILE_H, TILE_W};
use crate::lisp::V;
use crate::object::*;
use crate::trig;

/// A part of the map that changes the light and the camera while the player is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub active: i32,
    pub ambient: i32,
    pub view_xoff: i32,
    pub view_yoff: i32,
    pub ambient_speed: i32,
    pub view_xoff_speed: i32,
    pub view_yoff_speed: i32,
}

pub struct Level {
    /// False until the first level is in place.
    pub loaded: bool,
    pub name: String,
    /// The file that this level came from at first, when it is now a saved game.
    pub first_name: String,
    /// The file that the level started from. Some of them have the first name of another one.
    pub start: String,
    pub fg: Vec<u16>,
    pub fg_w: i32,
    pub fg_h: i32,
    pub bg: Vec<u16>,
    pub bg_w: i32,
    pub bg_h: i32,
    /// The background moves by `bg_xmul / bg_xdiv` of the foreground.
    pub bg_xmul: i32,
    pub bg_xdiv: i32,
    pub bg_ymul: i32,
    pub bg_ydiv: i32,
    pub first: Option<ObjId>,
    pub last: Option<ObjId>,
    pub first_active: Option<ObjId>,
    /// Objects on a frame that can hurt, and objects that can be hurt, in this tick.
    pub attack_list: Vec<ObjId>,
    pub target_list: Vec<ObjId>,
    /// Objects that others cannot pass, and those together with the ones that can be hurt.
    pub block_list: Vec<ObjId>,
    pub all_block_list: Vec<ObjId>,
    pub areas: Vec<Area>,
    pub tick: u32,
}

impl Default for Level {
    fn default() -> Self {
        Level {
            loaded: false,
            name: String::new(),
            first_name: String::new(),
            start: String::new(),
            fg: Vec::new(),
            fg_w: 0,
            fg_h: 0,
            bg: Vec::new(),
            bg_w: 0,
            bg_h: 0,
            bg_xmul: 1,
            bg_xdiv: 8,
            bg_ymul: 1,
            bg_ydiv: 8,
            first: None,
            last: None,
            first_active: None,
            attack_list: Vec::new(),
            target_list: Vec::new(),
            block_list: Vec::new(),
            all_block_list: Vec::new(),
            areas: Vec::new(),
            tick: 0,
        }
    }
}

/// The number of the tile in a map square.
pub const FG_VALUE: u16 = 0x3fff;
/// The tile is drawn in front of the objects.
pub const FG_RAISED: u16 = 0x4000;
/// The player has seen this square.
pub const FG_SEEN: u16 = 0x8000;

impl Level {
    #[inline]
    pub fn fg_at(&self, x: i32, y: i32) -> u16 {
        if x >= 0 && y >= 0 && x < self.fg_w && y < self.fg_h {
            self.fg[(y * self.fg_w + x) as usize]
        } else {
            0
        }
    }

    #[inline]
    pub fn get_fg(&self, x: i32, y: i32) -> u16 {
        self.fg_at(x, y) & FG_VALUE
    }

    #[inline]
    pub fn get_bg(&self, x: i32, y: i32) -> u16 {
        if x >= 0 && y >= 0 && x < self.bg_w && y < self.bg_h {
            self.bg[(y * self.bg_w + x) as usize]
        } else {
            0
        }
    }

    pub fn put_fg(&mut self, x: i32, y: i32, tile: u16) {
        if x >= 0 && y >= 0 && x < self.fg_w && y < self.fg_h {
            self.fg[(y * self.fg_w + x) as usize] = tile;
        }
    }

    pub fn put_bg(&mut self, x: i32, y: i32, tile: u16) {
        if x >= 0 && y >= 0 && x < self.bg_w && y < self.bg_h {
            self.bg[(y * self.bg_w + x) as usize] = tile;
        }
    }
}

impl Engine {
    // ---- lists ---------------------------------------------------------------------------------

    /// Every object in the level, in the order in which they are drawn.
    pub fn all_objects(&self) -> Vec<ObjId> {
        self.chain(self.level.first, |o| o.next)
    }

    pub fn active_objects(&self) -> Vec<ObjId> {
        self.chain(self.level.first_active, |o| o.next_active)
    }

    fn chain(&self, mut at: Option<ObjId>, next: fn(&Object) -> Option<ObjId>) -> Vec<ObjId> {
        let mut list = Vec::new();
        while let Some(id) = at {
            list.push(id);
            at = next(&self.objs[id]);
        }
        list
    }

    /// The first object of a chain that fits.
    fn find_in(
        &self,
        mut at: Option<ObjId>,
        next: fn(&Object) -> Option<ObjId>,
        mut fits: impl FnMut(ObjId, &Object) -> bool,
    ) -> Option<ObjId> {
        while let Some(id) = at {
            let o = &self.objs[id];
            if fits(id, o) {
                return Some(id);
            }
            at = next(o);
        }
        None
    }

    pub fn add_object(&mut self, id: ObjId) {
        self.objs[id].next = None;
        if let Some(last) = self.level.last.filter(|_| self.level.first.is_some()) {
            if self.flag_of(id, CFLAG_ADD_FRONT) {
                self.objs[last].next = Some(id);
                self.level.last = Some(id);
            } else {
                self.objs[id].next = self.level.first;
                self.level.first = Some(id);
            }
        } else {
            self.level.first = Some(id);
            self.level.last = Some(id);
        }
    }

    pub fn add_object_after(&mut self, id: ObjId, who: Option<ObjId>) {
        let Some(who) = who else { return self.add_object(id) };
        if self.level.last == Some(who) {
            self.level.last = Some(id);
        }
        self.objs[id].next = self.objs[who].next;
        self.objs[who].next = Some(id);
    }

    pub fn delete_object(&mut self, id: ObjId) {
        self.remove_object(id);
        if let Some(o) = self.objs.remove(id) {
            if let Some(p) = o.controller {
                self.players[p].focus = None;
            }
        }
    }

    /// Takes an object out of the level without deleting it.
    pub fn remove_object(&mut self, id: ObjId) {
        let next = self.objs[id].next;
        if self.level.first == Some(id) {
            if self.level.last == Some(id) {
                self.level.last = None;
            }
            self.level.first = next;
        } else {
            let Some(before) = self.find_in(self.level.first, |o| o.next, |_, o| o.next == Some(id)) else {
                return;
            };
            self.objs[before].next = next;
            if next.is_none() {
                self.level.last = Some(before);
            }
        }

        let next_active = self.objs[id].next_active;
        if self.level.first_active == Some(id) {
            self.level.first_active = next_active;
        } else if let Some(before) =
            self.find_in(self.level.first_active, |o| o.next_active, |_, o| o.next_active == Some(id))
        {
            self.objs[before].next_active = next_active;
        }

        if self.objs[id].flags & FLAG_KNOWN != 0 {
            let mut at = self.level.first;
            while let Some(o) = at {
                if self.objs[o].objs.contains(&id) {
                    self.unlink_object(o, id);
                }
                at = self.objs[o].next;
            }
        }
        self.level.block_list.retain(|&o| o != id);
        self.level.all_block_list.retain(|&o| o != id);
        self.objs[id].objs.clear();
        self.objs[id].lights.clear();
    }

    /// To the end of the list, which is drawn last and so ends up on top.
    pub fn to_front(&mut self, id: ObjId) {
        if self.level.last == Some(id) || !self.take_out(id) {
            return;
        }
        if let Some(last) = self.level.last {
            self.objs[last].next = Some(id);
        }
        self.objs[id].next = None;
        self.level.last = Some(id);
    }

    pub fn to_back(&mut self, id: ObjId) {
        if self.level.first == Some(id) || !self.take_out(id) {
            return;
        }
        self.objs[id].next = self.level.first;
        self.level.first = Some(id);
    }

    fn take_out(&mut self, id: ObjId) -> bool {
        self.level.first_active = None;
        if self.level.first == Some(id) {
            self.level.first = self.objs[id].next;
            return true;
        }
        let Some(before) = self.find_in(self.level.first, |o| o.next, |_, o| o.next == Some(id)) else {
            return false;
        };
        if self.level.last == Some(id) {
            self.level.last = Some(before);
        }
        self.objs[before].next = self.objs[id].next;
        true
    }

    // ---- who is awake --------------------------------------------------------------------------

    pub fn unactivate_all(&mut self) {
        self.level.first_active = None;
        self.level.attack_list.clear();
        self.level.target_list.clear();
        self.level.block_list.clear();
        self.level.all_block_list.clear();
        let mut at = self.level.first;
        while let Some(id) = at {
            let o = &mut self.objs[id];
            o.active = 0;
            at = o.next;
        }
    }

    fn note_active(&mut self, id: ObjId, last: &mut Option<ObjId>) {
        if self.flag_of(id, CFLAG_CAN_BLOCK) {
            self.level.block_list.push(id);
            self.level.all_block_list.push(id);
        } else if self.flag_of(id, CFLAG_HURTABLE) {
            self.level.all_block_list.push(id);
        }
        self.objs[id].active = 1;
        match *last {
            Some(last) => self.objs[last].next_active = Some(id),
            None => self.level.first_active = Some(id),
        }
        *last = Some(id);
    }

    /// Adds the objects near a part of the map to the active list, with the objects linked to them.
    pub fn add_actives(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let mut last = self.active_objects().last().copied();
        let mut at = self.level.first;
        while let Some(id) = at {
            let o = &self.objs[id];
            at = o.next;
            if o.active != 0 {
                continue;
            }
            let (xr, yr) = self.types.get(o.otype as usize).map_or((0, 0), |t| t.range);
            if o.x + xr >= x1 && o.x - xr <= x2 && o.y + yr >= y1 && o.y - yr <= y2 {
                self.note_active(id, &mut last);
                // The original looks at the links of this one object again for each that it adds.
                loop {
                    let o = &self.objs[id];
                    let Some(&other) = o.objs.iter().rev().find(|&&l| self.objs.exists(l) && self.objs[l].active == 0)
                    else {
                        break;
                    };
                    self.note_active(other, &mut last);
                }
            }
        }
        if let Some(last) = last {
            self.objs[last].next_active = None;
        }
    }

    /// Makes a list of the objects to draw.
    pub fn add_drawables(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let first_pass = self.level.first_active.is_none();
        let mut last = self.active_objects().last().copied();
        let mut at = self.level.first;
        while let Some(id) = at {
            let o = &self.objs[id];
            at = o.next;
            if !first_pass && o.active != 0 {
                continue;
            }
            let (xr, yr) = self.types.get(o.otype as usize).map_or((0, 0), |t| t.draw_range);
            if o.x + xr >= x1 && o.x - xr <= x2 && o.y + yr >= y1 && o.y - yr <= y2 {
                match last {
                    Some(last) => self.objs[last].next_active = Some(id),
                    None => self.level.first_active = Some(id),
                }
                last = Some(id);
                self.objs[id].active = 1;
            } else if first_pass {
                self.objs[id].active = 0;
            }
        }
        if let Some(last) = last {
            self.objs[last].next_active = None;
        }
    }

    // ---- running into things -------------------------------------------------------------------

    #[inline]
    pub fn fore_tile(&self, tile: u16) -> Rc<ForeTile> {
        match self.foretiles.get(tile as usize) {
            Some(Some(id)) => self.assets.fore(&self.files, *id),
            _ => self.assets.fore(&self.files, u32::MAX),
        }
    }

    /// Shortens the line from (x1, y1) to where it meets the map.
    pub fn foreground_intersect(&mut self, x1: i32, y1: i32, x2: &mut i32, y2: &mut i32) {
        let (left, right) = (x1.min(*x2), x1.max(*x2));
        let (top, bottom) = (y1.min(*y2), y1.max(*y2));
        let bx1 = ((left - 2) / TILE_W - 1).max(0);
        let bx2 = (right + TILE_W + 2) / TILE_W + 1;
        let by1 = ((top - 2) / TILE_H - 1).max(0);
        let by2 = (bottom + TILE_H + 2) / TILE_H + 1;
        if bx2 >= self.level.fg_w {
            *x2 = TILE_W * self.level.fg_w - 1;
        }
        if by2 >= self.level.fg_h {
            *y2 = TILE_H * self.level.fg_h - 1;
        }
        // Outlines that touch the edge of their tile reach a little into the next one.
        let remap = |v: u8, size: i32| match v as i32 {
            0 => -1,
            v if v == size - 1 => size + 1,
            v => v,
        };

        for bx in bx1..=bx2.min(self.level.fg_w - 1) {
            for by in by1..=by2.min(self.level.fg_h - 1) {
                let block = self.level.get_fg(bx, by);
                if block == 0 {
                    continue;
                }
                let tile = self.fore_tile(block);
                let (xo, yo) = (bx * TILE_W, by * TILE_H);
                for (line, &inside) in tile.outline.points.windows(2).zip(&tile.outline.inside) {
                    let p1 = (xo + remap(line[0].0, TILE_W), yo + remap(line[0].1, TILE_H));
                    let p2 = (xo + remap(line[1].0, TILE_W), yo + remap(line[1].1, TILE_H));
                    let old = (*x2, *y2);
                    setback(x1, y1, x2, y2, p1, p2, if inside { 1 } else { -1 });
                    if old != (*x2, *y2) {
                        self.last_tile_hit = (bx, by);
                    }
                }
            }
        }
    }

    /// Where a point of an object's outline is in the level.
    pub fn outline_points(&self, id: ObjId, points: &[(u8, u8)]) -> Vec<(i32, i32)> {
        let o = &self.objs[id];
        let f = self.figure(id);
        let (xc, h) = (f.x_center, f.forward.h);
        let side = if o.direction > 0 { 1 } else { -1 };
        points.iter().map(|&(x, y)| (o.x + side * (x as i32 - xc), o.y + y as i32 - h + 1)).collect()
    }

    /// Shortens the line from (x1, y1) to where it meets an object that blocks, or with `all` also
    /// one that can be hurt. Returns the last one that it met.
    pub fn boundary_setback(
        &mut self,
        subject: Option<ObjId>,
        x1: i32,
        y1: i32,
        x2: &mut i32,
        y2: &mut i32,
        all: bool,
    ) -> Option<ObjId> {
        let mut hit = None;
        let list = if all { &self.level.all_block_list } else { &self.level.block_list };
        for &target in list {
            let o = &self.objs[target];
            if Some(target) == subject || (subject.is_some() && o.objs.first().copied() == subject) {
                continue;
            }
            let (tx1, ty1, tx2, ty2) = self.picture_space(target);
            if (*x2 < tx1 && x1 < tx1) || (x1 > tx2 && *x2 > tx2) || (y1 > ty2 && *y2 > ty2) || (y1 < ty1 && *y2 < ty1) {
                continue;
            }
            let figure = self.figure(target);
            let Boundary { points, inside } = figure.damage(o.direction as i32);
            let points = self.outline_points(target, points);
            for (line, &inside) in points.windows(2).zip(inside) {
                if setback(x1, y1, x2, y2, line[0], line[1], if inside { 1 } else { -1 }) {
                    hit = Some(target);
                }
            }
        }
        hit
    }

    fn check_collisions(&mut self) {
        for i in 0..self.level.attack_list.len() {
            let subject = self.level.attack_list[i];
            if !self.objs.exists(subject) {
                continue;
            }
            let (sx1, sy1, sx2, sy2) = self.picture_space(subject);
            let mut hurt = None;
            for j in 0..self.level.target_list.len() {
                let target = self.level.target_list[j];
                if !self.objs.exists(target) {
                    continue;
                }
                let (tx1, ty1, tx2, ty2) = self.picture_space(target);
                if sx2 < tx1 || sy2 < ty1 || sx1 > tx2 || sy1 > ty2 {
                    continue;
                }
                self.try_pushback(subject, target);
                if !self.can_hurt(subject, target) {
                    continue;
                }
                let hit = self.outline_points(subject, &self.figure(subject).hit);
                let figure = self.figure(target);
                let body = self.outline_points(target, &figure.damage(self.objs[target].direction as i32).points);
                hurt = hit.windows(2).find_map(|h| {
                    body.windows(2).find_map(|b| {
                        let ((x1, y1), (mut x2, mut y2)) = (h[0], h[1]);
                        setback(x1, y1, &mut x2, &mut y2, b[0], b[1], 0);
                        ((x2, y2) != h[1]).then(|| {
                            let hx = ((x1 + x2) / 2 + (b[0].0 + b[1].0) / 2) / 2;
                            let hy = (y1 + (b[0].1 + b[1].1) / 2) / 2;
                            (target, hx, hy)
                        })
                    })
                });
                if hurt.is_some() {
                    break;
                }
            }
            if let Some((target, x, y)) = hurt {
                let amount = self.figure(subject).hit_damage as i32;
                self.do_damage(target, amount, Some(subject), x, y, 0, 0);
            }
        }
    }

    /// Two characters that both can be pushed do not stand inside each other.
    fn try_pushback(&mut self, subject: ObjId, target: ObjId) {
        let solid = |e: &Engine, id: ObjId| e.flag_of(id, CFLAG_PUSHABLE) && !matches!(e.objs[id].state, DEAD | DIEING);
        if !solid(self, subject) || !solid(self, target) {
            return;
        }
        let range = self.ability(subject, Ability::PushXrange) + self.ability(target, Ability::PushXrange);
        let apart = self.objs[subject].x - self.objs[target].x;
        if apart.abs() >= range {
            return;
        }
        let step = (range - apart.abs()) / 2;
        let mut xv = if apart > 0 { step } else { -step };
        let mut xv2 = -xv;
        let mut yv = 0;
        let (x, y) = (self.objs[subject].x, self.objs[subject].y);
        self.try_move(subject, x, y, &mut xv, &mut yv, 3);
        self.objs[subject].x += xv;
        yv = 0;
        let (x, y) = (self.objs[target].x, self.objs[target].y);
        self.try_move(target, x, y, &mut xv2, &mut yv, 3);
        self.objs[target].x += xv2;
    }

    // ---- a step of the game --------------------------------------------------------------------

    /// Moves everything that is awake by one step.
    pub fn level_tick(&mut self) {
        let mut at = self.level.first_active;
        while let Some(id) = at {
            let o = &mut self.objs[id];
            o.last_x = o.x;
            o.last_y = o.y;
            o.flags &= !(FLAG_JUST_HIT | FLAG_JUST_BLOCKED);
            let next_before = o.next_active;
            let mut alive = true;
            let before = self.rand_on;

            if let Some(p) = o.controller {
                let (x, y) = (o.x, o.y);
                // The smallest of the areas that the player is in counts.
                let mut smallest: Option<&Area> = None;
                for a in &self.level.areas {
                    let inside = x >= a.x && y >= a.y && x <= a.x + a.w && y <= a.y + a.h;
                    if inside && smallest.is_none_or(|s| a.w * a.h < s.w * s.h) {
                        smallest = Some(a);
                    }
                }
                if let Some(a) = smallest.cloned() {
                    self.configure_for_area(p, &a);
                }
                let v = &self.players[p];
                let button = v.b1_suggestion | v.b2_suggestion << 1 | v.b3_suggestion << 2;
                self.move_object(id, v.x_suggestion, v.y_suggestion, button);
            } else {
                alive = self.decide(id);
            }

            if self.trace {
                let o = &self.objs[id];
                let n = self.rand_on.wrapping_sub(before);
                println!("  {:>12} {:5} {:5} state {} {} frame {} random {n} {:?}", self.type_names[o.otype as usize], o.x, o.y, o.state, o.aistate, o.frame, o.lvars);
            }
            // A script can delete its own object. The original then goes on reading the freed memory.
            at = if self.objs.exists(id) {
                self.objs[id].next_active
            } else {
                alive = false;
                next_before.filter(|&n| self.objs.exists(n))
            };
            if !alive {
                self.delete_object(id);
                continue;
            }
            if !self.figure(id).hit.is_empty() {
                self.level.attack_list.push(id);
            }
            if self.flag_of(id, CFLAG_HURTABLE) {
                self.level.target_list.push(id);
            }
        }
        self.tick_panims();
        self.check_collisions();
        self.level.tick = self.level.tick.wrapping_add(1);
    }

    // ---- pushing -------------------------------------------------------------------------------

    fn standing(&self, id: ObjId) -> bool {
        !matches!(self.objs[id].state, DEAD | DIEING)
    }

    /// Takes along everyone who stands on a platform. Returns false if someone was in the way.
    pub fn platform_push(&mut self, by_who: ObjId, xamount: i32, yamount: i32) -> bool {
        let mut failed = false;
        for o in self.active_objects() {
            if !self.flag_of(o, CFLAG_HURTABLE) || !self.standing(o) {
                continue;
            }
            if yamount < 0 {
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let (mut tx, mut ty) = (-xamount, -yamount);
                if self.try_move(o, x, y, &mut tx, &mut ty, 1) == Some(by_who) {
                    self.objs[o].x += tx;
                    self.objs[o].y += ty;
                }
            }
            let (x, y) = (self.objs[o].x, self.objs[o].y);
            let (mut xv, mut yv) = (0, 2);
            if self.try_move(o, x, y, &mut xv, &mut yv, 1) == Some(by_who) {
                // Out of the way for a moment, so that the platform does not stop its own passenger.
                self.objs[by_who].x = -self.objs[by_who].x;
                (xv, yv) = (xamount, yamount);
                self.try_move(o, x, y, &mut xv, &mut yv, 3);
                failed |= xv != xamount || yv != yamount;
                self.objs[o].x += xv;
                self.objs[o].y += yv;
                self.objs[by_who].x = -self.objs[by_who].x;
            }
        }
        !failed
    }

    /// Pushes away everyone in front of `by_who`. Returns false if someone could not move.
    pub fn push_characters(&mut self, by_who: ObjId, xamount: i32, yamount: i32) -> bool {
        let mut failed = false;
        for o in self.active_objects() {
            let moves = self.flag_of(o, CFLAG_HURTABLE) || self.flag_of(o, CFLAG_PUSHABLE);
            if !moves || !self.standing(o) {
                continue;
            }
            let (x, y) = (self.objs[o].x, self.objs[o].y);
            let (back_x, back_y) = (-xamount, -yamount);
            let mut tx = back_x + back_x.signum();
            let mut ty = if back_y > 0 { back_y + 1 } else { 0 };
            if back_y < 0 {
                // Sic: upwards, the original changes the wrong variable.
                tx = back_y - 1;
                ty = 0;
            }
            if self.try_move(o, x + xamount, y + yamount, &mut tx, &mut ty, 3) == Some(by_who) {
                let (want_x, want_y) = (xamount - tx, yamount - ty);
                let (mut xv, mut yv) = (want_x, want_y);
                self.try_move(o, x, y, &mut xv, &mut yv, 3);
                self.objs[o].x += xv;
                self.objs[o].y += yv;
                failed |= xv != want_x || yv != want_y;
            }
        }
        !failed
    }

    /// Damage that gets less with the distance, as from an explosion.
    #[allow(clippy::too_many_arguments)]
    pub fn hurt_radius(
        &mut self,
        x: i32,
        y: i32,
        r: i32,
        m: i32,
        from: Option<ObjId>,
        exclude: Option<ObjId>,
        max_push: i32,
    ) {
        if r < 1 {
            return;
        }
        let mut at = self.level.first_active;
        while let Some(o) = at {
            at = self.objs[o].next_active;
            if Some(o) == exclude || !self.flag_of(o, CFLAG_HURTABLE) {
                continue;
            }
            let (ox, y1) = (self.objs[o].x, self.objs[o].y);
            let y2 = y1 - self.picture_size(o).1;
            let (cx, cy1, cy2) = ((ox - x).abs(), (y1 - y).abs(), (y2 - y).abs());
            let d = distance(cx, cy1).min(distance(cx, cy2));
            if d < r {
                let px = (r - cx).wrapping_mul(max_push) / r;
                let py = (r - cy1).wrapping_mul(max_push) / r;
                let px = if ox < x { -px } else { px };
                let py = if y1 < y { -py } else { py };
                self.do_damage(o, (r - d).wrapping_mul(m) / r, from, x, y1, px, py);
            }
        }
    }

    // ---- searching -----------------------------------------------------------------------------

    /// The player's character that is closest to an object.
    pub fn attacker(&self, id: ObjId) -> Option<ObjId> {
        let o = &self.objs[id];
        let mut best = (None, i32::MAX);
        for focus in self.players.iter().filter_map(|p| p.focus) {
            let f = &self.objs[focus];
            let d = f.x.wrapping_sub(o.x).wrapping_abs().wrapping_add(f.y.wrapping_sub(o.y).wrapping_abs());
            if d < best.1 {
                best = (Some(focus), d);
            }
        }
        best.0
    }

    /// The active object of a type for which `distance` is the smallest, and below `limit`.
    fn nearest<D: PartialOrd>(
        &self,
        limit: D,
        mut distance: impl FnMut(ObjId, &Object) -> Option<D>,
    ) -> Option<ObjId> {
        let mut best = (None, limit);
        let mut at = self.level.first_active;
        while let Some(id) = at {
            let o = &self.objs[id];
            at = o.next_active;
            if let Some(d) = distance(id, o) {
                if d < best.1 {
                    best = (Some(id), d);
                }
            }
        }
        best.0
    }

    pub fn find_xrange(&self, x: i32, y: i32, otype: u16, xd: i32) -> Option<ObjId> {
        self.nearest(100_000, |_, o| (o.otype == otype && (x - o.x).abs() < xd).then(|| (y - o.y).abs()))
    }

    pub fn find_xclosest(&self, x: i32, y: i32, otype: u16, who: ObjId) -> Option<ObjId> {
        self.nearest((0xff_ffff, 0), |id, o| {
            (o.otype == otype && id != who).then(|| ((x - o.x).abs(), (y - o.y).abs()))
        })
    }

    pub fn find_closest(&self, x: i32, y: i32, otype: u16, who: ObjId) -> Option<ObjId> {
        self.nearest(100_000, |id, o| (o.otype == otype && id != who).then(|| squared(o, x, y)))
    }

    fn types_in(&self, mut list: V) -> Vec<i32> {
        let mut types = Vec::new();
        while list.truthy() {
            types.extend(self.lisp.number(self.lisp.car(list)));
            list = self.lisp.cdr(list);
        }
        types
    }

    pub fn find_object_in_area(
        &self,
        (x, y): (i32, i32),
        (x1, y1, x2, y2): (i32, i32, i32, i32),
        list: V,
        exclude: ObjId,
    ) -> Option<ObjId> {
        let types = self.types_in(list);
        self.nearest(0xfff_ffff, |id, o| {
            let (px1, py1, px2, py2) = self.picture_space(id);
            let inside = !(px1 > x2 || px2 < x1 || py1 > y2 || py2 < y1);
            (inside && id != exclude && types.contains(&(o.otype as i32))).then(|| squared(o, x, y))
        })
    }

    pub fn find_object_in_angle(
        &self,
        (x, y): (i32, i32),
        (start, end): (i32, i32),
        list: V,
        exclude: ObjId,
    ) -> Option<ObjId> {
        let types = self.types_in(list);
        self.nearest(0xfff_ffff, |id, o| {
            let angle = trig::atan2(o.y - y, o.x - x);
            let inside = if start <= end { angle >= start && angle <= end } else { angle >= start || angle <= end };
            (inside && id != exclude && types.contains(&(o.otype as i32))).then(|| squared(o, x, y))
        })
    }

    /// The object of a type after `skip` others, or the last one when there are not that many.
    pub fn find_type(&self, otype: u16, mut skip: i32) -> Option<ObjId> {
        let mut last = None;
        let mut at = self.level.first;
        while let Some(id) = at {
            let o = &self.objs[id];
            if o.otype == otype {
                last = Some(id);
                if skip == 0 {
                    break;
                }
                skip -= 1;
            }
            at = o.next;
        }
        last
    }

    /// A random start that is not close to another player.
    pub fn random_start(&mut self, min_distance: i32, exclude: Option<usize>) -> Option<ObjId> {
        let starts: Vec<ObjId> =
            self.all_objects().into_iter().filter(|&o| self.objs[o].otype == self.start_type).collect();
        let mut found = None;
        for _ in 0..starts.len() {
            let start = starts[self.jrandom(starts.len() as i32) as usize];
            found = Some(start);
            let close = self.players.iter().enumerate().any(|(i, p)| {
                let Some(f) = p.focus.filter(|_| Some(i) != exclude) else { return false };
                let (f, s) = (&self.objs[f], &self.objs[start]);
                distance((f.x - s.x).abs(), (f.y - s.y).abs()) < min_distance
            });
            if !close {
                break;
            }
        }
        found
    }

    /// Puts the players at the start of the level.
    pub fn insert_players(&mut self) {
        for i in 0..self.players.len() {
            let Some(focus) = self.players[i].focus else { continue };
            let start = self.find_type(self.start_type, self.players[i].number);
            if let Some(s) = start {
                let (x, y) = (self.objs[s].x, self.objs[s].y);
                self.objs[focus].x = x;
                self.objs[focus].y = y;
            }
            self.add_object_after(focus, start);
        }
    }

    pub fn jrand(&mut self) -> i32 {
        let r = trig::random(self.rand_on);
        self.rand_on = self.rand_on.wrapping_add(1);
        r
    }

    pub fn jrandom(&mut self, below: i32) -> i32 {
        let r = self.jrand();
        if below == 0 {
            0
        } else {
            r % below
        }
    }
}

/// The original's quick stand-in for a square root.
pub fn distance(dx: i32, dy: i32) -> i32 {
    dx + dy - (dx.min(dy) >> 1)
}

fn squared(o: &Object, x: i32, y: i32) -> i32 {
    let (dx, dy) = (o.x - x, o.y - y);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}
