//! The engine's functions that the scripts can call. Follows `clisp.cpp`.
//!
//! The numbers are the original's and come from [`natives_table`](crate::natives_table).

use crate::assets::AssetId;
use crate::draw::Shape;
use crate::engine::{Cue, Engine};
use crate::eval::Args;
use crate::image::{ColorFilter, Palette};
use crate::keys;
use crate::lisp::{Node, Ptr, NIL, V};
use crate::natives_table::{C_FUNCTIONS, LISP_FUNCTIONS};
use crate::object::*;
use crate::spe;
use crate::trig;

/// The states of the game, under the names that the scripts use.
pub const RUN_STATE: i32 = 0;
pub const PAUSE_STATE: i32 = 1;
pub const MENU_STATE: i32 = 6;
pub const SCENE_STATE: i32 = 7;

impl Engine {
    /// Gives the scripts everything that the engine has for them.
    pub fn define_natives(&mut self) {
        self.define_system_functions();
        self.cfun_limits = vec![(0, 0); 1005];
        for &(name, min, max, number, is_bool) in C_FUNCTIONS {
            let node = if is_bool { Node::CBool(number) } else { Node::CFun(number) };
            let f = self.lisp.alloc(node);
            let s = self.lisp.symbol(name);
            self.lisp.syms[s as usize].func = f;
            self.cfun_limits[number as usize] = (min, max);
        }
        self.lfun_limits = vec![(0, 0); 65];
        for &(name, min, max, number) in LISP_FUNCTIONS {
            let f = self.lisp.alloc(Node::LFun(number));
            let s = self.lisp.symbol(name);
            self.lisp.syms[s as usize].func = f;
            self.lfun_limits[number as usize] = (min, max);
        }

        let mut define = |name: &str, number: i32| {
            let s = self.lisp.symbol(name);
            self.lisp.set_number(s, number);
        };
        for (i, name) in STATE_NAMES.iter().enumerate() {
            define(name, i as i32);
        }
        for (i, (name, _)) in ABILITIES.iter().enumerate() {
            define(name, i as i32);
        }
        for (i, name) in CFLAG_NAMES.iter().enumerate() {
            define(name, i as i32);
        }
        define("max_hp", 200);
        define("max_power", 999);
        define("run_state", RUN_STATE);
        define("pause_state", PAUSE_STATE);
        define("menu_state", MENU_STATE);
        define("scene_state", SCENE_STATE);
        self.set_difficulty("hard");
    }

    pub fn set_difficulty(&mut self, name: &str) {
        let value = self.lisp.sym_node(name);
        let s = self.lisp.symbol("difficulty");
        self.lisp.set_value(s, value);
    }

    /// Whether the player has chosen the easiest difficulty.
    pub fn is_easy(&self) -> bool {
        let difficulty = self.global("difficulty").and_then(|v| self.lisp.as_symbol(v));
        difficulty.is_some() && difficulty == self.lisp.find_symbol("easy")
    }

    /// The player that controls the current object, or an error.
    fn my_view(&mut self, what: &str) -> Option<usize> {
        let p = self.player_of(self.cur);
        if p.is_none() {
            self.script_error(&format!("{what}: the object is not a player"));
        }
        p
    }

    fn view_of_arg(&mut self, a: Args, what: &str) -> Option<usize> {
        let p = self.arg_obj(a, 0).and_then(|o| self.player_of(o));
        if p.is_none() {
            self.script_error(&format!("{what}: the object is not a player"));
        }
        p
    }

    fn weapon_number(&mut self, n: i32) -> Option<i32> {
        if (0..self.weapon_types.len() as i32).contains(&n) {
            return Some(n);
        }
        self.script_error(&format!("there is no weapon {n}"));
        None
    }

    fn set_light(&mut self, a: Args, change: fn(&mut crate::light::Light, i32)) -> i32 {
        let (light, value) = (self.arg(a, 0), self.argn(a, 1));
        if let Some(l) = self.light_of(light).and_then(|l| self.light_mut(l)) {
            change(l, value);
        }
        1
    }

    fn get_light(&mut self, a: Args, value: fn(&crate::light::Light) -> i32) -> i32 {
        let light = self.arg(a, 0);
        self.light_of(light).and_then(|l| self.light(l)).map_or(0, value)
    }

    fn line_arguments(&mut self, a: Args) -> [i32; 4] {
        [0, 1, 2, 3].map(|i| self.argn(a, i))
    }

    // ---- functions whose arguments have been evaluated -----------------------------------------

