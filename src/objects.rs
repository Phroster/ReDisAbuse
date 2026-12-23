//! What objects do: physics, animation, damage and the calls into their scripts.
//! Follows `objects.cpp`.

use std::rc::Rc;

use crate::assets::AssetId;
use crate::engine::Engine;
use crate::image::Image;
use crate::items::Figure;
use crate::lisp::{Node, NIL, V};
use crate::object::*;

impl Engine {
    // ---- types ---------------------------------------------------------------------------------

    /// The type of an object. An object from a level that uses an unknown type gets an empty one.
    #[inline]
    pub fn type_of(&self, id: ObjId) -> Rc<CharType> {
        self.types.get(self.objs[id].otype as usize).unwrap_or(&self.no_type).clone()
    }

    #[inline]
    pub fn flag_of(&self, id: ObjId, flag: usize) -> bool {
        self.types.get(self.objs[id].otype as usize).is_some_and(|t| t.flag(flag))
    }

    #[inline]
    pub fn ability(&self, id: ObjId, a: Ability) -> i32 {
        self.types.get(self.objs[id].otype as usize).unwrap_or(&self.no_type).abil[a as usize]
    }

    pub fn type_name(&self, otype: u16) -> String {
        self.type_names.get(otype as usize).map_or(String::new(), |n| n.to_string())
    }

    pub fn has_sequence(&self, id: ObjId, state: u16) -> bool {
        self.types.get(self.objs[id].otype as usize).is_some_and(|t| t.has_sequence(state))
    }

    /// Runs one of the type's own functions, if it has it.
    pub fn run_fun(&mut self, id: ObjId, fun: usize, args: V) -> Option<V> {
        let f = self.types.get(self.objs[id].otype as usize)?.funs[fun]?;
        Some(self.call_for(id, f, args))
    }

    // ---- pictures ------------------------------------------------------------------------------

    /// The number of the frame that the object shows.
    pub fn frame_id(&self, id: ObjId) -> Option<AssetId> {
        let o = &self.objs[id];
        let t = self.types.get(o.otype as usize)?;
        let frames = t.sequence(o.state);
        frames.get(o.frame.max(0) as usize).or(frames.first()).copied()
    }

    #[inline]
    pub fn figure(&self, id: ObjId) -> Rc<Figure> {
        self.assets.figure(&self.files, self.frame_id(id).unwrap_or(u32::MAX))
    }

    pub fn total_frames(&self, id: ObjId) -> usize {
        let o = &self.objs[id];
        self.types.get(o.otype as usize).map_or(0, |t| t.sequence(o.state).len())
    }

    pub fn picture_size(&self, id: ObjId) -> (i32, i32) {
        let f = self.figure(id);
        (f.forward.w, f.forward.h)
    }

    /// The box that the object's picture covers: left, top, right and bottom, all inclusive.
    pub fn picture_space(&self, id: ObjId) -> (i32, i32, i32, i32) {
        let o = &self.objs[id];
        let f = self.figure(id);
        let Image { w, h, .. } = f.forward;
        let x1 = if o.direction > 0 { o.x - f.x_center } else { o.x - (w - f.x_center - 1) };
        (x1, o.y - h + 1, x1 + w - 1, o.y)
    }

    pub fn set_state(&mut self, id: ObjId, state: u16, frame_direction: i32) {
        let state = if self.has_sequence(id, state) { state } else { STOPPED };
        let o = &mut self.objs[id];
        o.state = state;
        o.frame = 0;
        if frame_direction != 1 {
            o.frame_dir = frame_direction as i8;
        }
        self.frame_advance(id);
    }

    /// Some frames move the character forward when they start.
    pub fn frame_advance(&mut self, id: ObjId) {
        let ad = self.figure(id).advance as i32;
        if ad != 0 && self.level.loaded {
            let o = &self.objs[id];
            let (x, y) = (o.x, o.y);
            let mut xv = if o.direction > 0 { ad } else { -ad };
            let mut yv = 0;
            self.try_move(id, x, y, &mut xv, &mut yv, 3);
            self.objs[id].x += xv;
        }
    }

