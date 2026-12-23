//! The player's character: the legs that walk, climb and use special powers, and the top half that
//! aims and shoots. Follows `cop.cpp`.

use crate::engine::Engine;
use crate::keys;
use crate::lisp::{Node, NIL, V};
use crate::object::*;
use crate::trig;

// What `fire_object` shoots.
const LASER: i32 = 10;
const GRENADE: i32 = 2;
const ROCKET: i32 = 3;
const PLASMA: i32 = 4;
const FIREBOMB: i32 = 5;
const DFRIS: i32 = 6;
const LSABER: i32 = 7;

/// Where the end of the gun is in each frame, seen from the character's feet.
#[rustfmt::skip]
const SMALL_GUN: [(i32, i32); 24] = [
    (17, 20), (17, 23), (17, 28), (15, 33), (11, 39), (7, 43), (-3, 44), (-10, 42),
    (-16, 39), (-20, 34), (-20, 28), (-20, 25), (-19, 20), (-19, 16), (-16, 14), (-14, 11),
    (-11, 9), (-7, 8), (-3, 8), (2, 8), (6, 9), (10, 10), (14, 13), (16, 15),
];

#[rustfmt::skip]
const LARGE_GUN: [(i32, i32); 24] = [
    (18, 25), (17, 30), (15, 34), (14, 36), (10, 39), (7, 41), (4, 42), (-3, 41),
    (-8, 39), (-11, 37), (-14, 33), (-16, 30), (-18, 25), (-17, 21), (-14, 17), (-11, 15),
    (-7, 13), (-4, 12), (3, 12), (9, 12), (12, 15), (14, 16), (15, 18), (16, 21),
];

// The variables of the player's character, in the order in which `people.lsp` lists them.
pub const IN_CLIMBING_AREA: usize = 0;
pub const SPECIAL_POWER: usize = 4;
pub const USED_SPECIAL_POWER: usize = 5;
const LAST1_X: usize = 6;
const LAST1_Y: usize = 7;
const LAST2_X: usize = 8;
pub const R_RAMP: usize = 11;
pub const IS_TELEPORTING: usize = 14;
const JUST_FIRED: usize = 15;

// Those of the top half.
const POINT_ANGLE: usize = 0;
const FIRE_DELAY: usize = 1;
const TOP_JUST_FIRED: usize = 2;

pub const FAST_POWER: i32 = 1;
pub const FLY_POWER: i32 = 2;
pub const SNEAKY_POWER: i32 = 3;
pub const HEALTH_POWER: i32 = 4;

// Those of a laser shot.
const SHOT_SPEED: usize = 0;
const SHOT_ANGLE: usize = 1;
const SHOT_LAST_X: usize = 2;
const SHOT_LAST_Y: usize = 3;
const SHOT_LIFETIME: usize = 6;

fn angle_between(a: i32, b: i32) -> i32 {
    let d = (a - b).abs();
    if d < 180 {
        d
    } else {
        360 - d
    }
}

impl Engine {
    /// A variable of an object's type by its place. The engine knows the order in the scripts.
    #[inline]
    pub fn lvar(&self, id: ObjId, i: usize) -> i32 {
        self.objs[id].lvars.get(i).copied().unwrap_or(0)
    }

    #[inline]
    pub fn set_lvar(&mut self, id: ObjId, i: usize, value: i32) {
        if let Some(v) = self.objs[id].lvars.get_mut(i) {
            *v = value;
        }
    }

    // ---- the top half --------------------------------------------------------------------------

