//! A player: what they press, what they see and what they carry. Follows `view.cpp`.

use crate::engine::Engine;
use crate::level::Area;
use crate::object::{ObjId, STOPPED, FUN_CONSTRUCTOR};
use crate::lisp::NIL;

/// The part of the original's 320 by 200 screen that shows the level. How far the camera reaches
/// decides which objects are awake, so the game keeps to these numbers whatever the window shows.
pub const VIEW_X1: i32 = 2;
pub const VIEW_Y1: i32 = 5;
pub const VIEW_X2: i32 = 317;
pub const VIEW_Y2: i32 = 166;

const SHIFT_DOWN: i32 = 15;
const SHIFT_RIGHT: i32 = 0;

/// What a player does in one step of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// -1 to the left, 1 to the right.
    pub x: i32,
    /// -1 up, 1 down.
    pub y: i32,
    /// Uses the special power.
    pub special: bool,
    pub fire: bool,
    pub b3: bool,
    pub b4: bool,
    /// Where the player aims, in the level.
    pub pointer_x: i32,
    pub pointer_y: i32,
}

#[derive(Clone, Debug)]
pub struct View {
    /// The object that this player controls.
    pub focus: Option<ObjId>,
    pub number: i32,
    pub name: String,
    pub god: bool,

    pub x_suggestion: i32,
    pub y_suggestion: i32,
    pub b1_suggestion: i32,
    pub b2_suggestion: i32,
    pub b3_suggestion: i32,
    pub b4_suggestion: i32,
    pub pointer_x: i32,
    pub pointer_y: i32,

    pub cx1: i32,
    pub cy1: i32,
    pub cx2: i32,
    pub cy2: i32,
    pub shift_down: i32,
    pub shift_right: i32,
    pub pan_x: i32,
    pub pan_y: i32,
    pub no_xleft: i32,
    pub no_xright: i32,
    pub no_ytop: i32,
    pub no_ybottom: i32,
    pub last_x: i32,
    pub last_y: i32,
    pub last_last_x: i32,
    pub last_last_y: i32,

    pub ambient: i32,
    /// A colour that fills the whole view, or -1.
    pub draw_solid: i32,
    /// The ammunition for each weapon, or -1 for one that the player does not have.
    pub weapons: Vec<i32>,
    pub current_weapon: i32,
    /// A weapon change that goes out with the next input.
    pub new_weapon: Option<i32>,
    pub freeze_time: i32,
    pub tint: i32,
    pub team: i32,
    pub kills: i32,
    pub tkills: i32,
    pub secrets: i32,
    pub tsecrets: i32,
    /// The state of the original's key codes.
    pub keys: Vec<bool>,
}

/// The names under which a saved game stores the variables of a player. Those of them that the
/// original never uses, or only to draw, are always zero.
pub const VIEW_VARS: [&str; 44] = [
    "view.cx1",
    "view.cy1",
    "view.cx2",
    "view.cy2",
    "view.shift_down",
    "view.shift_right",
    "view.god",
    "view.player_number",
    "view.draw_solid",
    "view.lives",
    "view.current_weapon",
    "view.x_suggestion",
    "view.y_suggestion",
    "view.b1_suggestion",
    "view.b2_suggestion",
    "view.b3_suggestion",
    "view.b4_suggestion",
    "view.pan_x",
    "view.pan_y",
    "view.no_xleft",
    "view.no_xright",
    "view.no_ytop",
    "view.no_ybottom",
    "view.last_x",
    "view.last_y",
    "view.last_left",
    "view.last_right",
    "view.last_up",
    "view.last_down",
    "view.last_b1",
    "view.last_b2",
    "view.last_b3",
    "view.last_b4",
    "view.last_hp",
    "view.secrets",
    "view.kills",
    "view.tsecrets",
    "view.tkills",
    "view.ambient",
    "view.pointer_x",
    "view.pointer_y",
    "view.last_last_x",
    "view.last_last_y",
    "view.freeze_time",
];