    /// Goes on to the next frame. Returns false when the state has come to its end.
    pub fn next_picture(&mut self, id: ObjId) -> bool {
        let total = self.total_frames(id) as i16;
        let o = &mut self.objs[id];
        let more = if o.frame_dir > 0 {
            o.frame += 1;
            let more = o.frame < total;
            if !more {
                o.frame = 0;
            }
            more
        } else {
            o.frame -= 1;
            let more = o.frame >= 0;
            if !more {
                o.frame = (total - 1).max(0);
            }
            more
        };
        if !more {
            self.next_sequence(id);
        }
        self.frame_advance(id);
        more
    }

    fn next_sequence(&mut self, id: ObjId) {
        if self.run_fun(id, FUN_NEXT_STATE, NIL).is_some() {
            return;
        }
        let state = self.objs[id].state;
        match state {
            DIEING => self.set_state(id, DEAD, 1),
            END_RUN_JUMP => self.set_state(id, RUNNING, 1),
            DEAD | RUN_JUMP | RUN_JUMP_FALL | RUNNING => self.set_state(id, state, 1),
            START_RUN_JUMP => {
                let up = self.ability(id, Ability::JumpYvel);
                let along = self.ability(id, Ability::JumpXvel);
                let o = &mut self.objs[id];
                o.yvel = up;
                o.xvel = along * o.xvel.signum();
                o.xacel = 0;
                o.fxacel = 0;
                o.gravity = 1;
                self.set_state(id, RUN_JUMP, 1);
            }
            FLINCH_UP | FLINCH_DOWN if self.objs[id].gravity != 0 && self.has_sequence(id, END_RUN_JUMP) => {
                self.set_state(id, END_RUN_JUMP, 1);
            }
            _ => self.set_state(id, STOPPED, 1),
        }
    }

    // ---- making and changing objects -----------------------------------------------------------

    pub fn create(&mut self, otype: u16, x: i32, y: i32, skip_constructor: bool, aitype: i32) -> ObjId {
        let t = self.types.get(otype as usize).unwrap_or(&self.no_type).clone();
        let id = self.objs.insert(Object { otype, lvars: vec![0; t.total_vars], ..Object::default() });
        if !skip_constructor {
            self.set_defaults(id);
        }
        let o = &mut self.objs[id];
        (o.x, o.y, o.last_x, o.last_y) = (x, y, x, y);
        if aitype != 0 {
            o.aitype = aitype as u8;
        }
        if !skip_constructor {
            self.run_fun(id, FUN_CONSTRUCTOR, NIL);
        }
        id
    }

    pub fn set_defaults(&mut self, id: ObjId) {
        self.set_state(id, self.objs[id].state, 1);
        if (self.objs[id].otype as usize) < self.types.len() {
            let hp = self.ability(id, Ability::StartHp);
            if hp != 0 {
                self.objs[id].hp = hp as u16;
            }
        }
    }

    pub fn change_type(&mut self, id: ObjId, otype: u16) {
        let Some(t) = self.types.get(otype as usize).cloned() else { return };
        let o = &mut self.objs[id];
        o.lvars = vec![0; t.total_vars];
        o.otype = otype;
        self.run_fun(id, FUN_CONSTRUCTOR, NIL);
    }

    pub fn change_aitype(&mut self, id: ObjId, aitype: i32) {
        self.objs[id].aitype = aitype as u8;
        self.run_fun(id, FUN_CHANGE_TYPE, NIL);
    }

    /// Turns the object into another type. The original prepares a morphing effect as well, but no
    /// type on the disc has the picture that this needs.
    pub fn morph_into(&mut self, id: ObjId, otype: u16) {
        let Some(t) = self.types.get(otype as usize).cloned() else { return };
        let o = &mut self.objs[id];
        o.otype = otype;
        if o.lvars.len() < t.total_vars {
            o.lvars.resize(t.total_vars, 0);
        }
        self.set_state(id, STOPPED, 1);
    }

