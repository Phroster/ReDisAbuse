//! How the aliens think, and the sensors that notice the player. Follows `ant.cpp` and `sensor.cpp`.

use crate::engine::Engine;
use crate::lisp::{NIL, V};
use crate::object::*;
use crate::trig;

// What an alien is doing.
const START: u16 = 0;
const FALL_DOWN: u16 = 1;
const RUNS: u16 = 2;
const POUNCE_WAIT: u16 = 4;
const JUMP: u16 = 6;
const FIRE: u16 = 8;
const LANDING: u16 = 9;
const JUMP_ROOF: u16 = 12;
const ROOF_WALK: u16 = 13;
const CEIL_SHOOT: u16 = 14;
const HANGING: u16 = 15;
const HIDING: u16 = 16;

// Its variables.
const NEED_TO_DODGE: usize = 0;
const NO_SEE_TIME: usize = 1;
const HIDE_FLAG: usize = 2;

impl Engine {
    /// Who the enemies are after.
    pub fn target(&self, id: ObjId) -> ObjId {
        let target = if self.players.len() > 1 { self.attacker(id) } else { self.focus() };
        target.unwrap_or(ObjId::NONE)
    }

    /// Is there nothing solid between two points?
    fn can_see(&mut self, o: ObjId, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        let (mut nx, mut ny) = (x2, y2);
        self.foreground_intersect(x1, y1, &mut nx, &mut ny);
        if (nx, ny) != (x2, y2) {
            return false;
        }
        self.boundary_setback(Some(o), x1, y1, &mut nx, &mut ny, false);
        (nx, ny) == (x2, y2)
    }

    fn position(&self, id: ObjId) -> (i32, i32) {
        (self.objs[id].x, self.objs[id].y)
    }

    /// Screams when it sees the player for the first time, or again after a while.
    fn scream_check(&mut self, o: ObjId, b: ObjId) {
        let ((x, y), (bx, by)) = (self.position(o), self.position(b));
        let unseen = self.lvar(o, NO_SEE_TIME);
        if self.can_see(o, x, y, bx, by) {
            if unseen == 0 || unseen > 20 {
                self.play_sound(self.s.ascream_snd, 127, x, y);
            }
            self.set_lvar(o, NO_SEE_TIME, 1);
        } else {
            self.set_lvar(o, NO_SEE_TIME, unseen + 1);
        }
    }

    fn ant_congestion(&self, o: ObjId) -> bool {
        let (x, otype) = (self.objs[o].x, self.objs[o].otype);
        self.active_objects().into_iter().any(|d| {
            let d = &self.objs[d];
            // Sic: the original compares its x with the other one's y.
            d.otype == otype && (x - d.x).abs() < 30 && (x - d.y).abs() < 20
        })
    }

    /// Jumps out of the way, onto the ceiling if there is one.
    fn ant_dodge(&mut self, o: ObjId) -> bool {
        if self.lvar(o, NEED_TO_DODGE) != 1 {
            return false;
        }
        self.set_lvar(o, NEED_TO_DODGE, 0);
        if self.jrand() % 2 == 0 {
            self.set_state(o, STOPPED, 1);
            let (x, y) = self.position(o);
            if !self.can_see(o, x, y, x, y - 120) {
                let ant = &mut self.objs[o];
                ant.yvel = -17;
                ant.xvel = 0;
                ant.aistate = JUMP_ROOF;
                self.ant_ai();
            } else {
                let ant = &mut self.objs[o];
                ant.yvel = -12;
                ant.xvel = if ant.direction > 0 { 22 } else { -22 };
                ant.aistate = JUMP;
            }
        }
        true
    }

    fn difficulty_is(&self, name: &str) -> bool {
        let now = self.global("difficulty").and_then(|v| self.lisp.as_symbol(v));
        now.is_some_and(|s| &*self.lisp.sym(s).name == name)
    }

    fn alien_wait_time(&self) -> i32 {
        if self.difficulty_is("easy") {
            6
        } else if self.difficulty_is("medium") {
            4
        } else if self.difficulty_is("hard") {
            2
        } else {
            1
        }
    }