impl View {
    pub fn new(focus: Option<ObjId>, number: i32, weapons: usize) -> Self {
        let mut v = View {
            focus,
            number,
            name: "Player".to_string(),
            god: false,
            x_suggestion: 0,
            y_suggestion: 0,
            b1_suggestion: 0,
            b2_suggestion: 0,
            b3_suggestion: 0,
            b4_suggestion: 0,
            pointer_x: 0,
            pointer_y: 0,
            cx1: VIEW_X1,
            cy1: VIEW_Y1,
            cx2: VIEW_X2,
            cy2: VIEW_Y2,
            shift_down: SHIFT_DOWN,
            shift_right: SHIFT_RIGHT,
            pan_x: 0,
            pan_y: 0,
            no_xleft: 0,
            no_xright: 0,
            no_ytop: 0,
            no_ybottom: 0,
            last_x: 0,
            last_y: 0,
            last_last_x: 0,
            last_last_y: 0,
            ambient: 32,
            draw_solid: -1,
            weapons: Vec::new(),
            current_weapon: 0,
            new_weapon: None,
            freeze_time: 0,
            tint: number,
            team: 0,
            kills: 0,
            tkills: 0,
            secrets: 0,
            tsecrets: 0,
            keys: vec![false; 512],
        };
        v.take_weapons(weapons);
        v
    }

    /// Leaves the player with the first weapon only.
    pub fn take_weapons(&mut self, weapons: usize) {
        self.weapons = vec![-1; weapons];
        if let Some(first) = self.weapons.first_mut() {
            *first = 0;
        }
        self.current_weapon = 0;
    }

    pub fn key_down(&self, key: i32) -> bool {
        self.keys.get(key as usize).copied().unwrap_or(false)
    }

    // ---- what the player sees ------------------------------------------------------------------

    /// The left edge of the original's view of the level.
    pub fn xoff(&self) -> i32 {
        if self.focus.is_none() {
            return self.pan_x;
        }
        (self.last_x - (self.cx2 - self.cx1 + 1) / 2 + self.shift_right + self.pan_x).max(0)
    }

    pub fn yoff(&self) -> i32 {
        if self.focus.is_none() {
            return self.pan_y;
        }
        (self.last_y - (self.cy2 - self.cy1 + 1) / 2 - self.shift_down + self.pan_y).max(0)
    }

    /// Lets the camera follow, except for moves within the range that the level has set.
    pub fn update_scroll(&mut self, x: i32, y: i32) {
        self.last_last_x = self.last_x;
        self.last_last_y = self.last_y;
        if x > self.last_x {
            if x - self.last_x >= self.no_xright {
                self.last_x = x - self.no_xright;
            }
        } else if x < self.last_x && self.last_x - x >= self.no_xleft {
            self.last_x = x + self.no_xleft;
        }
        if y > self.last_y {
            if y - self.last_y >= self.no_ybottom {
                self.last_y = y - self.no_ybottom;
            }
        } else if y < self.last_y && self.last_y - y >= self.no_ytop {
            self.last_y = y + self.no_ytop;
        }
    }

    // ---- weapons -------------------------------------------------------------------------------

    pub fn has_weapon(&self, weapon: i32) -> bool {
        self.weapons.get(weapon as usize).is_some_and(|&w| w >= 0)
    }

    pub fn weapon_total(&self, weapon: i32) -> i32 {
        match self.weapons.get(weapon as usize) {
            None => 0,
            Some(_) if self.god => 100,
            Some(&w) => w.max(0),
        }
    }

    pub fn give_weapon(&mut self, weapon: i32) {
        if let Some(w) = self.weapons.get_mut(weapon as usize).filter(|w| **w == -1) {
            *w = 0;
        }
    }