    pub fn link_object(&mut self, id: ObjId, other: ObjId) {
        if !self.objs.exists(other) || self.objs[id].objs.contains(&other) {
            return;
        }
        self.objs[other].flags |= FLAG_KNOWN;
        let (team, tint) = (self.objs[id].team, self.objs[id].tint);
        if team != -1 {
            self.set_team(other, team);
        }
        if tint != -1 {
            self.set_tint(other, tint);
        }
        self.objs[id].objs.push(other);
    }

    pub fn unlink_object(&mut self, id: ObjId, other: ObjId) {
        self.objs[id].objs.retain(|&o| o != other);
    }

    pub fn link_light(&mut self, id: ObjId, light: LightId) {
        if let Some(l) = self.light_mut(light) {
            l.known = true;
            if !self.objs[id].lights.contains(&light) {
                self.objs[id].lights.push(light);
            }
        }
    }

    pub fn set_tint(&mut self, id: ObjId, tint: i32) {
        self.objs[id].tint = tint;
        for other in self.objs[id].objs.clone() {
            self.objs[other].tint = tint;
        }
    }

    pub fn set_team(&mut self, id: ObjId, team: i32) {
        self.objs[id].team = team;
        for other in self.objs[id].objs.clone() {
            self.objs[other].team = team;
        }
    }

    // ---- variables from the scripts ------------------------------------------------------------

    /// Where the current object keeps one of its type's variables.
    fn local_var(&mut self, number: u16) -> Option<usize> {
        let t = self.type_of(self.cur);
        match t.vars.get(number as usize) {
            Some(Some(_)) => Some(t.var_index[number as usize]),
            _ => {
                let name = self
                    .types
                    .iter()
                    .find_map(|t| t.vars.get(number as usize).copied().flatten())
                    .map_or(String::new(), |s| self.lisp.name(s).to_string());
                self.script_error(&format!("variable {name} does not exist for this class"));
                None
            }
        }
    }

    pub fn object_var(&mut self, number: u16) -> i32 {
        let i = self.local_var(number);
        i.and_then(|i| self.objs[self.cur].lvars.get(i).copied()).unwrap_or(0)
    }

    pub fn set_object_var(&mut self, number: u16, value: i32) {
        if let Some(i) = self.local_var(number) {
            if let Some(v) = self.objs[self.cur].lvars.get_mut(i) {
                *v = value;
            }
        }
    }

    // ---- damage --------------------------------------------------------------------------------

    pub fn add_hp(&mut self, id: ObjId, amount: i32) {
        if self.objs[id].controller.is_some_and(|p| self.players[p].god) {
            return;
        }
        let max = self.global_number("max_hp", 200);
        let o = &mut self.objs[id];
        o.hp = (o.hp as i32 + amount).max(0).min(max) as u16;
    }

    pub fn add_power(&mut self, id: ObjId, amount: i32) {
        let max = self.global_number("max_power", 999);
        let o = &mut self.objs[id];
        o.mp = (o.mp as i32 + amount).max(0).min(max) as u16;
    }

    /// Only players can attack, or be attacked, unless the type says that it hurts everyone.
    pub fn can_hurt(&self, id: ObjId, who: ObjId) -> bool {
        let (o, w) = (&self.objs[id], &self.objs[who]);
        self.flag_of(who, CFLAG_HURTABLE)
            && (o.team == -1 || o.team != w.team)
            && (o.controller.is_some() || w.controller.is_some() || self.flag_of(id, CFLAG_HURT_ALL))
    }

    /// Deals damage by way of the object's own `damage_fun`, if it has one.
    #[allow(clippy::too_many_arguments)]
    pub fn do_damage(&mut self, id: ObjId, amount: i32, from: Option<ObjId>, hx: i32, hy: i32, px: i32, py: i32) {
        let team = self.objs[id].team;
        if team != -1 && from.is_some_and(|f| self.objs[f].team == team) {
            return;
        }
        if self.type_of(id).funs[FUN_DAMAGE].is_some() {
            let amount = self.lisp.num(amount);
            let who = self.lisp.obj(from);
            let rest = [hx, hy, px, py].map(|n| self.lisp.num(n));
            let args = self.lisp.list(&[amount, who, rest[0], rest[1], rest[2], rest[3]]);
            self.run_fun(id, FUN_DAMAGE, args);
        } else {
            self.damage(id, amount, from, px, py);
        }
    }