    pub fn call_native(&mut self, number: u16, a: Args) -> i32 {
        let o = self.cur;
        match number {
            1 => (self.objs[o].x - self.objs[self.near(o)].x).abs(),
            2 => (self.objs[o].y - self.objs[self.near(o)].y).abs(),
            3 => {
                let key = self.argn(a, 0);
                self.my_view("key_pressed").map_or(0, |p| self.players[p].key_down(key) as i32)
            }
            4 => {
                let key = self.argn(a, 0);
                self.keys_down.get(key as usize).copied().unwrap_or(false) as i32
            }
            5 => self.objs[self.near(o)].state as i32,
            6 => self.objs[o].aitype as i32,
            7 => self.objs[o].aistate as i32,
            8 => {
                let state = self.argn(a, 0);
                self.objs[o].aistate_time = 0;
                self.objs[o].aistate = state as u16;
                1
            }
            9 => {
                let below = self.argn(a, 0);
                self.jrandom(below)
            }
            10 => self.objs[o].aistate_time as i32,
            11 => self.objs[o].state as i32,
            12 => {
                if self.objs[self.near(o)].x > self.objs[o].x {
                    1
                } else {
                    -1
                }
            }
            13 => {
                let [cx, cy, button] = [0, 1, 2].map(|i| self.argn(a, i));
                self.move_object(o, cx, cy, button)
            }
            14 => {
                if self.objs[o].direction > 0 {
                    1
                } else {
                    -1
                }
            }
            15 => self.objs[o].otype as i32,
            16 => self.next_picture(o) as i32,
            17 => {
                self.objs[o].fade_dir = self.argn(a, 0) as i8;
                1
            }
            18 => {
                let [cx, cy, button] = [0, 1, 2].map(|i| self.argn(a, i));
                self.mover(o, cx, cy, button)
            }
            19 => {
                self.objs[o].fade_count = self.argn(a, 0) as u8;
                1
            }
            20 => self.objs[o].fade_count as i32,
            21 => self.objs[o].fade_dir as i32,
            22 => {
                let (x1, y1, x2, y2) = self.picture_space(self.near(o));
                let (xp1, yp1, xp2, yp2) = self.picture_space(o);
                !(xp1 > x2 || xp2 < x1 || yp1 > y2 || yp2 < y1) as i32
            }
            23 => {
                let n = self.argn(a, 0);
                self.add_power(o, n);
                0
            }
            24 => {
                let n = self.argn(a, 0);
                self.add_hp(o, n);
                0
            }
            27 => {
                self.draw_plain(o);
                1
            }
            29 => {
                self.draw_above(o);
                1
            }
            30 => self.objs[o].x,
            31 => self.objs[o].y,
            32 => {
                self.objs[o].x = self.argn(a, 0);
                1
            }
            33 => {
                self.objs[o].y = self.argn(a, 0);
                1
            }
            34 => {
                let (x, y) = (self.argn(a, 0), self.argn(a, 1));
                self.push_characters(o, x, y) as i32
            }
            37 => {
                let s = self.argn(a, 0);
                self.set_state(o, s as u16, 1);
                (s == self.objs[o].state as i32) as i32
            }
            38 => self.objs[self.near(o)].x,
            39 => self.objs[self.near(o)].y,
            40 => {
                let n = self.argn(a, 0);
                self.change_aitype(o, n);
                1
            }
            42 => self.objs[o].xvel,
            43 => self.objs[o].yvel,
            44 => {
                self.objs[o].xvel = self.argn(a, 0);
                1
            }
            45 => {
                self.objs[o].yvel = self.argn(a, 0);
                1
            }
            46 => {
                if self.objs[self.near(o)].x > self.objs[o].x {
                    -1
                } else {
                    1
                }
            }
            47 => self.argn(a, 0) & BLOCKED_LEFT,
            48 => self.argn(a, 0) & BLOCKED_RIGHT,
            148 => self.argn(a, 0) & BLOCKED_UP,
            149 => self.argn(a, 0) & BLOCKED_DOWN,
            55 => {
                let text = self.arg_string(a, 0);
                self.show_help(&text);
                0
            }
            56 => self.objs[o].direction as i32,
            57 => {
                self.objs[o].direction = self.argn(a, 0) as i8;
                0
            }
            58 => {
                let n = self.argn(a, 0);
                if let Some(p) = self.my_view("freeze_player") {
                    self.players[p].freeze_time = n;
                }
                1
            }
            61 => {
                self.wanted_state = Some(self.argn(a, 0));
                0
            }
            73 | 74 => {
                let (w, h, name) = if a.n == 3 && number == 73 {
                    (self.argn(a, 0), self.argn(a, 1), self.arg_string(a, 2))
                } else {
                    (100, 100, "new_level".to_string())
                };
                self.empty_level(&name, w, h);
                0
            }
            75 => {
                let amount = self.argn(a, 0);
                let who = self.arg_obj(a, 1);
                let (px, py) = if a.n > 2 { (self.argn(a, 2), self.argn(a, 3)) } else { (0, 0) };
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                if let Some(who) = who {
                    self.do_damage(who, amount, Some(o), x, y, px, py);
                }
                0
            }
            76 => self.objs[o].hp as i32,
            77 | 78 => {
                let n = self.argn(a, 1);
                if let Some(p) = self.view_of_arg(a, "set_shift") {
                    let v = &mut self.players[p];
                    *if number == 77 { &mut v.shift_down } else { &mut v.shift_right } = n;
                }
                1
            }
            79 => {
                self.objs[o].gravity = self.argn(a, 0) as u8;
                1
            }
            80 => self.tick(o),
            81 => {
                self.objs[o].xacel = self.argn(a, 0);
                1
            }
            82 => {
                self.objs[o].yacel = self.argn(a, 0);
                1
            }
            84 => 1,
            85 => self.players.len() as i32,
            86 | 88 => 1,
            87 => 0,
            89 => 2,
            90 => {
                let otype = self.argn(a, 0);
                self.morph_into(o, otype as u16);
                1
            }
            91 => {
                if let Some(other) = self.arg_obj(a, 0) {
                    self.link_object(o, other);
                }
                1
            }
            92 => {
                let [x1, y1, x2, y2] = self.line_arguments(a);
                let color = self.argn(a, 4) as u8;
                self.add_shape(Shape::Line { x1, y1, x2, y2, color });
                1
            }
            93 => self.dark_color as i32,
            94 => self.medium_color as i32,
            95 => self.bright_color as i32,
            99 => {
                if let Some(other) = self.arg_obj(a, 0) {
                    self.unlink_object(o, other);
                }
                1
            }
            100 | 101 => {
                let light = self.arg(a, 0);
                if let Some(l) = self.light_of(light) {
                    if number == 100 {
                        self.link_light(o, l);
                    } else {
                        self.objs[o].lights.retain(|&x| x != l);
                    }
                }
                1
            }
            102 => self.objs[o].objs.len() as i32,
            103 => self.objs[o].lights.len() as i32,
            104 => self.set_light(a, |l, n| {
                if n >= 1 {
                    l.inner = n;
                }
            }),
            105 => self.set_light(a, |l, n| {
                if n > l.inner {
                    l.outer = n;
                }
            }),
            106 => self.set_light(a, |l, n| l.x = n),
            107 => self.set_light(a, |l, n| l.y = n),
            108 => self.set_light(a, |l, n| l.xshift = n),
            109 => self.set_light(a, |l, n| l.yshift = n),
            110 => self.get_light(a, |l| l.inner),
            111 => self.get_light(a, |l| l.outer),
            112 => self.get_light(a, |l| l.x),
            113 => self.get_light(a, |l| l.y),
            114 => self.get_light(a, |l| l.xshift),
            115 => self.get_light(a, |l| l.yshift),
            116 => self.objs[o].xacel,
            117 => self.objs[o].yacel,
            118 => {
                let light = self.arg(a, 0);
                if let Some(l) = self.light_of(light) {
                    self.remove_light(l);
                }
                0
            }
            119..=124 => {
                let n = self.argn(a, 0) as u8;
                let object = &mut self.objs[o];
                *match number {
                    119 => &mut object.fx,
                    120 => &mut object.fy,
                    121 => &mut object.fxvel,
                    122 => &mut object.fyvel,
                    123 => &mut object.fxacel,
                    _ => &mut object.fyacel,
                } = n;
                0
            }
            125 => self.picture_size(o).0,
            126 => self.picture_size(o).1,
            128 => {
                let (x, y) = (self.argn(a, 0), self.argn(a, 1));
                self.platform_push(o, x, y) as i32
            }
            133 => {
                let path = self.arg_string(a, a.n - 1);
                let id = self.register(&path, "", spe::EXTERN_SFX) as i32;
                if a.n > 1 {
                    match self.lisp.as_symbol(self.arg(a, 0)) {
                        Some(s) => self.lisp.set_number(s, id),
                        None => self.script_error("def_sound needs a symbol"),
                    }
                }
                id
            }
            134 => {
                let id = self.argn(a, 0);
                if id >= 0 {
                    let volume = if a.n > 1 { self.argn(a, 1) } else { 127 };
                    if a.n > 3 {
                        let (x, y) = (self.argn(a, 2), self.argn(a, 3));
                        self.play_sound(id, volume, x, y);
                    } else {
                        self.cues.push(Cue::Sound { id: id as AssetId, volume });
                    }
                }
                0
            }
            137 => {
                let path = self.arg_string(a, 1);
                let id = self.define_particles(&path);
                match self.lisp.as_symbol(self.arg(a, 0)) {
                    Some(s) => self.lisp.set_number(s, id),
                    None => self.script_error("def_particle needs a symbol"),
                }
                id + 1
            }
            138 => {
                let [id, x, y, direction] = self.line_arguments(a);
                self.add_particles(id, x, y, direction);
                0
            }
            142 => {
                let n = self.argn(a, 0);
                self.weapon_number(n).map_or(0, |n| self.weapon_types[n as usize] as i32)
            }
            143 => {
                let [x, y, r, m] = self.line_arguments(a);
                let exclude = self.arg_obj(a, 4);
                let push = self.argn(a, 5);
                self.hurt_radius(x, y, r, m, Some(o), exclude, push);
                0
            }
            144 => {
                if let Some(p) = self.player_of(o) {
                    let (n, amount) = (self.argn(a, 0), self.argn(a, 1));
                    if let Some(n) = self.weapon_number(n) {
                        self.add_ammo(p, n, amount);
                    }
                }
                0
            }
            145 => {
                let n = self.argn(a, 0);
                self.player_of(o).map_or(0, |p| self.players[p].weapon_total(n))
            }
            146 | 147 => self.player_of(o).map_or(0, |p| self.players[p].current_weapon),
            150 => {
                let n = self.argn(a, 0);
                if let (Some(n), Some(p)) = (self.weapon_number(n), self.player_of(o)) {
                    self.players[p].give_weapon(n);
                }
                0
            }
            151 => {
                let n = self.argn(a, 0);
                match self.type_of(o).abil.get(n as usize) {
                    Some(&v) => v,
                    None => {
                        self.script_error(&format!("there is no ability {n}"));
                        0
                    }
                }
            }
            152 => {
                if let Some(p) = self.player_of(o) {
                    self.reset_player(p);
                }
                0
            }
            153 => {
                let Some(other) = self.arg_obj(a, 0) else { return 0 };
                let (h, other_h) = (self.picture_size(o).1, self.picture_size(other).1);
                let (me, other) = (&self.objs[o], &self.objs[other]);
                trig::atan2(-(other.y - other_h / 2 - (me.y - h / 2)), other.x - me.x)
            }
            154 => {
                let angle = self.argn(a, 0);
                let speed = self.arg(a, 1);
                let speed = self.fixed_of(speed) >> 8;
                let xvel = (trig::cos(angle) >> 8).wrapping_mul(speed);
                let yvel = (-(trig::sin(angle) >> 8)).wrapping_mul(speed);
                let object = &mut self.objs[o];
                object.xvel = xvel >> 16;
                object.fxvel = ((xvel & 0xffff) >> 8) as u8;
                object.yvel = yvel >> 16;
                object.fyvel = ((yvel & 0xffff) >> 8) as u8;
                0
            }
            155 => {
                let frames = (self.total_frames(o) as i32).max(1);
                let [a1, a2] = [0, 1].map(|i| {
                    let n = self.argn(a, i);
                    if n < 0 {
                        n % 360 + 360
                    } else {
                        n % 360
                    }
                });
                let angle = (self.argn(a, 2) + 90 / frames) % 360;
                let f = if a1 > a2 {
                    if angle < a1 && angle > a2 {
                        return 0;
                    }
                    let from = if angle >= a1 { angle - a1 } else { 359 - a1 + angle };
                    from * frames / (359 - a1 + a2 + 1)
                } else if angle < a1 || angle > a2 {
                    return 0;
                } else {
                    (angle - a1) * frames / (a2 - a1 + 1)
                };
                let object = &mut self.objs[o];
                object.frame = if object.direction > 0 { f } else { frames - f - 1 } as i16;
                1
            }
            156 => {
                let frame = self.objs[o].frame;
                let state = self.argn(a, 0);
                self.set_state(o, state as u16, 1);
                self.objs[o].frame = frame;
                0
            }
            169 => {
                let amount = self.argn(a, 0);
                let from = self.arg_obj(a, 1);
                let (px, py) = (self.argn(a, 4), self.argn(a, 5));
                self.damage(o, amount, from, px, py);
                0
            }
            170 => self.objs[o].gravity as i32,
            171 => {
                let n = self.argn(a, 0);
                if let Some(p) = self.player_of(o) {
                    self.players[p].draw_solid = n;
                }
                0
            }
            172 => {
                let [r, g, b] = [0, 1, 2].map(|i| self.argn(a, i).clamp(0, 255) as u8);
                self.color_filter.lookup(r >> 3, g >> 3, b >> 3) as i32
            }
            173 => self.my_view("player_x_suggest").map_or(0, |p| self.players[p].x_suggestion),
            174 => self.my_view("player_y_suggest").map_or(0, |p| self.players[p].y_suggestion),
            175 => self.my_view("player_b1_suggest").map_or(0, |p| self.players[p].b1_suggestion),
            176 => self.my_view("player_b2_suggest").map_or(0, |p| self.players[p].b2_suggestion),
            177 => self.my_view("player_b3_suggest").map_or(0, |p| self.players[p].b3_suggestion),
            178 => {
                let [xmul, xdiv, ymul, ydiv] = self.line_arguments(a);
                let or_one = |n| if n == 0 { 1 } else { n };
                let l = &mut self.level;
                (l.bg_xmul, l.bg_xdiv, l.bg_ymul, l.bg_ydiv) = (xmul, or_one(xdiv), ymul, or_one(ydiv));
                0
            }
            179 => {
                let n = self.argn(a, 1);
                if let Some(p) = self.view_of_arg(a, "set_ambient_light") {
                    if (0..64).contains(&n) {
                        self.players[p].ambient = n;
                    }
                }
                0
            }
            180 => self.view_of_arg(a, "ambient_light").map_or(0, |p| self.players[p].ambient),
            181 => {
                let who = self.arg_obj(a, 0);
                who.is_some_and(|w| self.objs[o].objs.contains(&w)) as i32
            }
            182 => {
                let otype = self.argn(a, 0);
                self.change_type(o, otype as u16);
                0
            }
            184 => self.objs[o].frame as i32,
            185 => self.objs[o].fx as i32,
            186 => self.objs[o].fy as i32,
            187 => self.objs[o].fxvel as i32,
            188 => self.objs[o].fyvel as i32,
            189 => self.objs[o].fxacel as i32,
            190 => self.objs[o].fyacel as i32,
            192..=195 => {
                let (x, y, tile) = (self.argn(a, 0), self.argn(a, 1), if a.n > 2 { self.argn(a, 2) } else { 0 });
                let l = &mut self.level;
                let (w, h) = if number < 194 { (l.fg_w, l.fg_h) } else { (l.bg_w, l.bg_h) };
                if x < 0 || y < 0 || x >= w || y >= h {
                    self.script_error(&format!("{x} {y} is outside the map"));
                    return 0;
                }
                match number {
                    192 => l.put_fg(x, y, tile as u16),
                    193 => return l.get_fg(x, y) as i32,
                    194 => l.put_bg(x, y, tile as u16),
                    _ => return l.get_bg(x, y) as i32,
                }
                0
            }
            196 => {
                let files: Vec<String> = (0..a.n).map(|i| self.arg_string(a, i)).collect();
                self.load_tiles(&files);
                0
            }
            197 | 198 => {
                let path = self.arg_string(a, 0);
                let kind = if number == 197 { spe::PALETTE } else { spe::COLOR_TABLE };
                let item = self.assets.spe(&self.files, &path).and_then(|s| s.find_kind(kind).map(|e| s.open(e)));
                match item {
                    Some(mut b) if number == 197 => self.assets.palette = Palette::read(&mut b),
                    Some(mut b) => self.color_filter = ColorFilter::read(&mut b),
                    None => self.script_error(&format!("{path} has no palette or colour filter")),
                }
                0
            }
            199 => {
                self.player_type = self.argn(a, 0) as u16;
                self.create_player();
                0
            }
            200 => {
                let (xv, yv) = (self.argn(a, 0), self.argn(a, 1));
                let top = if a.n > 2 && self.arg(a, 2).is_nil() { 0 } else { 2 };
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let (mut nx, mut ny) = (xv, yv);
                self.try_move(o, x, y, &mut nx, &mut ny, 1 | top);
                self.objs[o].x += nx;
                self.objs[o].y += ny;
                ((nx, ny) == (xv, yv)) as i32
            }
            201 => {
                let state = self.argn(a, 0);
                self.type_of(o).sequence(state as u16).len() as i32
            }
            202 => {
                let [x1, y1, x2, y2] = self.line_arguments(a);
                let all = self.arg(a, 4).truthy();
                let (mut nx, mut ny) = (x2, y2);
                self.foreground_intersect(x1, y1, &mut nx, &mut ny);
                if (nx, ny) != (x2, y2) {
                    return 0;
                }
                self.boundary_setback(Some(o), x1, y1, &mut nx, &mut ny, all);
                ((nx, ny) == (x2, y2)) as i32
            }
            203..=205 => {
                let (file, name) = (self.arg_string(a, 0), self.arg_string(a, 1));
                let id = self.register(&file, &name, spe::IMAGE);
                self.font_images[(number - 203) as usize] = Some(id);
                0
            }
            206 => {
                let n = self.argn(a, 0);
                if n < self.total_frames(o) as i32 {
                    self.objs[o].frame = n as i16;
                } else {
                    self.script_error(&format!("there is no frame {n}"));
                }
                0
            }
            208 => {
                let (count, max) = (self.argn(a, 0), self.argn(a, 1));
                self.draw_trans(o, count, max);
                0
            }
            209 => {
                let tint = self.argn(a, 0);
                self.draw_tint(o, tint);
                0
            }
            210 => {
                self.draw_predator(o);
                0
            }
            // Sic: the original has these two the wrong way round.
            211 => self.view_of_arg(a, "shift_down").map_or(0, |p| self.players[p].shift_right),
            212 => self.view_of_arg(a, "shift_right").map_or(0, |p| self.players[p].shift_down),
            213 => {
                let [left, top, right, bottom] = [1, 2, 3, 4].map(|i| self.argn(a, i));
                if let Some(p) = self.view_of_arg(a, "set_no_scroll_range") {
                    let v = &mut self.players[p];
                    (v.no_xleft, v.no_ytop, v.no_xright, v.no_ybottom) = (left, top, right, bottom);
                }
                0
            }
            215 => {
                let (file, name) = (self.arg_string(a, 0), self.arg_string(a, 1));
                self.register(&file, &name, spe::IMAGE) as i32
            }
            216 => {
                let [x, y, image] = [0, 1, 2].map(|i| self.argn(a, i));
                self.add_shape(Shape::Picture { image: image as AssetId, x, y });
                0
            }
            217 => self.my_view("view_x1").map_or(0, |p| self.players[p].cx1),
            218 => self.my_view("view_y1").map_or(0, |p| self.players[p].cy1),
            219 => self.my_view("view_x2").map_or(0, |p| self.players[p].cx2),
            220 => self.my_view("view_y2").map_or(0, |p| self.players[p].cy2),
            221 => {
                let n = self.argn(a, 0);
                if let Some(p) = self.my_view("view_push_down") {
                    self.players[p].last_y -= n;
                }
                0
            }
            222 => self.my_view("local_player").map_or(0, |_| 1),
            223 => {
                let path = self.arg_string(a, 0);
                self.save_level(&path);
                0
            }
            224 => {
                self.objs[o].hp = self.argn(a, 0) as u16;
                0
            }
            225 => {
                self.wanted_level = Some(self.arg_string(a, 0));
                0
            }
            226 => {
                self.first_level = self.arg_string(a, 0);
                0
            }
            227 => {
                let path = self.arg_string(a, 0);
                self.register(&path, "palette", spe::PALETTE) as i32
            }
            228 => {
                self.palette_tint = [0, 1, 2].map(|i| self.argn(a, i));
                0
            }
            229 => self.my_view("player_number").map_or(0, |p| self.players[p].number),
            230 => {
                let n = self.argn(a, 0);
                if let (Some(p), Some(n)) = (self.my_view("set_current_weapon"), self.weapon_number(n)) {
                    self.players[p].current_weapon = n;
                }
                0
            }
            231 => {
                let n = self.argn(a, 0);
                self.my_view("has_weapon").map_or(0, |p| self.players[p].has_weapon(n) as i32)
            }
            232 => {
                self.ambient_ramp += self.argn(a, 0);
                0
            }
            233 => self.players.len() as i32,
            234 => {
                let [x1, y1, x2, y2] = self.line_arguments(a);
                let (color, spread) = (self.argn(a, 4) as u8, self.argn(a, 5));
                let seed = self.rand_on;
                self.add_shape(Shape::Scatter { x1, y1, x2, y2, color, around: None, spread, seed });
                1
            }
            235 => self.level.tick as i32,
            236 => self.player_of(o).is_some() as i32,
            237 => {
                let n = self.argn(a, 0);
                self.rand_on = self.rand_on.wrapping_add(n as u16);
                1
            }
            238 => self.total_frames(o) as i32,
            239 => {
                self.to_front(o);
                0
            }
            240 => {
                self.to_back(o);
                0
            }
            241 => self.my_view("player_pointer_x").map_or(0, |p| self.players[p].pointer_x),
            242 => self.my_view("player_pointer_y").map_or(0, |p| self.players[p].pointer_y),
            244 => {
                let [x1, y1, x2, y2] = self.line_arguments(a);
                let (color, around, spread) = (self.argn(a, 4) as u8, self.argn(a, 5) as u8, self.argn(a, 6));
                let seed = self.rand_on;
                self.add_shape(Shape::Scatter { x1, y1, x2, y2, color, around: Some(around), spread, seed });
                1
            }
            245 => self.rand_on as i32,
            246 => {
                self.rand_on = self.argn(a, 0) as u16;
                0
            }
            247 | 282 | 283 => {
                let [x1, y1, x2, y2] = self.line_arguments(a);
                let color = self.argn(a, 4) as u8;
                self.add_shape(Shape::Bar { x1, y1, x2, y2, color, filled: number != 283 });
                0
            }
            248 => 1,
            249 => {
                let path = self.arg_string(a, 0);
                self.cues.push(Cue::Song(path));
                0
            }
            250 => {
                self.cues.push(Cue::StopSong);
                0
            }
            251 => self.objs[o].targetable as i32,
            252 => {
                self.objs[o].targetable = self.arg(a, 0).truthy() as u8;
                0
            }
            253 => {
                self.with_front(|front, engine| front.show_stats(engine));
                0
            }
            254 => self.my_view("kills").map_or(0, |p| self.players[p].kills),
            255 => self.my_view("tkills").map_or(0, |p| self.players[p].tkills),
            256 => self.my_view("secrets").map_or(0, |p| self.players[p].secrets),
            257 => self.my_view("tsecrets").map_or(0, |p| self.players[p].tsecrets),
            258..=261 => {
                let n = self.argn(a, 0);
                if let Some(p) = self.my_view("set_kills") {
                    let v = &mut self.players[p];
                    *match number {
                        258 => &mut v.kills,
                        259 => &mut v.tkills,
                        260 => &mut v.secrets,
                        _ => &mut v.tsecrets,
                    } = n;
                }
                0
            }
            262 => {
                self.wanted_end = true;
                0
            }
            263 => self.with_front(|front, engine| front.choose_slot(engine)),
            265 => 1,
            266 => 20,
            267 => {
                let (tint, second) = (self.argn(a, 0), self.argn(a, 1));
                self.draw_double_tint(o, tint, second);
                0
            }
            268 | 269 => {
                let image = self.argn(a, 0);
                let image = self.assets.image(&self.files, image as AssetId);
                if number == 268 {
                    image.w
                } else {
                    image.h
                }
            }
            270 => self.level.fg_w,
            271 => self.level.fg_h,
            272 => self.level.bg_w,
            273 => self.level.bg_h,
            274 => {
                let name = self.arg_string(a, 0);
                keys::code(&name)
            }
            275 => {
                let [image, x, y] = [0, 1, 2].map(|i| self.argn(a, i));
                self.cursor = Some((image as AssetId, x, y));
                0
            }
            277 => {
                let (x, y) = (self.argn(a, 1), self.argn(a, 2));
                let text = self.arg_string(a, 3);
                let color = if a.n > 4 { Some(self.argn(a, 4) as u8) } else { None };
                self.add_shape(Shape::Text { x, y, text, color });
                0
            }
            278 => self.font.width("M"),
            279 => self.font.h,
            280 => {
                let text = self.arg_string(a, 0);
                self.log(&text);
                0
            }
            281 => {
                let name = self.arg_string(a, 0);
                if let Some(p) = self.my_view("set_player_name") {
                    self.players[p].name = name;
                }
                0
            }
            294 => {
                for p in 0..self.players.len() {
                    self.players[p].tkills += self.players[p].kills;
                    self.players[p].kills = 0;
                    if let Some(focus) = self.players[p].focus {
                        if let Some(f) = self.function_named("restart_player") {
                            self.call_for(focus, f, NIL);
                        }
                        self.reset_player(p);
                        self.objs[focus].aistate = 0;
                    }
                }
                0
            }
            1001 => {
                let n = self.argn(a, 0);
                match self.player_of(o) {
                    Some(p) => {
                        self.players[p].tint = n;
                        self.set_tint(o, n);
                    }
                    None => self.set_tint(o, n),
                }
                0
            }
            1002 => self.player_of(o).map_or(self.objs[o].tint, |p| self.players[p].tint),
            1003 => {
                let n = self.argn(a, 0);
                if let Some(p) = self.player_of(o) {
                    self.players[p].team = n;
                }
                self.set_team(o, n);
                0
            }
            1004 => self.player_of(o).map_or(self.objs[o].team, |p| self.players[p].team),
            // Things of the level editor, of network games and for testing the original.
            _ => 0,
        }
    }