    /// Points the gun at the mouse.
    pub fn top_ai(&mut self) -> V {
        let t = self.lisp.known.t;
        let o = self.cur;
        let Some(&legs) = self.objs[o].objs.first() else { return t };
        let Some(p) = self.player_of(legs) else { return t };
        if self.players[p].freeze_time != 0 {
            return t;
        }
        self.objs[o].direction = 1;

        let (px, py) = (self.players[p].pointer_x, self.players[p].pointer_y);
        let x = self.objs[legs].x + if self.objs[legs].direction < 0 { 4 } else { 0 };
        let y = self.objs[legs].y;
        let otype = self.objs[o].otype as i32;
        let large = [self.s.dfris_top, self.s.rocket_top, self.s.bfg_top].contains(&otype);
        let gun = if large { &LARGE_GUN } else { &SMALL_GUN };
        let (iy, ix) = (gun[0].1, gun[6].0);

        // Which of the frames points best to where the mouse is?
        let want = trig::atan2(y - iy - py, px - x - ix);
        let mut best = (0, 200);
        for (i, g) in gun.iter().enumerate() {
            let d = angle_between(trig::atan2(g.1 - iy, g.0 - ix), want);
            if d < best.1 {
                best = (i, d);
            }
        }
        let g = gun[best.0];
        // With the mouse close to the character, shoot where the gun points and not through the mouse.
        let angle = if (y - g.1 - py).abs() < 45 && (px - x + g.0).abs() < 40 {
            trig::atan2(g.1 - iy, g.0 - ix)
        } else {
            trig::atan2(y - g.1 - py, px - (x + g.0))
        };
        self.set_lvar(o, POINT_ANGLE, angle);

        let h = self.picture_size(legs).1;
        self.objs[o].x = self.objs[legs].x;
        self.objs[o].y = y + 29 - h;
        self.rand_on = self.rand_on.wrapping_add(angle as u16);
        self.objs[o].frame = best.0 as i16;

        let delay = self.lvar(o, FIRE_DELAY);
        if delay != 0 {
            self.set_lvar(o, FIRE_DELAY, delay - 1);
        }
        let weapon = self.players[p].current_weapon;
        if let Some(&otype) = self.weapon_types.get(weapon as usize) {
            self.objs[o].otype = otype;
            let vars = self.type_of(o).total_vars;
            if self.objs[o].lvars.len() < vars {
                self.objs[o].lvars.resize(vars, 0);
            }
        }
        t
    }

    /// Where the end of the player's gun is.
    pub fn gun_tip(&self, legs: ObjId) -> Option<(i32, i32)> {
        let o = &self.objs[legs];
        let top = self.objs.get(*o.objs.first()?)?;
        let gun = if top.otype as i32 == self.s.rocket_top { &LARGE_GUN } else { &SMALL_GUN };
        let end = gun[(top.frame.max(0) as usize).min(23)];
        Some((o.x + if o.direction < 0 { 4 } else { 0 } + end.0, o.y - end.1))
    }

    /// Shoots from the end of the gun, or from where a wall stops the gun.
    fn fire_weapon(&mut self, o: ObjId, shot: i32, target: Option<ObjId>, angle: i32, gun: &[(i32, i32); 24]) -> bool {
        let Some(&legs) = self.objs[o].objs.first() else { return false };
        let (old_x, old_y) = (self.objs[legs].x, self.objs[legs].y);
        let x = old_x + if self.objs[legs].direction < 0 { 4 } else { 0 };
        let end = gun[(self.objs[o].frame.max(0) as usize).min(23)];
        let (mut x2, mut y2) = (x + end.0, old_y - end.1);
        self.objs[legs].x = x;
        self.objs[legs].y = y2;
        let fire_y = y2;
        self.foreground_intersect(x, fire_y, &mut x2, &mut y2);
        self.boundary_setback(Some(legs), x, fire_y, &mut x2, &mut y2, true);
        self.objs[o].x = x2;

        let who = self.lisp.obj(Some(legs));
        let numbers = [shot, x2, y2, angle].map(|n| self.lisp.num(n));
        let target = self.lisp.obj(target);
        self.call_named("fire_object", &[who, numbers[0], numbers[1], numbers[2], numbers[3], target]);
        self.set_lvar(o, TOP_JUST_FIRED, 1);
        self.set_lvar(legs, JUST_FIRED, 1);
        self.objs[legs].x = old_x;
        self.objs[legs].y = old_y;
        true
    }

    /// Is this a call to shoot? The arguments have not been evaluated yet.
    fn wants_fire(&self, args: V) -> bool {
        self.lisp.as_symbol(self.car(args)).is_some_and(|s| &*self.lisp.sym(s).name == "FIRE")
    }

    /// What the weapons have in common: returns by how much the ammunition changes.
    fn use_weapon(&mut self, args: V, delay: i32, shoot: impl FnOnce(&mut Engine, ObjId) -> bool) -> V {
        if !self.wants_fire(args) {
            return NIL;
        }
        let o = self.cur;
        let mut used = 0;
        if self.lvar(o, FIRE_DELAY) == 0 {
            let ammo = self.eval_num(self.lisp.cadr(args));
            if ammo != 0 {
                self.set_lvar(o, FIRE_DELAY, delay);
                used = -(shoot(self, o) as i32);
            }
        }
        self.lisp.num(used)
    }