    /// What damage does by default.
    pub fn damage(&mut self, id: ObjId, amount: i32, from: Option<ObjId>, push_x: i32, push_y: i32) {
        if !self.flag_of(id, CFLAG_HURTABLE) || !self.objs[id].alive() {
            return;
        }
        self.add_hp(id, -amount);
        self.objs[id].flags |= FLAG_JUST_HIT;
        self.do_flinch(id);

        let o = &mut self.objs[id];
        o.xvel = o.xvel.wrapping_add(push_x);
        if push_y < 0 && o.gravity == 0 {
            o.gravity = 1;
        }
        o.yvel = o.yvel.wrapping_add(push_y);

        // Keep the score.
        let (Some(victim), 0) = (o.controller, o.hp) else { return };
        let Some(from) = from else { return };
        if let Some(p) = self.objs[from].controller {
            self.players[p].kills += 1;
        } else if let Some(&owner) = self.objs[from].objs.first() {
            match self.objs[owner].controller {
                Some(p) if p != victim => self.players[p].kills += 1,
                _ => self.players[victim].kills -= 1,
            }
        }
    }

    pub fn do_flinch(&mut self, id: ObjId) {
        if self.jrandom(2) != 0 && self.has_sequence(id, FLINCH_DOWN) {
            self.set_state(id, FLINCH_DOWN, 1);
        } else if self.has_sequence(id, FLINCH_UP) {
            self.set_state(id, FLINCH_UP, 1);
        }
    }

    // ---- moving --------------------------------------------------------------------------------

    /// Lets the object think. Returns false when it wants to be deleted.
    pub fn decide(&mut self, id: ObjId) -> bool {
        let old = self.objs[id].aistate;
        let Some(ret) = self.run_fun(id, FUN_AI, NIL) else {
            self.move_object(id, 0, 0, 0);
            return true;
        };
        if self.objs.exists(id) {
            let o = &mut self.objs[id];
            o.aistate_time = if o.aistate != old { 0 } else { o.aistate_time.wrapping_add(1) };
        }
        ret.truthy()
    }

    /// Shortens a move to what is possible from (x, y). `checks` 1 looks at the feet, 2 at the head.
    /// Returns the object in the way.
    pub fn try_move(&mut self, id: ObjId, x: i32, y: i32, xv: &mut i32, yv: &mut i32, checks: i32) -> Option<ObjId> {
        if *xv == 0 && *yv == 0 {
            return None;
        }
        let stoppable = self.flag_of(id, CFLAG_STOPPABLE);
        let (mut feet, mut head) = (None, None);
        if checks & 1 != 0 {
            let (mut x2, mut y2) = (x.wrapping_add(*xv), y.wrapping_add(*yv));
            self.foreground_intersect(x, y, &mut x2, &mut y2);
            feet = self.boundary_setback(Some(id), x, y, &mut x2, &mut y2, stoppable);
            *xv = x2 - x;
            *yv = y2 - y;
        }
        if checks & 2 != 0 {
            let top = y - self.picture_size(id).1 + 1;
            let (mut x2, mut y2) = (x.wrapping_add(*xv), top.wrapping_add(*yv));
            self.foreground_intersect(x, top, &mut x2, &mut y2);
            // The other way round than at the feet. That is how the original has it.
            head = self.boundary_setback(Some(id), x, top, &mut x2, &mut y2, !stoppable);
            *xv = x2 - x;
            *yv = y2 - top;
        }
        head.or(feet)
    }

    fn add_acceleration(&mut self, id: ObjId) {
        let o = &mut self.objs[id];
        let (fxa, fya) = (o.sfxacel(), o.sfyacel());
        if o.xacel != 0 || o.yacel != 0 || fxa != 0 || fya != 0 {
            let fxv = o.sfxvel() + fxa;
            let fyv = o.sfyvel() + fya;
            o.xvel = o.xvel.wrapping_add(o.xacel).wrapping_add(fxv >> 8);
            o.yvel = o.yvel.wrapping_add(o.yacel).wrapping_add(fyv >> 8);
            o.fxvel = fxv as u8;
            o.fyvel = fyv as u8;
        }
    }