    /// Shoots at where the player is going to be.
    fn fire_at_player(&mut self, o: ObjId, b: ObjId) {
        let (x, y) = self.position(o);
        let fire_x = x + if self.objs[o].direction > 0 { 15 } else { -15 };
        let fire_y = y - 15;
        let target = &self.objs[b];
        let to_x = target.x + target.xvel * 8;
        let to_y = target.y - 15 + target.yvel * 2;
        if self.can_see(o, x, y, fire_x, fire_y) && self.can_see(o, fire_x, fire_y, to_x, to_y) {
            let angle = trig::atan2(fire_y - to_y, to_x - fire_x);
            let who = self.lisp.obj(Some(o));
            let shot = self.objs[o].aitype as i32;
            let n = [shot, fire_x, fire_y, angle].map(|n| self.lisp.num(n));
            let target = self.lisp.obj(Some(b));
            self.call_named("fire_object", &[who, n[0], n[1], n[2], n[3], target]);
            self.set_state(o, self.s.weapon_fire as u16, 1);
        }
    }

    /// Should an alien on the ceiling let itself fall?
    fn ant_falls(&self, o: ObjId) -> bool {
        if let Some(&switch) = self.objs[o].objs.first() {
            return self.objs[switch].aistate != 0;
        }
        let ((x, y), (bx, by)) = (self.position(o), self.position(self.target(o)));
        (bx - x).abs() < 130 && y < by
    }