    pub fn laser_ufun(&mut self, args: V) -> V {
        if !self.wants_fire(args) {
            return NIL;
        }
        let o = self.cur;
        let mut used = 0;
        if self.lvar(o, FIRE_DELAY) == 0 {
            // The laser still works without ammunition, only slower.
            let ammo = self.eval_num(self.lisp.cadr(args));
            self.set_lvar(o, FIRE_DELAY, if ammo != 0 { 3 } else { 5 });
            let angle = self.lvar(o, POINT_ANGLE);
            if self.fire_weapon(o, LASER, None, angle, &SMALL_GUN) && ammo != 0 {
                used = -1;
            }
        }
        self.lisp.num(used)
    }

    pub fn top_ufun(&mut self, args: V) -> V {
        self.use_weapon(args, 6, |e, o| {
            let otype = e.objs[o].otype as i32;
            let shot = if otype == e.s.grenade_top {
                GRENADE
            } else if otype == e.s.firebomb_top {
                FIREBOMB
            } else if otype == e.s.dfris_top {
                DFRIS
            } else {
                LASER
            };
            let angle = e.lvar(o, POINT_ANGLE);
            e.fire_weapon(o, shot, None, angle, &SMALL_GUN)
        })
    }

    pub fn plaser_ufun(&mut self, args: V) -> V {
        self.use_weapon(args, 2, |e, o| {
            let angle = e.lvar(o, POINT_ANGLE);
            e.fire_weapon(o, PLASMA, None, angle, &SMALL_GUN)
        })
    }

    pub fn lsaber_ufun(&mut self, args: V) -> V {
        self.use_weapon(args, 1, |e, o| {
            let angle = e.lvar(o, POINT_ANGLE) + (e.level.tick & 7) as i32 - 8;
            e.fire_weapon(o, LSABER, None, angle, &SMALL_GUN)
        })
    }

    /// Rockets go after the closest enemy.
    pub fn player_rocket_ufun(&mut self, args: V) -> V {
        self.use_weapon(args, 6, |e, o| {
            let legs = e.objs[o].objs.first().copied();
            let (x, y) = (e.objs[o].x, e.objs[o].y);
            let mut target = (None, 0xfff_ffff);
            for p in e.active_objects() {
                let other = &e.objs[p];
                let (xd, yd) = ((other.x - x).abs(), (other.y - y).abs());
                let bad = e.bad_guys.get(other.otype as usize).copied().unwrap_or(false);
                if xd >= 160 || yd >= 130 || !bad || Some(p) == legs || other.targetable == 0 {
                    continue;
                }
                let own = other.otype as i32 == e.s.rocket && legs.is_some() && other.objs.first().copied() == legs;
                let d = xd * xd + yd * yd;
                if !own && d < target.1 {
                    target = (Some(p), d);
                }
            }
            let angle = e.lvar(o, POINT_ANGLE);
            e.fire_weapon(o, ROCKET, target.0, angle, &LARGE_GUN)
        })
    }

    // ---- the legs ------------------------------------------------------------------------------

    fn player_move(&mut self, o: ObjId, xm: i32, ym: i32, but: i32) -> i32 {
        if self.lvar(o, IN_CLIMBING_AREA) != 0 {
            return self.climb_handler(o, xm, ym, but);
        }
        if self.objs[o].state as i32 == self.s.climbing {
            self.objs[o].gravity = 1;
            self.set_state(o, RUN_JUMP_FALL, 1);
        }
        self.next_picture(o);
        self.mover(o, xm, ym, but)
    }

    fn undo_special_power(&mut self, o: ObjId) {
        match self.lvar(o, SPECIAL_POWER) {
            SNEAKY_POWER => {
                let used = self.lvar(o, USED_SPECIAL_POWER);
                if used > 0 {
                    self.set_lvar(o, USED_SPECIAL_POWER, used - 1);
                }
            }
            FAST_POWER => self.set_lvar(o, USED_SPECIAL_POWER, 0),
            _ => {}
        }
    }