    /// The physics of things that fly. Returns `T` when nothing was hit, or a list that says what was.
    pub fn float_tick(&mut self, id: ObjId) -> V {
        if self.objs[id].hp == 0 && self.objs[id].state != DEAD {
            self.objs[id].xacel = 0;
            self.objs[id].fxacel = 0;
            if self.has_sequence(id, DIEING) {
                if self.objs[id].state != DIEING {
                    self.set_state(id, DIEING, 1);
                    self.objs[id].xvel = 0;
                }
            } else {
                self.objs[id].xvel = 0;
                self.objs[id].fxvel = 0;
                if !self.has_sequence(id, DEAD) {
                    return NIL;
                }
                self.set_state(id, DEAD, 1);
            }
        }

        let o = &mut self.objs[id];
        let fxv = o.sfxvel() + o.sfxacel();
        let fyv = o.sfyvel() + o.sfyacel();
        let xv = o.xvel.wrapping_add(o.xacel).wrapping_add(fxv >> 8);
        let yv = o.yvel.wrapping_add(o.yacel).wrapping_add(fyv >> 8);
        o.xvel = xv;
        o.yvel = yv;
        if fxv != o.sfxvel() || fyv != o.sfyvel() {
            o.fxvel = fxv as u8;
            o.fyvel = fyv as u8;
        }
        if fxv == 0 && fyv == 0 && xv == 0 && yv == 0 {
            return self.lisp.known.t;
        }

        let ffx = o.fx as i32 + o.sfxvel();
        let ffy = o.fy as i32 + o.sfyvel();
        let old_x = o.xvel.wrapping_add(ffx >> 8);
        let old_y = o.yvel.wrapping_add(ffy >> 8);
        o.fx = ffx as u8;
        o.fy = ffy as u8;
        let (x, y) = (o.x, o.y);
        let (mut nx, mut ny) = (old_x, old_y);
        let hit = self.try_move(id, x, y, &mut nx, &mut ny, 3);
        let o = &mut self.objs[id];
        o.x = x.wrapping_add(nx);
        o.y = y.wrapping_add(ny);
        if old_x == nx && old_y == ny {
            return self.lisp.known.t;
        }

        let (x, y) = (o.x, o.y);
        o.stop();
        let tile = self.last_tile_hit;
        let side = if old_x > 0 { BLOCKED_RIGHT } else { BLOCKED_LEFT };
        let end = if old_y > 0 { BLOCKED_DOWN } else { BLOCKED_UP };
        let blocked = if old_x == 0 {
            if old_y != 0 { end } else { 0 }
        } else if old_y == 0 {
            side
        } else {
            let mut ret = 0;
            let (mut tx, mut ty) = (old_x.signum(), 0);
            self.try_move(id, x, y, &mut tx, &mut ty, 3);
            if tx == 0 {
                ret |= side;
            }
            (tx, ty) = (0, old_y.signum());
            self.try_move(id, x, y, &mut tx, &mut ty, 3);
            if ty == 0 {
                ret |= end;
            }
            if ret == 0 { side | end } else { ret }
        };

        let blocked = self.lisp.num(blocked);
        if let Some(hit) = hit {
            let what = self.lisp.sym_node("object");
            let who = self.lisp.obj(Some(hit));
            self.lisp.list(&[blocked, what, who])
        } else {
            let what = self.lisp.sym_node("tile");
            let x = self.lisp.num(tile.0);
            let y = self.lisp.num(tile.1);
            self.lisp.list(&[blocked, what, x, y])
        }
    }