    pub fn ant_ai(&mut self) -> V {
        let t = self.lisp.known.t;
        let o = self.cur;
        if self.objs[o].hp == 0 {
            if self.objs[o].state == DEAD {
                return NIL;
            }
            self.set_state(o, DEAD, 1);
            return t;
        }
        if matches!(self.objs[o].state, FLINCH_UP | FLINCH_DOWN) {
            self.next_picture(o);
            return t;
        }

        match self.objs[o].aistate {
            START => {
                self.set_state(o, self.s.hanging as u16, 1);
                self.objs[o].aistate = if self.lvar(o, HIDE_FLAG) != 0 { HIDING } else { HANGING };
            }
            HIDING => {
                self.ant_scares(o);
                if self.objs[o].otype as i32 != self.s.hidden_ant {
                    // Change the type, so that nobody can hurt it.
                    self.change_type(o, self.s.hidden_ant as u16);
                    self.set_state(o, STOPPED, 1);
                    self.objs[o].aistate = HIDING;
                }
                let falls = self.ant_falls(o);
                if falls {
                    self.change_type(o, self.s.ant_roof as u16);
                    self.set_state(o, self.s.falling as u16, 1);
                    self.objs[o].aistate = FALL_DOWN;
                }
                self.objs[o].targetable = falls as u8;
            }
            HANGING => {
                self.ant_scares(o);
                if self.lvar(o, HIDE_FLAG) != 0 {
                    self.objs[o].aistate = HIDING;
                } else {
                    self.set_state(o, self.s.hanging as u16, 1);
                    let falls = self.ant_falls(o);
                    if falls {
                        self.set_state(o, self.s.fall_start as u16, 1);
                        self.objs[o].aistate = FALL_DOWN;
                    }
                    self.objs[o].targetable = falls as u8;
                }
            }
            FALL_DOWN => {
                self.set_state(o, self.s.falling as u16, 1);
                self.scream_check(o, self.target(o));
                let blocked = self.mover(o, 0, 0, 0);
                let (x, y) = self.position(o);
                if blocked & BLOCKED_DOWN != 0 || !self.can_see(o, x, y, x, y + 1) {
                    self.set_state(o, self.s.landing as u16, 1);
                    self.play_sound(self.s.aland_snd, 127, x, y);
                    self.objs[o].aistate = LANDING;
                }
            }
            LANDING => {
                if !self.next_picture(o) {
                    let (x, y) = self.position(o);
                    let (mut xv, mut yv) = (0, 2);
                    self.try_move(o, x, y, &mut xv, &mut yv, 1);
                    if yv != 0 {
                        self.objs[o].gravity = 1;
                        self.objs[o].aistate = FALL_DOWN;
                    } else {
                        self.set_state(o, STOPPED, 1);
                        self.objs[o].aistate = RUNS;
                    }
                }
            }
            RUNS => {
                let b = self.target(o);
                self.scream_check(o, b);
                if self.jrand() % 16 == 0 {
                    self.set_lvar(o, NEED_TO_DODGE, 1);
                }
                if !self.ant_dodge(o) {
                    self.ant_runs(o, b);
                }
            }
            POUNCE_WAIT => {
                if !self.ant_dodge(o) {
                    self.set_state(o, self.s.pounce_wait as u16, 1);
                    if self.objs[o].aistate_time as i32 > self.alien_wait_time() {
                        let (x, y) = self.position(o);
                        self.play_sound(self.s.aslash_snd, 127, x, y);
                        self.set_state(o, STOPPED, 1);
                        self.objs[o].aistate = JUMP;
                    }
                }
            }
            JUMP => {
                self.set_lvar(o, NEED_TO_DODGE, 0);
                let direction = self.objs[o].direction as i32;
                if self.move_object(o, direction, -1, 0) & BLOCKED_DOWN != 0 {
                    self.objs[o].aistate = RUNS;
                }
            }
            FIRE => {
                if !self.ant_dodge(o) {
                    if self.objs[o].state as i32 != self.s.fire_wait {
                        self.set_state(o, self.s.fire_wait as u16, 1);
                    } else if !self.next_picture(o) || self.difficulty_is("extreme") {
                        self.fire_at_player(o, self.target(o));
                        self.set_state(o, STOPPED, 1);
                        self.objs[o].aistate = RUNS;
                    }
                }
            }
            JUMP_ROOF => {
                self.set_lvar(o, NEED_TO_DODGE, 0);
                self.set_state(o, self.s.jump_up as u16, 1);
                let ant = &mut self.objs[o];
                ant.xacel = 0;
                ant.y -= 31;
                let (x, y, yvel) = (ant.x, ant.y, ant.yvel);
                let (mut xv, mut yv) = (0, yvel);
                self.try_move(o, x, y, &mut xv, &mut yv, 1);
                self.objs[o].y += 31 + yv;
                if yv != yvel {
                    if yvel > 0 {
                        self.set_state(o, STOPPED, 1);
                        self.objs[o].aistate = RUNS;
                    } else {
                        self.set_state(o, self.s.top_walk as u16, 1);
                        self.objs[o].aistate = ROOF_WALK;
                    }
                    self.objs[o].yvel = 0;
                }
            }
            ROOF_WALK => self.ant_roof_walk(o),
            CEIL_SHOOT => {
                if !self.next_picture(o) {
                    self.fire_at_player(o, self.target(o));
                    self.set_state(o, self.s.top_walk as u16, 1);
                    self.objs[o].aistate = ROOF_WALK;
                }
            }
            _ => {}
        }
        t
    }

    /// Every now and then, an alien that waits on the ceiling makes itself heard.
    fn ant_scares(&mut self, o: ObjId) {
        if self.jrand() % 128 == 0 {
            let (x, y) = self.position(o);
            self.play_sound(self.s.scare_snd, 127, x, y);
        }
    }