    fn do_special_power(&mut self, o: ObjId, xm: i32, ym: i32, but: i32) {
        match self.lvar(o, SPECIAL_POWER) {
            FLY_POWER => {
                let x = self.objs[o].x - 10 * self.objs[o].direction as i32;
                let y = self.objs[o].y + self.jrand() % 5;
                let cloud = self.create(self.s.cloud as u16, x, y, false, 0);
                self.add_object(cloud);
                self.set_state(o, RUN_JUMP, 1);
                let legs = &mut self.objs[o];
                legs.gravity = 1;
                legs.yacel = 0;
                if legs.yvel > 0 {
                    legs.yvel /= 2;
                }
                legs.yvel -= if ym < 0 { 3 } else { 2 };
                let (x, y) = (legs.x, legs.y);
                self.play_sound(self.s.fly_snd, 32, x, y);
            }
            FAST_POWER => {
                let (x, y, old_yvel) = (self.objs[o].x, self.objs[o].y, self.objs[o].yvel);
                if self.level.tick % 16 == 0 {
                    self.play_sound(self.s.speed_snd, 100, x, y);
                }
                self.set_lvar(o, USED_SPECIAL_POWER, 1);
                self.set_lvar(o, LAST1_X, x);
                self.set_lvar(o, LAST1_Y, y);
                let in_area = self.lvar(o, IN_CLIMBING_AREA);
                self.player_move(o, xm, ym, but);
                let yvel = self.objs[o].yvel;
                if ym < 0 && old_yvel == 0 && yvel < 0 {
                    // Just jumped, so make it higher.
                    self.objs[o].yvel = yvel + yvel / 3;
                }
                self.set_lvar(o, IN_CLIMBING_AREA, in_area);
                // Sic: the original writes both into the same variable.
                self.set_lvar(o, LAST2_X, self.objs[o].y);
            }
            SNEAKY_POWER => {
                let used = self.lvar(o, USED_SPECIAL_POWER);
                if used < 15 {
                    self.set_lvar(o, USED_SPECIAL_POWER, used + 1);
                }
            }
            _ => {}
        }
    }

    fn climb_handler(&mut self, o: ObjId, xm: i32, ym: i32, but: i32) -> i32 {
        // How far the player is from the top. A ladder sets this again for as long as they are on it.
        let from_top = self.lvar(o, IN_CLIMBING_AREA);
        self.set_lvar(o, IN_CLIMBING_AREA, 0);
        let Some(p) = self.player_of(o) else { return 0 };
        let state = self.objs[o].state as i32;

        if state == self.s.climb_off {
            if self.next_picture(o) {
                self.players[p].pan_y -= 4;
            } else {
                self.objs[o].y -= 28;
                self.players[p].pan_y += 28;
                self.players[p].last_y -= 28;
                self.set_state(o, STOPPED, 1);
            }
        } else if state == self.s.climb_on {
            if self.next_picture(o) {
                self.players[p].pan_y += 4;
            } else {
                self.set_state(o, self.s.climbing as u16, 1);
            }
        } else if state == self.s.climbing {
            if ym > 0 {
                let legs = &mut self.objs[o];
                legs.frame = if legs.frame == 0 { 8 } else { legs.frame - 1 };
                legs.y += 3;
            } else if ym < 0 {
                if from_top < 32 {
                    self.set_state(o, self.s.climb_off as u16, 1);
                } else {
                    if !self.next_picture(o) {
                        self.set_state(o, self.s.climbing as u16, 1);
                    }
                    self.objs[o].y -= 3;
                }
            }
            if xm != 0 {
                // Let go of the ladder if there is room.
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let (mut x2, mut y2) = (0, -20);
                self.try_move(o, x, y, &mut x2, &mut y2, 3);
                if y2 == -20 {
                    self.objs[o].gravity = 1;
                    if ym >= 0 {
                        self.set_state(o, RUN_JUMP_FALL, 1);
                    } else {
                        self.set_state(o, RUN_JUMP, 1);
                        self.objs[o].yvel = self.ability(o, Ability::JumpYvel);
                    }
                }
            }
        } else if ym > 0 && from_top < 10 {
            self.objs[o].y += 28;
            self.players[p].pan_y -= 28;
            self.players[p].last_y += 28;
            self.set_state(o, self.s.climb_on as u16, 1);
        } else if self.objs[o].yvel >= 0 && (ym > 0 || (ym < 0 && from_top > 8)) {
            self.set_state(o, self.s.climbing as u16, 1);
            let legs = &mut self.objs[o];
            legs.gravity = 0;
            legs.xvel = 0;
            legs.yvel = 0;
            legs.xacel = 0;
            legs.yacel = 0;
        } else {
            self.next_picture(o);
            return self.mover(o, xm, ym, but);
        }
        0
    }