    /// The physics of things that walk and fall. Returns in which directions the object was blocked.
    pub fn tick(&mut self, id: ObjId) -> i32 {
        let mut blocked = 0;

        // Make sure that it does not fall through the floor.
        let (mut xt, mut yt) = (0, 2);
        let (x, y) = (self.objs[id].x, self.objs[id].y);
        self.try_move(id, x, y - 2, &mut xt, &mut yt, 1);
        let o = &mut self.objs[id];
        o.y = y - 2 + yt;
        o.flags &= !FLAG_JUST_BLOCKED;

        if o.gravity != 0 && !o.floating() {
            let fya = o.sfyacel() + if o.yacel >= 0 { 200 } else { -200 };
            o.yacel = o.yacel.wrapping_add(fya >> 8);
            o.fyacel = fya as u8;
        }
        self.add_acceleration(id);

        // What it wants to do, and how much of that is possible.
        let (old_vx, old_vy) = (self.objs[id].xvel, self.objs[id].yvel);
        if old_vx != 0 || old_vy != 0 {
            let checks = if old_vy <= 0 { 3 } else { 1 };
            let (mut xv, mut yv) = (old_vx, old_vy);
            let (x, y) = (self.objs[id].x, self.objs[id].y);
            let hit = self.try_move(id, x, y, &mut xv, &mut yv, checks);
            let o = &mut self.objs[id];
            o.xvel = xv;
            o.yvel = yv;
            o.x = x.wrapping_add(xv);
            o.y = y.wrapping_add(yv);

            if hit.is_some() && self.flag_of(id, CFLAG_STOPPABLE) {
                return BLOCKED_LEFT | BLOCKED_RIGHT;
            }
            if xv != old_vx || yv != old_vy {
                if self.objs[id].gravity != 0 {
                    blocked |= self.hit_in_the_air(id, old_vx, old_vy, checks);
                } else {
                    blocked = self.climb(id, old_vx, blocked);
                }
                let o = &mut self.objs[id];
                if o.xvel != old_vx && o.state != RUN_JUMP_FALL && o.state != END_RUN_JUMP {
                    o.xacel = 0;
                    o.fxacel = 0;
                }
            }
        }

        // When nothing holds it up any more, it falls.
        let o = &self.objs[id];
        if o.yacel == 0 && o.gravity == 0 {
            let (x, y) = (o.x, o.y);
            let (mut nvx, mut nvy) = (0, o.yvel + 12);
            self.try_move(id, x, y, &mut nvx, &mut nvy, 1);
            if nvy > 11 {
                if self.objs[id].state != RUN_JUMP_FALL {
                    if self.has_sequence(id, RUN_JUMP_FALL) {
                        self.set_state(id, RUN_JUMP_FALL, 1);
                    }
                    self.objs[id].gravity = 1;
                }
            } else if nvy != 0 {
                // A small step down, so let it walk down the hill.
                self.objs[id].y += nvy;
                blocked |= BLOCKED_DOWN;
            }
        }
        blocked
    }

    fn hit_in_the_air(&mut self, id: ObjId, old_vx: i32, old_vy: i32, checks: i32) -> i32 {
        let mut blocked = 0;
        // Make sure that it gets all of its fall.
        let (x, y, yvel) = (self.objs[id].x, self.objs[id].y, self.objs[id].yvel);
        let old_fall = old_vy - yvel;
        let (mut fall_x, mut fall) = (0, old_fall);
        self.try_move(id, x, y, &mut fall_x, &mut fall, checks);

        if old_vy > 0 && fall < old_fall {
            // It was falling and has hit the ground.
            blocked |= BLOCKED_DOWN;
            if self.objs[id].xvel == 0 && self.has_sequence(id, END_RUN_JUMP) {
                self.objs[id].xvel = old_vx;
                self.set_state(id, END_RUN_JUMP, 1);
            } else {
                self.set_state(id, STOPPED, 1);
            }
            if self.objs[id].state == RUN_JUMP_FALL {
                if self.has_sequence(id, RUNNING) {
                    self.set_state(id, RUNNING, 1);
                } else {
                    self.objs[id].stop_x();
                    self.set_state(id, STOPPED, 1);
                }
            } else {
                let o = &mut self.objs[id];
                o.yacel = 0;
                o.fyacel = 0;
                o.yvel = 0;
                o.fyvel = 0;
                o.gravity = 0;
            }
        } else {
            let side = if old_vx < 0 { BLOCKED_LEFT } else { BLOCKED_RIGHT };
            if old_vy != 0 {
                // Was it the side that stopped it, or only up or down?
                let (mut test_x, mut test_y) = (if old_vx < 0 { -1 } else { 1 }, 0);
                let (x, y) = (self.objs[id].x, self.objs[id].y);
                self.try_move(id, x, y, &mut test_x, &mut test_y, checks);
                blocked |= if test_x == 0 {
                    side
                } else if old_vy < 0 {
                    BLOCKED_UP
                } else {
                    BLOCKED_DOWN
                };
            } else {
                blocked |= side;
            }
            let o = &mut self.objs[id];
            o.xvel = 0;
            o.fxvel = 0;
            o.yvel = o.yvel.wrapping_add(fall);
        }
        self.objs[id].y += fall;
        blocked
    }