    /// Adds or takes away ammunition for a weapon that the player already has.
    pub fn add_ammo(&mut self, weapon: i32, amount: i32, switch_to_powerful: bool) {
        let Some(w) = self.weapons.get_mut(weapon as usize).filter(|w| **w != -1) else { return };
        *w = (*w + amount).clamp(0, 999);
        if self.weapon_total(self.current_weapon) == 0 && self.current_weapon != 0 {
            // The firebomb is too dangerous to change to without asking.
            let best = (1..self.weapons.len()).rev().find(|&x| x != 3 && self.weapons[x] > 0);
            self.new_weapon = Some(if switch_to_powerful { best.unwrap_or(0) as i32 } else { 0 });
        }
    }

    pub fn next_weapon(&mut self) {
        let (now, total) = (self.current_weapon, self.weapons.len() as i32);
        let next = (now + 1..total).chain(0..now).find(|&w| self.weapon_total(w) > 0);
        self.new_weapon = next.or(self.new_weapon);
    }

    pub fn last_weapon(&mut self) {
        let (now, total) = (self.current_weapon, self.weapons.len() as i32);
        let last = (0..now).rev().chain((now + 1..total).rev()).find(|&w| self.weapon_total(w) > 0 || w == 0);
        self.new_weapon = last.or(self.new_weapon);
    }

    /// Changes to a weapon if there is anything to fire from it.
    pub fn choose_weapon(&mut self, weapon: i32) {
        if self.weapon_total(weapon) > 0 {
            self.new_weapon = Some(weapon);
        }
    }

    pub fn set_input(&mut self, i: &Input) {
        self.x_suggestion = i.x;
        self.y_suggestion = i.y;
        self.b1_suggestion = i.special as i32;
        self.b2_suggestion = i.fire as i32;
        self.b3_suggestion = i.b3 as i32;
        self.b4_suggestion = i.b4 as i32;
        // The original sends these as 16 bits.
        self.pointer_x = i.pointer_x as i16 as i32;
        self.pointer_y = i.pointer_y as i16 as i32;
    }

    // ---- saved games ---------------------------------------------------------------------------

    fn var_mut(&mut self, name: &str) -> Option<&mut i32> {
        Some(match name.strip_prefix("view.")? {
            "cx1" => &mut self.cx1,
            "cy1" => &mut self.cy1,
            "cx2" => &mut self.cx2,
            "cy2" => &mut self.cy2,
            "shift_down" => &mut self.shift_down,
            "shift_right" => &mut self.shift_right,
            "player_number" => &mut self.number,
            "draw_solid" => &mut self.draw_solid,
            "current_weapon" => &mut self.current_weapon,
            "x_suggestion" => &mut self.x_suggestion,
            "y_suggestion" => &mut self.y_suggestion,
            "b1_suggestion" => &mut self.b1_suggestion,
            "b2_suggestion" => &mut self.b2_suggestion,
            "b3_suggestion" => &mut self.b3_suggestion,
            "b4_suggestion" => &mut self.b4_suggestion,
            "pan_x" => &mut self.pan_x,
            "pan_y" => &mut self.pan_y,
            "no_xleft" => &mut self.no_xleft,
            "no_xright" => &mut self.no_xright,
            "no_ytop" => &mut self.no_ytop,
            "no_ybottom" => &mut self.no_ybottom,
            "last_x" => &mut self.last_x,
            "last_y" => &mut self.last_y,
            "secrets" => &mut self.secrets,
            "kills" => &mut self.kills,
            "tsecrets" => &mut self.tsecrets,
            "tkills" => &mut self.tkills,
            "ambient" => &mut self.ambient,
            "pointer_x" => &mut self.pointer_x,
            "pointer_y" => &mut self.pointer_y,
            "last_last_x" => &mut self.last_last_x,
            "last_last_y" => &mut self.last_last_y,
            "freeze_time" => &mut self.freeze_time,
            _ => return None,
        })
    }

    pub fn var(&self, name: &str) -> i32 {
        if name == "view.god" {
            return self.god as i32;
        }
        self.clone().var_mut(name).copied().unwrap_or(0)
    }