    /// What the player's character does in one step.
    pub fn cop_mover(&mut self, xm: i32, ym: i32, but: i32) -> V {
        let o = self.cur;
        let player = self.player_of(o);
        if let Some(v) = player.map(|p| &mut self.players[p]).filter(|v| v.freeze_time != 0) {
            v.freeze_time -= 1;
            if but != 0 || v.key_down(keys::SPACE) || v.key_down(keys::ENTER) {
                v.freeze_time = 0;
            }
            return self.lisp.num(0);
        }

        let top = match self.objs[o].objs.first() {
            Some(&top) => top,
            None => {
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let top = self.create(self.s.mgun_top as u16, x, y, false, 0);
                self.add_object_after(top, Some(o));
                self.link_object(o, top);
                self.link_object(top, o);
                top
            }
        };
        if self.objs[o].yvel > 10 {
            // Terminal velocity.
            self.objs[o].yacel = 0;
            self.objs[o].yvel -= 1;
        }

        let mut ret = 0;
        match self.objs[o].aistate {
            0 => self.objs[o].aistate = 1,
            1 if self.objs[o].hp == 0 => {
                self.objs[o].aistate = 2;
                self.set_state(o, DEAD, 1);
            }
            1 => {
                let (hp, x, y, tick) = (self.objs[o].hp, self.objs[o].x, self.objs[o].y, self.level.tick);
                if (hp < 40 && tick % 16 == 0) || (hp < 15 && tick % 8 == 0) || (hp < 7 && tick % 4 == 0) {
                    self.play_sound(self.s.low_health_snd, 127, x, y);
                }
                if but & 1 != 0 {
                    self.do_special_power(o, xm, ym, but);
                } else {
                    self.undo_special_power(o);
                }
                ret = self.player_move(o, xm, ym, but);
                let h = self.picture_size(top).1;
                self.objs[top].x = self.objs[o].x;
                self.objs[top].y = self.objs[o].y + 29 - h;

                let state = self.objs[o].state as i32;
                let climbs = state == self.s.climbing || state == self.s.climb_off;
                if but & 2 != 0 && self.lvar(o, IS_TELEPORTING) == 0 && !climbs {
                    if let Some(p) = player {
                        let weapon = self.players[p].current_weapon;
                        let fire = self.lisp.sym_node("FIRE");
                        let ammo = self.lisp.num(self.players[p].weapon_total(weapon));
                        let args = self.lisp.list(&[fire, ammo]);
                        let used = self.run_fun(top, FUN_USER, args).unwrap_or(NIL);
                        let used = self.number(used);
                        self.add_ammo(p, weapon, used);
                    }
                }
            }
            3 => {
                if player.is_none_or(|p| self.players[p].key_down(keys::SPACE)) {
                    self.call_named("restart_player", &[]);
                    if let Some(p) = player {
                        self.reset_player(p);
                    }
                    self.objs[o].aistate = 0;
                } else {
                    let text = self.text("space_cont");
                    self.show_help(&text);
                }
            }
            _ => self.objs[o].aistate += 1,
        }
        self.lisp.num(ret)
    }

    pub fn add_ammo(&mut self, player: usize, weapon: i32, amount: i32) {
        let powerful = self.global("switch_to_powerful").is_some_and(V::truthy);
        self.players[player].add_ammo(weapon, amount, powerful);
    }

    /// Between its two corners, the player can climb.
    pub fn ladder_ai(&mut self) -> V {
        let o = self.cur;
        if let Some(&other) = self.objs[o].objs.first() {
            let (x1, y1) = (self.objs[o].x, self.objs[o].y);
            let (x2, y2) = (self.objs[other].x, self.objs[other].y);
            for i in 0..self.players.len() {
                let Some(focus) = self.players[i].focus else { continue };
                let f = &self.objs[focus];
                if x1 <= f.x && y1 <= f.y && x2 >= f.x && y2 >= f.y {
                    let (y, state) = (f.y, f.state as i32);
                    if state == self.s.climbing {
                        self.objs[focus].x = (x1 + x2) / 2;
                    }
                    self.set_lvar(focus, IN_CLIMBING_AREA, y - y1);
                }
            }
        }
        self.lisp.known.t
    }

    // ---- drawing -------------------------------------------------------------------------------