    /// Walking into something: see whether it is a slope that can be climbed.
    fn climb(&mut self, id: ObjId, old_vx: i32, mut blocked: i32) -> i32 {
        let (old_x, old_y) = (self.objs[id].x, self.objs[id].y);

        // First a little up, to get over the corners of the tiles, and then along at 45 degrees.
        let (mut cx, mut cy) = (0, -5);
        self.try_move(id, old_x, old_y, &mut cx, &mut cy, 3);
        self.objs[id].y += cy;
        cx = old_vx - self.objs[id].xvel;
        cy = -cx.abs();
        let y = self.objs[id].y;
        self.try_move(id, old_x, y, &mut cx, &mut cy, 3);

        if cx != 0 {
            blocked &= !(BLOCKED_LEFT | BLOCKED_RIGHT);
            let o = &mut self.objs[id];
            o.x += cx;
            o.y += cy;
            o.xvel += cx;
            o.yvel = 0;
            o.fyvel = 0;
            // Now put it back on the ground.
            let (x, y) = (o.x, o.y);
            cy = cx.abs() + 5;
            cx = 0;
            self.try_move(id, x, y, &mut cx, &mut cy, 1);
            self.objs[id].y += cy;
        } else {
            blocked |= if old_vx < 0 { BLOCKED_LEFT } else { BLOCKED_RIGHT };
            self.set_state(id, STOPPED, 1);
            self.objs[id].x = old_x;
            self.objs[id].y = old_y;
        }
        blocked
    }

    /// Moves the object as its player or its script wants, by way of its own `move_fun` if it has one.
    pub fn move_object(&mut self, id: ObjId, cx: i32, cy: i32, button: i32) -> i32 {
        if self.type_of(id).funs[FUN_MOVER].is_some() {
            let args = self.lisp.num_list(&[cx, cy, button]);
            let ret = self.run_fun(id, FUN_MOVER, args).unwrap_or(NIL);
            match self.lisp.node(ret) {
                Node::Num(n) => *n,
                _ => {
                    self.script_error("a mover function has to return a number");
                    0
                }
            }
        } else {
            self.mover(id, cx, cy, button)
        }
    }