    fn ant_runs(&mut self, o: ObjId, b: ObjId) {
        let ((x, _), (bx, by)) = (self.position(o), self.position(b));
        let direction = self.objs[o].direction as i32;
        if !((x > bx && direction == -1) || (x < bx && direction == 1)) {
            // Turn around.
            self.objs[o].direction = if x > bx { -1 } else { 1 };
            self.objs[o].aistate = LANDING;
            return;
        }
        self.next_picture(o);
        let (x, y) = self.position(o);
        let far = (x - bx).abs();
        if self.jrand() % 4 == 0
            && far < 180
            && (y - by).abs() < 100
            && self.can_see(o, x + if direction > 0 { 15 } else { -15 }, y - 15, bx, by - 15)
        {
            self.set_state(o, self.s.weapon_fire as u16, 1);
            self.objs[o].aistate = FIRE;
        } else if far < 100 && (y - by).abs() < 10 && self.jrand() % 4 == 0 {
            self.objs[o].aistate = POUNCE_WAIT;
        } else if far > 140 && !self.ant_congestion(o) {
            self.objs[o].aistate = JUMP;
        } else {
            let speed = self.ability(o, Ability::RunTopSpeed);
            let xm = if direction > 0 { speed } else { -speed };
            if self.objs[o].state != RUNNING {
                self.set_state(o, RUNNING, 1);
            }
            let (x, y) = self.position(o);
            let (mut nx, mut ny) = (xm, 0);
            self.try_move(o, x, y, &mut nx, &mut ny, 3);
            if nx == xm {
                self.objs[o].x += nx;
            } else {
                // Blocked, so see whether it can climb a ramp.
                (nx, ny) = (xm, -xm.abs());
                self.try_move(o, x, y, &mut nx, &mut ny, 3);
                if nx == xm {
                    self.objs[o].x += nx;
                    self.objs[o].y += ny;
                    // Back to the ground.
                    let (x, y) = self.position(o);
                    (nx, ny) = (0, xm.abs());
                    self.try_move(o, x, y, &mut nx, &mut ny, 3);
                    self.objs[o].x += nx;
                    self.objs[o].y += ny;
                } else {
                    self.objs[o].direction = -self.objs[o].direction;
                    self.objs[o].aistate = JUMP;
                }
            }
            // See whether it should fall.
            let (x, y) = self.position(o);
            (nx, ny) = (0, 10);
            self.try_move(o, x, y, &mut nx, &mut ny, 3);
            if ny == 10 {
                self.objs[o].aistate = FALL_DOWN;
            } else {
                self.objs[o].y += ny;
            }
        }
    }

    fn ant_roof_walk(&mut self, o: ObjId) {
        let b = self.target(o);
        self.scream_check(o, b);
        let ((x, y), (bx, by)) = (self.position(o), self.position(b));
        let direction = self.objs[o].direction as i32;
        if (self.jrand() % 8 == 0 && (x - bx).abs() < 10 && y < by) || self.lvar(o, NEED_TO_DODGE) == 1 {
            self.objs[o].gravity = 1;
            self.set_state(o, RUN_JUMP, 1);
            self.objs[o].aistate = JUMP;
            self.ant_ai();
        } else if (x > bx && direction > 0) || (x < bx && direction < 0) {
            self.objs[o].direction = -self.objs[o].direction;
        } else if (x - bx).abs() < 120 && self.jrand() % 4 == 0 {
            self.set_state(o, self.s.ceil_fire as u16, 1);
            self.objs[o].aistate = CEIL_SHOOT;
            self.ant_ai();
        } else {
            let top = self.ability(o, Ability::RunTopSpeed);
            let speed = if direction > 0 { top } else { -top };
            if self.can_see(o, x, y - 31, x + speed, y - 31) && !self.can_see(o, x + speed, y - 31, x + speed, y - 32) {
                self.objs[o].x += speed;
                if !self.next_picture(o) {
                    self.set_state(o, self.s.top_walk as u16, 1);
                }
            } else {
                self.objs[o].aistate = FALL_DOWN;
            }
        }
    }

    /// Turns on while the player is near. Its variables hold the sizes of the areas.
    pub fn sensor_ai(&mut self) -> V {
        let o = self.cur;
        let ((x, y), (bx, by)) = (self.position(o), self.position(self.target(o)));
        let (dx, dy) = ((bx - x).abs(), (by - y).abs());
        let sensor = &self.objs[o];
        if sensor.aistate == 0 {
            if dx < sensor.xvel && dy < sensor.yvel {
                self.objs[o].aistate = sensor.hp.max(1);
                self.set_state(o, self.s.blocking as u16, 1);
            } else if sensor.state != STOPPED {
                self.set_state(o, STOPPED, 1);
            }
        } else if self.lvar(o, 0) == 0 {
            if sensor.hp != 0 {
                self.objs[o].aistate -= 1;
            } else if dx > sensor.xacel || dy > sensor.yacel {
                self.objs[o].aistate = 0;
            }
        }
        self.lisp.known.t
    }
}