    pub fn set_var(&mut self, name: &str, value: i32) {
        // The size of the view belongs to this program, not to the one that wrote the file.
        if name == "view.god" {
            self.god = value != 0;
        } else if !name.starts_with("view.c") || name == "view.current_weapon" {
            if let Some(v) = self.var_mut(name) {
                *v = value;
            }
        }
    }
}

/// Moves `value` towards `target` by at most `speed`.
fn approach(value: &mut i32, target: i32, speed: i32) {
    if *value > target {
        *value = (*value - speed).max(target);
    } else if *value < target {
        *value = (*value + speed).min(target);
    }
}

impl Engine {
    /// The player who controls an object.
    pub fn player_of(&self, id: ObjId) -> Option<usize> {
        self.objs[id].controller.filter(|&p| p < self.players.len())
    }

    /// The object that the first player controls.
    pub fn focus(&self) -> Option<ObjId> {
        self.players.first().and_then(|p| p.focus)
    }

    /// Makes the one player that a game on this machine has.
    pub fn create_player(&mut self) {
        if !self.players.is_empty() {
            return;
        }
        let focus = self.create(self.player_type, 50, 50, false, 0);
        let (x, y) = (self.objs[focus].x, self.objs[focus].y);
        let mut v = View::new(Some(focus), 0, self.weapon_types.len());
        (v.last_x, v.last_y, v.last_last_x, v.last_last_y) = (x, y, x, y);
        self.players.push(v);
        self.objs[focus].controller = Some(0);
        self.set_tint(focus, 0);
        self.set_team(focus, 0);
    }

    /// Leaves the level and starts over with a player who has nothing from the last game: not the way
    /// they looked, nor their speed, nor the place of the camera.
    pub fn fresh_player(&mut self) {
        self.drop_level();
        for focus in std::mem::take(&mut self.players).iter().filter_map(|v| v.focus) {
            self.objs.remove(focus);
        }
        self.create_player();
    }

    pub fn configure_for_area(&mut self, player: usize, a: &Area) {
        let v = &mut self.players[player];
        if a.ambient >= 0 {
            approach(&mut v.ambient, a.ambient, a.ambient_speed);
        }
        approach(&mut v.pan_x, a.view_xoff, a.view_xoff_speed);
        approach(&mut v.pan_y, a.view_yoff, a.view_yoff_speed);
    }

    /// Puts a player back to one of the starts, with nothing but the first weapon.
    pub fn reset_player(&mut self, player: usize) {
        let Some(focus) = self.players[player].focus else { return };
        let start = if self.level.loaded { self.random_start(320, Some(player)) } else { None };
        self.set_defaults(focus);
        if let Some(s) = start {
            let (x, y) = (self.objs[s].x, self.objs[s].y);
            self.objs[focus].x = x;
            self.objs[focus].y = y;
        }
        self.set_state(focus, STOPPED, 1);
        let (tint, team) = (self.players[player].tint, self.players[player].team);
        self.set_tint(focus, tint);
        self.set_team(focus, team);

        let weapons = self.weapon_types.len();
        let v = &mut self.players[player];
        v.take_weapons(weapons);
        v.shift_down = SHIFT_DOWN;
        v.shift_right = SHIFT_RIGHT;

        self.objs[focus].lvars.fill(0);
        self.objs[focus].aistate = 0;
        self.run_fun(focus, FUN_CONSTRUCTOR, NIL);
        for o in self.objs[focus].objs.clone() {
            self.objs[o].lvars.fill(0);
        }
    }

    /// The checksum that the original sends along to notice when two computers have drifted apart.
    pub fn make_sync(&self) -> u16 {
        let mut x = 0;
        for focus in self.players.iter().filter_map(|p| p.focus) {
            let o = &self.objs[focus];
            x ^= o.x as u16 ^ o.y as u16;
        }
        x ^ self.rand_on
    }
}