    /// The player who is closest to an object.
    fn near(&self, o: ObjId) -> ObjId {
        self.attacker(o).unwrap_or(ObjId::NONE)
    }

    // ---- functions that evaluate their own arguments -------------------------------------------

    /// Evaluates the first few arguments as numbers.
    fn numbers<const N: usize>(&mut self, mut args: V) -> ([i32; N], V) {
        let mut n = [0; N];
        for n in &mut n {
            *n = self.eval_num(self.car(args));
            args = self.cdr(args);
        }
        (n, args)
    }

    fn eval_obj(&mut self, form: V) -> Option<ObjId> {
        let v = self.eval(form);
        self.obj_of(v)
    }

    /// `(add_object type x y [aitype])`
    fn create_from(&mut self, args: V) -> ObjId {
        let ([otype, x, y], rest) = self.numbers(args);
        let aitype = if rest.truthy() { self.eval_num(self.car(rest)) } else { 0 };
        self.create(otype as u16, x, y, false, aitype)
    }

    pub fn call_lisp_native(&mut self, number: u16, args: V) -> V {
        let o = self.cur;
        let t = self.lisp.known.t;
        match number {
            0 => {
                let state = self.eval_num(self.car(args));
                self.objs[o].aistate = state as u16;
                self.objs[o].aistate_time = 0;
                match self.type_of(o).funs[FUN_AI] {
                    Some(f) => self.call(f, NIL),
                    None => {
                        self.script_error("go_state needs an ai_fun");
                        NIL
                    }
                }
            }
            1 => {
                let who = self.eval_obj(self.car(args)).unwrap_or(ObjId::NONE);
                self.cur = who;
                let ret = self.eval_block(self.cdr(args));
                self.cur = o;
                ret
            }
            2 => {
                let exclude = if args.truthy() { self.eval_obj(self.car(args)) } else { Some(o) };
                match self.bmove(o, exclude) {
                    (_, Some(hit)) => self.lisp.obj(Some(hit)),
                    (true, None) => NIL,
                    (false, None) => t,
                }
            }
            3 => self.lisp.obj(Some(o)),
            4 => {
                let target = if self.players.len() > 1 { self.attacker(o) } else { self.focus() };
                self.lisp.obj(target)
            }
            5 | 6 => {
                let otype = self.eval_num(self.car(args)) as u16;
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let found =
                    if number == 5 { self.find_closest(x, y, otype, o) } else { self.find_xclosest(x, y, otype, o) };
                self.lisp.obj(found)
            }
            7 => {
                let ([otype, xd], _) = self.numbers(args);
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let found = self.find_xrange(x, y, otype as u16, xd);
                self.lisp.obj(found)
            }
            8 | 22 => {
                let new = self.create_from(args);
                if self.level.loaded {
                    if number == 8 {
                        self.add_object(new);
                    } else {
                        self.add_object_after(new, Some(o));
                    }
                }
                self.lisp.obj(Some(new))
            }
            9 => {
                let focus = self.focus();
                self.lisp.obj(focus)
            }
            10 => {
                let who = self.eval_obj(self.car(args));
                let next = who.and_then(|w| self.player_of(w)).and_then(|p| self.players.get(p + 1));
                let focus = next.and_then(|v| v.focus);
                self.lisp.obj(focus)
            }
            11 => {
                let n = self.eval_num(self.car(args));
                let other = self.objs[o].objs.get(n as usize).copied();
                self.lisp.obj(other)
            }
            12 => {
                let n = self.eval_num(self.car(args));
                match self.objs[o].lights.get(n as usize) {
                    Some(&l) => self.lisp.alloc(Node::Ptr(Ptr::Light(l))),
                    None => NIL,
                }
            }
            13 => {
                let mut ret = NIL;
                let mut i = 0;
                while let Some(&other) = self.objs[o].objs.get(i) {
                    self.cur = other;
                    ret = self.eval(self.car(args));
                    i += 1;
                }
                self.cur = o;
                ret
            }
            14 => {
                let ([kind, x, y, r1, r2, xshift, yshift], _) = self.numbers(args);
                let l = self.add_light(kind, x, y, r1, r2, xshift, yshift);
                self.lisp.alloc(Node::Ptr(Ptr::Light(l)))
            }
            16 => match self.type_of(o).funs[FUN_USER] {
                Some(f) => self.call(f, args),
                None => NIL,
            },
            17 => {
                let trials = self.eval_num(self.car(args));
                let form = self.lisp.cadr(args);
                for _ in 0..trials {
                    self.eval(form);
                }
                self.lisp.fixed(0)
            }
            18 => {
                let name = self.type_name(self.objs[o].otype);
                self.lisp.str(&name)
            }
            19 => self.float_tick(o),
            20 => {
                let ([x1, y1, x2, y2], rest) = self.numbers(args);
                let list = self.eval(self.car(rest));
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let found = self.find_object_in_area((x, y), (x1, y1, x2, y2), list, o);
                self.lisp.obj(found)
            }
            21 => {
                let ([a1, a2], rest) = self.numbers(args);
                let list = self.eval(self.car(rest));
                let (x, y) = (self.objs[o].x, self.objs[o].y);
                let found = self.find_object_in_angle((x, y), (a1, a2), list, o);
                self.lisp.obj(found)
            }
            23 => self.define_type(args),
            24 => {
                let ([x1, y1, mut x2, mut y2], _) = self.numbers(args);
                self.foreground_intersect(x1, y1, &mut x2, &mut y2);
                self.lisp.num_list(&[x2, y2])
            }
            25 => self.lisp.sym_node("WIN32"),
            26 => {
                let name = self.level.name.clone();
                self.lisp.str(&name)
            }
            27 => self.ant_ai(),
            28 => self.sensor_ai(),
            30 => self.top_ai(),
            31 => self.laser_ufun(args),
            32 => self.top_ufun(args),
            33 => self.plaser_ufun(args),
            34 => self.player_rocket_ufun(args),
            35 => self.lsaber_ufun(args),
            36 => {
                // The mover calls this with plain numbers.
                let [xm, ym, but] = [0, 1, 2].map(|i| self.lisp.nth(args, i));
                let [xm, ym, but] = [xm, ym, but].map(|v| self.number(v));
                self.cop_mover(xm, ym, but)
            }
            37 => self.ladder_ai(),
            38 => {
                self.cur = self.objs[o].objs.first().copied().unwrap_or(ObjId::NONE);
                let ret = self.eval_block(args);
                self.cur = o;
                ret
            }
            39 => {
                let switch = self.objs[o].objs.first();
                let on = switch.is_none_or(|&s| self.objs[s].aistate != 0);
                self.lisp.bool(on)
            }
            40 => {
                self.top_draw();
                NIL
            }
            41 => {
                self.bottom_draw();
                NIL
            }
            42 => self.mover_ai(),
            43 => self.sgun_ai(),
            44 => {
                let name = format!("save{:04}.spe", self.last_slot);
                self.lisp.str(&name)
            }
            45 => {
                let slot = self.with_front(|front, engine| front.choose_slot(engine));
                self.lisp.str(&format!("save{slot:04}.pcx"))
            }
            46 | 54 => self.lisp.str(""),
            47 => self.lisp.num_list(&[0; 5]),
            48 => self.lisp.num_list(&[0; 5]),
            49 | 50 => {
                let ([x, y], _) = self.numbers(args);
                let (dx, dy) = self.players.first().map_or((0, 0), |v| (v.xoff() - v.cx1, v.yoff() - v.cy1));
                let sign = if number == 49 { 1 } else { -1 };
                self.lisp.num_list(&[x + sign * dx, y + sign * dy])
            }
            51 => self.lisp.alloc(Node::Ptr(Ptr::Font(0))),
            52 => {
                let name = self.my_view("player_name").map(|p| self.players[p].name.clone()).unwrap_or_default();
                self.lisp.str(&name)
            }
            56 => {
                let path = self.eval(self.car(args));
                let path = self.string_of(path);
                let slash = self.eval(self.lisp.cadr(args));
                let slash = self.string_of(slash);
                let slash = slash.chars().next().unwrap_or('/');
                let path: String = path.chars().map(|c| if matches!(c, '/' | '\\') { slash } else { c }).collect();
                self.lisp.str(&path)
            }
            60 => self.respawn_ai(),
            64 => {
                let name = self.eval(self.car(args));
                let name = self.string_of(name);
                let ([first, last], _) = self.numbers(self.cdr(args));
                let count = (last - first).abs().min(9999);
                let mut ret = NIL;
                for i in (0..=count).rev() {
                    let n = if last >= first { first + i } else { first - i };
                    let item = self.lisp.str(&format!("{name}{n:04}.pcx"));
                    ret = self.lisp.cons(item, ret);
                }
                ret
            }
            // `system` would let a script run any program, so it does nothing.
            _ => NIL,
        }
    }
}