    /// A number out of an array that a script has made.
    pub fn array_number(&self, name: &str, i: usize) -> i32 {
        let array = self.global(name).unwrap_or_default();
        let v = match self.lisp.node(array) {
            Node::Array(a) => a.get(i).copied().unwrap_or_default(),
            _ => NIL,
        };
        self.lisp.number(v).unwrap_or(0)
    }

    /// Draws a half of the player, bright for a moment after a shot.
    fn player_draw(&mut self, just_fired: usize, number: i32) {
        let o = self.cur;
        let fired = self.lvar(o, just_fired) != 0;
        self.set_lvar(o, just_fired, 0);
        let bright = self.s.bright_tint;
        if number == 0 {
            if fired {
                self.draw_tint(o, bright);
            } else {
                self.draw_plain(o);
            }
        } else {
            let tint = self.array_number("player_tints", number as usize);
            if fired {
                self.draw_double_tint(o, tint, bright);
            } else {
                self.draw_tint(o, tint);
            }
        }
    }

    pub fn top_draw(&mut self) {
        let o = self.cur;
        let Some(&legs) = self.objs[o].objs.first() else { return };
        if !matches!(self.objs[legs].state, STOPPED | RUNNING | RUN_JUMP | RUN_JUMP_FALL | END_RUN_JUMP) {
            return;
        }
        let old_y = self.objs[o].y;
        let h = self.picture_size(legs).1;
        let left = self.objs[legs].direction < 0;
        self.objs[o].x = self.objs[legs].x + if left { 4 } else { 0 };
        self.objs[o].y = self.objs[legs].y + 29 - h;

        let tint = self.objs[legs].tint;
        if self.lvar(legs, SPECIAL_POWER) == SNEAKY_POWER {
            match self.lvar(legs, USED_SPECIAL_POWER) {
                0 => self.player_draw(TOP_JUST_FIRED, tint),
                used @ 1..=14 => self.draw_trans(o, used, 16),
                _ => self.draw_predator(o),
            }
        } else {
            let tint = self.lisp.num(tint);
            self.call_named("player_draw", &[tint]);
        }
        self.objs[o].y = old_y;
        if left {
            self.objs[o].x -= 4;
        }
    }

    pub fn bottom_draw(&mut self) {
        let o = self.cur;
        let ramps = [0, 1, 2].map(|i| self.lvar(o, R_RAMP + i));
        if ramps != [0; 3] {
            // The flash when the player is hurt or finds something, as it fades.
            let ramps = ramps.map(|r| if r > 7 { r - 7 } else { 0 });
            for (i, r) in ramps.into_iter().enumerate() {
                self.set_lvar(o, R_RAMP + i, r);
            }
            self.palette_tint = ramps;
        }
        if self.objs[o].aistate == 0 {
            return;
        }

        let tint = self.objs[o].tint;
        let s = &self.s;
        let plain = [-1; 6];
        let (clothes, icon) = match self.lvar(o, SPECIAL_POWER) {
            HEALTH_POWER => (plain, s.health_image),
            FAST_POWER => {
                let states = [
                    s.fast_stopped,
                    s.fast_running,
                    s.fast_start_run_jump,
                    s.fast_run_jump,
                    s.fast_run_jump_fall,
                    s.fast_end_run_jump,
                ];
                (states, s.fast_image)
            }
            FLY_POWER => {
                let states = [
                    s.fly_stopped,
                    s.fly_running,
                    s.fly_start_run_jump,
                    s.fly_run_jump,
                    s.fly_run_jump_fall,
                    s.fly_end_run_jump,
                ];
                (states, s.fly_image)
            }
            SNEAKY_POWER => {
                let icon = s.sneaky_image;
                match self.lvar(o, USED_SPECIAL_POWER) {
                    0 => self.player_draw(JUST_FIRED, tint),
                    used @ 1..=14 => self.draw_trans(o, used, 16),
                    _ => self.draw_predator(o),
                }
                return self.draw_power_icon(o, icon);
            }
            _ => (plain, -1),
        };
        if self.lvar(o, SPECIAL_POWER) == FAST_POWER {
            self.call_named("draw_fast", &[]);
        }

        // With some powers the player wears other clothes.
        let old = self.objs[o].state;
        let known = [STOPPED, RUNNING, START_RUN_JUMP, RUN_JUMP, RUN_JUMP_FALL, END_RUN_JUMP];
        if let Some(i) = known.iter().position(|&k| k == old && clothes[0] >= 0) {
            self.objs[o].state = clothes[i] as u16;
        }
        self.player_draw(JUST_FIRED, tint);
        self.objs[o].state = old;
        self.draw_power_icon(o, icon);
    }