    /// How a walking character moves by default.
    pub fn mover(&mut self, id: ObjId, mut cx: i32, mut cy: i32, _button: i32) -> i32 {
        if self.objs[id].hp == 0 {
            return self.tick(id);
        }
        if matches!(self.objs[id].state, FLINCH_UP | FLINCH_DOWN) {
            (cx, cy) = (0, 0);
        }
        let run_speed = self.ability(id, Ability::RunTopSpeed);
        let jump_speed = self.ability(id, Ability::JumpTopSpeed);
        let start = self.ability(id, Ability::StartAccel);

        if cx != 0 {
            let state = self.objs[id].state;
            if state == STOPPED {
                if self.has_sequence(id, RUNNING) {
                    let o = &mut self.objs[id];
                    if cx > 0 {
                        o.direction = 1;
                        o.xvel = run_speed;
                    } else {
                        // Sic: to the left it is the acceleration.
                        o.direction = -1;
                        o.xacel = -run_speed;
                    }
                    self.set_state(id, RUNNING, 1);
                }
            } else if state == RUN_JUMP || state == RUN_JUMP_FALL {
                let o = &mut self.objs[id];
                o.direction = cx.signum() as i8;
                o.xacel = start * cx.signum();
            } else if (cx > 0) != (self.objs[id].direction > 0) {
                let o = &mut self.objs[id];
                o.direction = -o.direction;
            }
        } else if self.objs[id].gravity == 0 && self.objs[id].state != START_RUN_JUMP {
            let brake = self.ability(id, Ability::StopAccel);
            let o = &mut self.objs[id];
            if o.xvel != 0 {
                let against = -brake * o.xvel.signum();
                let after = o.xvel + against;
                if (o.xvel < 0 && after >= 0) || (o.xvel > 0 && after <= 0) {
                    o.stop_x();
                    self.set_state(id, STOPPED, 1);
                } else {
                    o.xacel = against;
                }
            } else {
                o.xacel = 0;
                o.fxacel = 0;
                if o.state == RUNNING {
                    self.set_state(id, STOPPED, 1);
                }
            }
        }

        if cy < 0 && !self.objs[id].floating() && self.objs[id].gravity == 0 {
            let up = self.ability(id, Ability::JumpYvel);
            self.objs[id].gravity = 1;
            self.objs[id].yvel = up;
            self.set_state(id, RUN_JUMP, 1);
            let o = &mut self.objs[id];
            if o.xvel != 0 {
                o.xvel = if o.direction > 0 { jump_speed } else { -jump_speed };
            }
            o.xacel = 0;
        }

        if self.objs[id].state == RUN_JUMP && self.objs[id].yvel > 0 {
            self.set_state(id, RUN_JUMP_FALL, 1);
        }
        if cx != 0 {
            self.objs[id].xacel = start * cx.signum();
        }

        // Keep to the top speed.
        let top = match self.objs[id].state {
            STOPPED | END_RUN_JUMP => self.ability(id, Ability::WalkTopSpeed),
            RUNNING => run_speed,
            RUN_JUMP | RUN_JUMP_FALL | START_RUN_JUMP => {
                if cx != 0 {
                    jump_speed
                } else {
                    0
                }
            }
            _ => 1000,
        };
        let o = &mut self.objs[id];
        if (o.xvel + o.xacel).abs() > top {
            o.xacel = if o.xacel < 0 { -top - o.xvel } else { top - o.xvel };
        }

        let (old_state, old_frame) = (o.state, o.frame);
        let blocked = self.tick(id);
        // Finish the start of a jump even when there is a wall in the way.
        if blocked == 0 && old_state == START_RUN_JUMP {
            self.set_state(id, old_state, 1);
            self.objs[id].frame = old_frame;
            self.next_picture(id);
        }
        blocked
    }

    /// Moves a bullet. Returns whether it hit something solid, and the object that it can hurt.
    pub fn bmove(&mut self, id: ObjId, exclude: Option<ObjId>) -> (bool, Option<ObjId>) {
        self.add_acceleration(id);
        let o = &self.objs[id];
        let (x, y) = (o.x, o.y);
        let nfx = o.fx as i32 + o.fxvel as i32;
        let nfy = o.fy as i32 + o.fyvel as i32;
        let want_x = x.wrapping_add(o.xvel).wrapping_add(nfx >> 8);
        let want_y = y.wrapping_add(o.yvel).wrapping_add(nfy >> 8);

        let (mut nx, mut ny) = (want_x, want_y);
        self.foreground_intersect(x, y, &mut nx, &mut ny);
        let hit = self.boundary_setback(exclude, x, y, &mut nx, &mut ny, true);
        let o = &mut self.objs[id];
        o.x = nx;
        o.y = ny;
        o.fx = nfx as u8;
        o.fy = nfy as u8;
        match hit {
            Some(h) if self.flag_of(h, CFLAG_HURTABLE) => (false, hit),
            Some(_) => (true, None),
            None => (nx != want_x || ny != want_y, None),
        }
    }
}
