//! The demos that the original recorded. Each step holds what the player pressed and a checksum of
//! where everything was, so they also show whether this engine still does what the original did.
//! Follows `demo.cpp` and the packets of `view.cpp`.

use std::rc::Rc;

use crate::engine::Engine;
use crate::level::Area;
use crate::spe::Bytes;
use crate::view::Input;

const SIGNATURE: &[u8] = b"DEMO,VERSION:2";
const DIFFICULTIES: [&str; 4] = ["easy", "medium", "hard", "extreme"];

// The commands in a packet.
const VIEW_RESIZE: u8 = 1;
const SET_INPUT: u8 = 2;
const WEAPON_CHANGE: u8 = 3;
const END_OF_PACKET: u8 = 4;
const RELOAD: u8 = 5;
const KEYPRESS: u8 = 6;
const KEYRELEASE: u8 = 7;
const EXT_KEYPRESS: u8 = 8;
const EXT_KEYRELEASE: u8 = 9;
const CHAT_KEYPRESS: u8 = 10;
const SYNC: u8 = 11;

#[derive(Clone)]
pub struct Demo {
    pub level: String,
    pub difficulty: &'static str,
    data: Bytes,
}

/// The checksum in a packet, and the one that this engine has come to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sync {
    pub recorded: u16,
    pub ours: u16,
}

impl Demo {
    pub fn open(data: Rc<[u8]>) -> Option<Demo> {
        if !data.starts_with(SIGNATURE) {
            return None;
        }
        let mut data = Bytes::new(data, SIGNATURE.len());
        let level = data.text().replace('\\', "/");
        let difficulty = DIFFICULTIES[(data.u8() as usize).min(3)];
        Some(Demo { level, difficulty, data })
    }

    /// The player's input for the next step.
    pub fn next(&mut self) -> Option<Vec<u8>> {
        if self.data.at_end() {
            return None;
        }
        let size = self.data.u16() as usize;
        (self.data.pos + size <= self.data.data.len()).then(|| self.data.take(size))
    }
}

impl Engine {
    /// Loads the level of a demo and puts everything the way it was when the recording started.
    pub fn start_demo(&mut self, demo: &Demo) -> bool {
        // The first recording starts in the middle of a game, on a level that was still in memory. The
        // others start when the level has just been loaded.
        for running in [false, true] {
            if !self.set_up_demo(demo, running) {
                return false;
            }
            if self.agrees_with(demo.clone()) {
                return self.set_up_demo(demo, running);
            }
        }
        self.set_up_demo(demo, false)
    }

    fn set_up_demo(&mut self, demo: &Demo, running: bool) -> bool {
        self.fresh_player();
        if !self.open_level(&demo.level, !running) {
            return false;
        }
        self.set_difficulty(demo.difficulty);
        self.rand_on = 0;
        for p in 0..self.players.len() {
            self.reset_player(p);
        }
        self.level.tick = 0;
        if let Some(focus) = self.focus().filter(|_| running) {
            // The player has the gun up, and the camera is at rest.
            let old = std::mem::replace(&mut self.cur, focus);
            let zero = self.lisp.num(0);
            self.call_named("cop_adjust_top", &[zero]);
            self.cur = old;
            let (x, y) = (self.objs[focus].x, self.objs[focus].y);
            let inside = |a: &&Area| x >= a.x && y >= a.y && x <= a.x + a.w && y <= a.y + a.h;
            if let Some(area) = self.level.areas.iter().filter(inside).min_by_key(|a| a.w * a.h).cloned() {
                for _ in 0..200 {
                    self.configure_for_area(0, &area);
                }
            }
        }
        true
    }

    /// Whether the first few checksums are right.
    fn agrees_with(&mut self, mut demo: Demo) -> bool {
        for _ in 0..4 {
            let Some(packet) = demo.next() else { break };
            if self.process_packet(&packet).is_some_and(|s| s.recorded != s.ours) {
                return false;
            }
            self.step();
        }
        true
    }

    /// Does what a packet says, and returns the checksum in it.
    pub fn process_packet(&mut self, packet: &[u8]) -> Option<Sync> {
        let size = packet.len();
        let mut b = Bytes::new(packet.into(), 0);
        let mut sync = None;
        while b.pos < size {
            let command = b.u8();
            match command {
                END_OF_PACKET => break,
                RELOAD => continue,
                SYNC => {
                    let ours = self.make_sync();
                    sync = Some(Sync { recorded: b.u16(), ours });
                    continue;
                }
                _ => {}
            }
            let player = b.u8() as i32;
            let v = self.players.iter_mut().find(|v| v.number == player);
            match command {
                VIEW_RESIZE => {
                    let n = [0; 8].map(|_| b.i32());
                    if let Some(v) = v {
                        (v.pan_x, v.pan_y, v.shift_down, v.shift_right) = (n[4], n[5], n[6], n[7]);
                    }
                }
                WEAPON_CHANGE => {
                    let weapon = b.i32();
                    if let Some(v) = v {
                        v.current_weapon = weapon;
                        v.new_weapon = None;
                    }
                }
                SET_INPUT => {
                    let input = read_input(&mut b);
                    if let Some(v) = v {
                        v.set_input(&input);
                    }
                }
                KEYPRESS | KEYRELEASE | EXT_KEYPRESS | EXT_KEYRELEASE => {
                    let extended = matches!(command, EXT_KEYPRESS | EXT_KEYRELEASE);
                    let key = b.u8() as usize + if extended { 256 } else { 0 };
                    if let Some(v) = v {
                        v.keys[key] = matches!(command, KEYPRESS | EXT_KEYPRESS);
                    }
                }
                CHAT_KEYPRESS => {
                    b.u8();
                }
                _ => {
                    self.log(&format!("unknown command {command} in a packet"));
                    break;
                }
            }
        }
        sync
    }
}

fn read_input(b: &mut Bytes) -> Input {
    let flags = b.u8();
    let either = |yes: u8, no: u8| {
        if flags & yes != 0 {
            1
        } else if flags & no != 0 {
            -1
        } else {
            0
        }
    };
    Input {
        x: either(1, 2),
        y: either(4, 8),
        special: flags & 16 != 0,
        fire: flags & 32 != 0,
        b3: flags & 64 != 0,
        b4: flags & 128 != 0,
        pointer_x: b.u16() as i16 as i32,
        pointer_y: b.u16() as i16 as i32,
    }
}