    // ---- other objects in the same file --------------------------------------------------------

    /// A laser shot.
    pub fn sgun_ai(&mut self) -> V {
        let o = self.cur;
        let life = self.lvar(o, SHOT_LIFETIME);
        if life == 0 {
            return NIL;
        }
        self.set_lvar(o, SHOT_LIFETIME, life - 1);
        self.set_lvar(o, SHOT_LAST_X, self.objs[o].x);
        self.set_lvar(o, SHOT_LAST_Y, self.objs[o].y);
        let speed = self.lvar(o, SHOT_SPEED) * 6 / 5;
        self.set_lvar(o, SHOT_SPEED, speed);

        let angle = self.lvar(o, SHOT_ANGLE);
        let xvel = trig::cos(angle).wrapping_mul(speed);
        let yvel = trig::sin(angle).wrapping_neg().wrapping_mul(speed);
        let shot = &mut self.objs[o];
        shot.xvel = xvel >> 16;
        shot.fxvel = (xvel >> 8) as u8;
        shot.yvel = yvel >> 16;
        shot.fyvel = (yvel >> 8) as u8;

        let exclude = self.objs[o].objs.first().copied();
        let (hit_wall, who) = self.bmove(o, exclude);
        let shielded = who.is_some_and(|w| {
            let switch = self.objs[w].objs.first();
            self.flag_of(w, CFLAG_UNACTIVE_SHIELD) && switch.is_some_and(|&s| self.objs[s].aistate == 0)
        });
        let hurts = !hit_wall && !shielded && who.is_some_and(|w| self.flag_of(w, CFLAG_HURTABLE));
        if !hit_wall && !shielded && !hurts {
            return self.lisp.known.t;
        }
        self.set_lvar(o, SHOT_LIFETIME, 0);
        let explosion = if hurts { self.s.explode3 } else { self.s.explode5 };
        // The first number goes to y: the original's compiler worked from right to left.
        let y = self.objs[o].y + self.jrand() % 4;
        let x = self.objs[o].x + self.jrand() % 4;
        let n = self.create(explosion as u16, x, y, false, 0);
        self.add_object(n);
        if let Some(w) = who.filter(|_| hurts) {
            let (x, y) = (self.objs[o].x, self.objs[o].y);
            let (px, py) = ((trig::cos(angle) * 10) >> 16, (trig::sin(angle) * 10) >> 16);
            self.do_damage(w, 5, Some(o), x, y, px, py);
        }
        self.lisp.known.t
    }

    /// Carries an object from one mover to the next.
    pub fn mover_ai(&mut self) -> V {
        let o = self.cur;
        if let [next, carried] = self.objs[o].objs[..] {
            if self.objs[o].aistate < 2 {
                self.unlink_object(o, carried);
                self.link_object(next, carried);
                self.objs[next].aistate = self.objs[next].aitype as u16;
            } else {
                self.objs[o].aistate -= 1;
                let (on, total) = (self.objs[o].aistate as i32, (self.objs[o].aitype as i32).max(1));
                let (x1, y1) = (self.objs[o].x, self.objs[o].y);
                let (x2, y2) = (self.objs[next].x, self.objs[next].y);
                self.objs[carried].x = x2 - (x2 - x1) * on / total;
                self.objs[carried].y = y2 - (y2 - y1) * on / total;
            }
        }
        self.lisp.known.t
    }

    /// Makes another one of its objects once the last one has gone away.
    pub fn respawn_ai(&mut self) -> V {
        let o = self.cur;
        if let Some(&last) = self.objs[o].objs.last() {
            let (x, y) = (self.objs[o].x, self.objs[o].y);
            if self.objs[last].x == x && self.objs[last].y == y {
                let fade = self.objs[last].fade_count;
                self.objs[last].fade_count = fade.saturating_sub(1);
                self.objs[o].aistate_time = 0;
            } else if self.objs[o].aistate_time as i32 > self.objs[o].xvel {
                let i = self.jrandom(self.objs[o].objs.len() as i32) as usize;
                let otype = self.objs[self.objs[o].objs[i]].otype;
                let n = self.create(otype, x, y, false, 0);
                self.add_object(n);
                self.link_object(o, n);
                self.objs[n].fade_count = 15;
                self.objs[o].aistate_time = 0;
            }
        }
        self.lisp.known.t
    }
}
