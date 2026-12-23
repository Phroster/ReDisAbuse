//! Reads and writes levels and saved games, which have the same format. A saved game of the original
//! works here and the other way round. Follows the second half of `level.cpp`.

use std::collections::HashMap;

use crate::engine::Engine;
use crate::image::Image;
use crate::level::{Area, Level, FG_SEEN, FG_VALUE};
use crate::light::Light;
use crate::lisp::NIL;
use crate::object::*;
use crate::spe::{self, Bytes, Out, Spe, Writer};
use crate::view::{View, VIEW_VARS};

// The sizes of numbers in the file.
const RC_8: u8 = 0;
const RC_16: u8 = 1;
const RC_32: u8 = 2;

/// The original does not know this item of a saved game, and passes over it.
const START_NAME: &str = "start of level";

/// An object in a level file, as far as anybody needs to know what was there at first.
pub struct Piece {
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub frame: i32,
    pub hp: i32,
    pub aitype: i32,
    /// How many more ants come out of a crack in the wall.
    pub more: i32,
}

fn size_code(bits: u8) -> u8 {
    match bits {
        8 => RC_8,
        16 => RC_16,
        _ => RC_32,
    }
}

/// An item that starts with the size of its numbers, if that is the expected size.
fn sized(file: &Spe, name: &str, code: u8) -> Option<Bytes> {
    let mut b = file.item(name)?;
    (b.u8() == code).then_some(b)
}

impl Engine {
    /// Clears away the level and everything in it except the players.
    pub fn drop_level(&mut self) {
        for focus in self.players.iter().filter_map(|p| p.focus).collect::<Vec<_>>() {
            if self.level.loaded {
                self.remove_object(focus);
            }
            self.objs[focus].objs.clear();
            self.objs[focus].lights.clear();
        }
        for o in self.all_objects() {
            self.objs.remove(o);
        }
        self.level = Level::default();
        self.particles.clear();
        self.lights.clear();
        self.draws.clear();
    }

    /// An empty level, for when there is no file.
    pub fn empty_level(&mut self, name: &str, w: i32, h: i32) {
        self.drop_level();
        let (bg_w, bg_h) = (w / 8 + 8, h / 8 + 8);
        self.level = Level {
            loaded: true,
            name: name.to_string(),
            first_name: name.to_string(),
            fg: vec![0; (w * h) as usize],
            fg_w: w,
            fg_h: h,
            bg: vec![0; (bg_w * bg_h) as usize],
            bg_w,
            bg_h,
            ..Level::default()
        };
    }

    /// Loads a level or a saved game. Returns false when there is no such file.
    pub fn load_level(&mut self, path: &str) -> bool {
        self.open_level(path, true)
    }

    /// `arrive` lets the objects of a level know that they have just been loaded. Many then move to the
    /// back, which turns their order around, and that decides who takes the first turn.
    pub fn open_level(&mut self, path: &str, arrive: bool) -> bool {
        let saved = path.starts_with("save");
        let data = if saved { self.files.read_local(path) } else { self.files.read(path) };
        let Some(file) = data.and_then(Spe::parse) else {
            self.empty_level(path, 100, 100);
            self.help_frames = -1;
            let text = self.text("no_file").replace("%s", path);
            self.show_help(&text);
            return false;
        };
        self.drop_level();
        self.read_map(&file, path);
        let has_player = file.item("player_info").is_some();

        let objects = self.read_objects(&file);
        for pair in objects.windows(2) {
            self.objs[pair[0]].next = Some(pair[1]);
        }
        self.level.first = objects.first().copied();
        self.level.last = objects.last().copied();

        self.read_lights(&file);
        self.read_links(&file, &objects);
        self.level.loaded = true;
        if has_player {
            self.read_players(&file, &objects);
        } else {
            for focus in self.players.iter().filter_map(|p| p.focus).collect::<Vec<_>>() {
                if let Some(f) = self.function_named("set_player_defaults") {
                    self.call_for(focus, f, NIL);
                }
            }
        }
        for v in &mut self.players {
            v.new_weapon = if v.has_weapon(v.current_weapon) { None } else { Some(0) };
        }

        for &o in &objects {
            let gone = self.objs[o].otype as usize >= self.types.len() || self.objs[o].x < 0 || self.objs[o].y < 0;
            if gone {
                self.delete_object(o);
            }
        }
        if !has_player {
            for o in if arrive { self.all_objects() } else { Vec::new() } {
                self.run_fun(o, FUN_RELOAD, NIL);
            }
            self.insert_players();
        }
        self.help_frames = -1;
        true
    }

    // ---- the map -------------------------------------------------------------------------------

    fn read_map(&mut self, file: &Spe, path: &str) {
        let map = |name: &str| {
            file.item(name).map(|mut b| {
                let (w, h) = (b.u32().min(10_000) as i32, b.u32().min(10_000) as i32);
                let tiles: Vec<u16> = (0..w * h).map(|_| b.u16()).collect();
                (tiles, w, h)
            })
        };
        let (fg, bg) = (map("fgmap"), map("bgmap"));
        let (mut fg, fg_w, fg_h) = fg.unwrap_or_else(|| {
            let (w, h) = bg.as_ref().map_or((100, 100), |b| (b.1, b.2));
            (vec![0; (w * h) as usize], w, h)
        });
        let (mut bg, bg_w, bg_h) = bg.unwrap_or_else(|| {
            let (w, h) = (fg_w / 8 + 8, fg_h / 8 + 8);
            (vec![0; (w * h) as usize], w, h)
        });

        let saved = file.item("player_info").is_some();
        for t in &mut fg {
            if !saved {
                *t &= !FG_SEEN;
            }
            if !matches!(self.foretiles.get((*t & FG_VALUE) as usize), Some(Some(_))) {
                *t = 0;
            }
        }
        for t in &mut bg {
            if !matches!(self.backtiles.get(*t as usize), Some(Some(_))) {
                *t = 0;
            }
        }

        let start = file.item(START_NAME).map(|mut b| b.text());
        let first_name = file.item("first name").map(|mut b| b.text()).filter(|n| !n.is_empty());
        let mut level = Level {
            name: path.to_string(),
            first_name: first_name.unwrap_or_else(|| path.to_string()),
            start: start.unwrap_or_else(|| path.to_string()),
            fg,
            fg_w,
            fg_h,
            bg,
            bg_w,
            bg_h,
            ..Level::default()
        };
        if let Some(mut b) = sized(file, "bg_scroll_rate", RC_32) {
            level.bg_xmul = b.i32();
            level.bg_xdiv = b.i32().max(1);
            level.bg_ymul = b.i32();
            level.bg_ydiv = b.i32().max(1);
        }
        if let Some(mut b) = sized(file, "area_list.v1", RC_32) {
            for _ in 0..b.u32().min(10_000) {
                level.areas.push(Area {
                    x: b.i32(),
                    y: b.i32(),
                    w: b.i32(),
                    h: b.i32(),
                    active: b.i32(),
                    ambient: b.i32(),
                    view_xoff: b.i32(),
                    view_yoff: b.i32(),
                    ambient_speed: b.i32(),
                    view_xoff_speed: b.i32(),
                    view_yoff_speed: b.i32(),
                });
            }
        }
        level.tick = sized(file, "tick_counter", RC_32).map_or(0, |mut b| b.u32());
        self.level = level;
    }

    // ---- objects -------------------------------------------------------------------------------

    /// Creates the objects of a level. The file says what the numbers in it meant when it was made,
    /// so that it still works when the scripts have changed.
    fn read_objects(&mut self, file: &Spe) -> Vec<ObjId> {
        let Some(mut b) = file.item("object_descripitions") else { return Vec::new() };
        let kinds = b.u16() as usize;
        let Some(mut names) = file.item("describe_names") else { return Vec::new() };
        let known: HashMap<String, u16> =
            self.type_names.iter().enumerate().map(|(i, n)| (n.to_string(), i as u16)).collect();
        let types: Vec<u16> = (0..kinds).map(|_| known.get(&names.text()).copied().unwrap_or(u16::MAX)).collect();

        // For every type in the file, what its states and variables are called now.
        let lists = |item: &str| {
            let mut b = file.item(item);
            let mut lists = vec![Vec::new(); kinds];
            if let Some(b) = &mut b {
                for list in &mut lists {
                    *list = (0..b.u16()).map(|_| b.text()).collect::<Vec<String>>();
                }
            }
            lists
        };
        let (state_names, var_names) = (lists("describe_states"), lists("describe_lvars"));
        let mut states: Vec<Vec<u16>> = Vec::with_capacity(kinds);
        let mut vars: Vec<Vec<Option<usize>>> = Vec::with_capacity(kinds);
        for i in 0..kinds {
            let t = self.types.get(types[i] as usize).unwrap_or(&self.no_type);
            let is = |symbol: Option<u32>, name: &str| symbol.is_some_and(|s| &*self.lisp.sym(s).name == name);
            states.push(
                state_names[i]
                    .iter()
                    .map(|n| t.seq_syms.iter().rposition(|&s| is(s, n)).map_or(STOPPED, |s| s as u16))
                    .collect(),
            );
            vars.push(
                var_names[i]
                    .iter()
                    .map(|n| t.vars.iter().rposition(|&s| is(s, n)).map(|v| t.var_index[v]))
                    .collect(),
            );
        }

        let total = file.item("object_list").map_or(0, |mut b| b.u32()).min(1_000_000) as usize;
        let Some(mut b) = sized(file, "type", RC_16) else { return Vec::new() };
        let stored: Vec<usize> = (0..total).map(|_| b.u16() as usize).collect();
        let mut objects = Vec::with_capacity(total);
        for &kind in &stored {
            let otype = types.get(kind).copied().unwrap_or(u16::MAX);
            objects.push(self.create(otype, 0, 0, true, 0));
        }

        if let Some(mut b) = sized(file, "state", RC_16) {
            for (&o, &kind) in objects.iter().zip(&stored) {
                let state = b.u16() as usize;
                let state = states.get(kind).and_then(|s| s.get(state)).copied().unwrap_or(STOPPED);
                self.objs[o].state = if self.has_sequence(o, state) { state } else { STOPPED };
            }
        }
        if let Some(mut b) = file.item("lvars") {
            'objects: for (&o, &kind) in objects.iter().zip(&stored) {
                for k in 0..b.u16() as usize {
                    if b.u8() != RC_32 {
                        break 'objects;
                    }
                    let value = b.i32();
                    if let Some(i) = vars.get(kind).and_then(|v| v.get(k)).copied().flatten() {
                        self.set_lvar(o, i, value);
                    }
                }
            }
        }
        for (i, (name, bits)) in OBJECT_VARS.iter().enumerate() {
            let Some(mut b) = sized(file, name, size_code(*bits)) else { continue };
            for &o in &objects {
                let value = match bits {
                    8 => b.u8() as i32,
                    16 => b.u16() as i32,
                    _ => b.i32(),
                };
                self.objs[o].set_var(i, value);
            }
        }
        for &o in &objects {
            if self.objs[o].frame as usize >= self.total_frames(o) {
                self.objs[o].frame = 0;
            }
            let object = &mut self.objs[o];
            (object.last_x, object.last_y) = (object.x, object.y);
        }
        objects
    }

    /// What a level holds when the player first gets there, and the number of its first step.
    pub fn level_contents(&self, path: &str) -> Option<(Vec<Piece>, u32)> {
        let file = Spe::parse(self.files.read(path)?)?;
        let kinds = file.item("object_descripitions")?.u16() as usize;
        let mut b = file.item("describe_names")?;
        let names: Vec<String> = (0..kinds).map(|_| b.text()).collect();
        let total = file.item("object_list")?.u32().min(1_000_000) as usize;
        let mut b = sized(&file, "type", RC_16)?;
        let kind_of: Vec<usize> = (0..total).map(|_| b.u16() as usize).collect();
        let all = |name: &str| {
            let bits = OBJECT_VARS.iter().find(|v| v.0 == name).map_or(32, |v| v.1);
            let mut b = sized(&file, name, size_code(bits));
            let mut next = || match (&mut b, bits) {
                (None, _) => 0,
                (Some(b), 8) => b.u8() as i32,
                (Some(b), 16) => b.u16() as i32,
                (Some(b), _) => b.i32(),
            };
            (0..total).map(|_| next()).collect::<Vec<i32>>()
        };
        let (x, y, frame) = (all("x"), all("y"), all("cur_frame"));
        let (hp, aitype) = (all("hp"), all("aitype"));
        let mut more = vec![0; total];
        if let Some(mut b) = file.item("lvars") {
            'all: for more in &mut more {
                for k in 0..b.u16() {
                    if b.u8() != RC_32 {
                        break 'all;
                    }
                    let value = b.i32();
                    if k == 0 {
                        *more = value;
                    }
                }
            }
        }
        let piece = |i: usize| Piece {
            kind: names.get(kind_of[i]).cloned().unwrap_or_default(),
            x: x[i],
            y: y[i],
            frame: frame[i],
            hp: hp[i],
            aitype: aitype[i],
            more: more[i],
        };
        let tick = sized(&file, "tick_counter", RC_32).map_or(0, |mut b| b.u32());
        Some(((0..total).map(piece).collect(), tick))
    }

    fn read_lights(&mut self, file: &Spe) {
        let Some(mut b) = file.item("lights") else { return };
        let total = b.u32().min(100_000);
        b.u32();
        for _ in 0..total {
            let [x, y, xshift, yshift, inner, outer] = [0; 6].map(|_| b.i32());
            let kind = b.u8();
            let light = self.new_light(kind, x, y, inner, outer, xshift, yshift);
            self.lights.push(light);
        }
    }

    /// The numbers in the file count the objects from one.
    fn read_links(&mut self, file: &Spe, objects: &[ObjId]) {
        let find = |list: &[ObjId], n: i32| list.get((n as usize).wrapping_sub(1)).copied();
        if let Some(mut b) = sized(file, "object_links", RC_32) {
            // Links to the players were saved as negative numbers.
            let mut players = Vec::new();
            for focus in self.players.iter().filter_map(|p| p.focus) {
                players.push(focus);
                players.extend(&self.objs[focus].objs);
            }
            for _ in 0..b.u32().min(1_000_000) {
                let (from, to) = (b.i32(), b.i32());
                let to = if to > 0 { find(objects, to) } else { find(&players, to.wrapping_neg()) };
                if let (Some(from), Some(to)) = (find(objects, from), to) {
                    self.link_object(from, to);
                }
            }
        }
        if let Some(mut b) = sized(file, "light_links", RC_32) {
            for _ in 0..b.u32().min(1_000_000) {
                let (from, light) = (b.i32(), b.i32());
                let light = self.lights.get((light as usize).wrapping_sub(1)).map(|l| l.id);
                if let (Some(from), Some(light)) = (find(objects, from), light) {
                    self.link_light(from, light);
                }
            }
        }
    }

    // ---- the players in a saved game -----------------------------------------------------------

    fn read_players(&mut self, file: &Spe, objects: &[ObjId]) {
        for v in std::mem::take(&mut self.players) {
            if let Some(focus) = v.focus {
                self.objs.remove(focus);
            }
        }
        let Some(mut b) = file.item("player_info") else { return };
        for number in 0..b.u32().min(8) {
            let focus = objects.get((b.u32() as usize).wrapping_sub(1)).copied();
            let mut v = View::new(focus, number as i32, self.weapon_types.len());
            v.weapons.fill(-1);
            if let Some(f) = focus {
                self.objs[f].controller = Some(number as usize);
            }
            self.players.push(v);
        }
        for name in VIEW_VARS {
            let mut b = sized(file, name, RC_32);
            for v in &mut self.players {
                v.set_var(name, b.as_mut().map_or(0, |b| b.i32()));
            }
        }
        self.rand_on = sized(file, "random_start", RC_32).map_or(0, |mut b| b.u32() as u16);
        if let Some(mut b) = sized(file, "weapon_array", RC_32) {
            let total = b.u32().min(1000) as usize;
            for v in &mut self.players {
                for i in 0..total {
                    let ammo = b.i32();
                    if let Some(w) = v.weapons.get_mut(i) {
                        *w = ammo;
                    }
                }
            }
        }
        if let Some(mut b) = file.item("player_names") {
            for v in &mut self.players {
                v.name = b.text();
            }
        }
        for i in 0..self.players.len() {
            if let Some(focus) = self.players[i].focus {
                let tint = self.players[i].tint;
                self.set_tint(focus, tint);
                self.set_team(focus, 0);
            }
        }
    }

    // ---- saving --------------------------------------------------------------------------------

    /// Saves the game.
    pub fn save_level(&mut self, path: &str) -> bool {
        let data = self.level_data();
        let ok = self.files.write_local(path, &data);
        if !ok {
            self.show_help("Unable to open file for saving");
        }
        ok
    }

    fn level_data(&self) -> Vec<u8> {
        let objects = self.all_objects();
        let numbers: HashMap<ObjId, u32> = objects.iter().enumerate().map(|(i, &o)| (o, i as u32 + 1)).collect();
        let mut w = Writer::default();
        let mut add = |name: &str, kind: u8, fill: &dyn Fn(&mut Out)| {
            let mut out = Out(Vec::new());
            fill(&mut out);
            w.add(kind, name, out.0);
        };
        const DATA: u8 = spe::DATA_ARRAY;
        let level = &self.level;

        add("Copyright 1995 Crack dot Com, All Rights reserved", DATA, &|_| {});
        add("first name", DATA, &|o| o.text(&level.first_name));
        add(START_NAME, DATA, &|o| o.text(&level.start));
        add("fgmap", spe::GRUE_FGMAP, &|o| write_map(o, &level.fg, level.fg_w, level.fg_h));
        add("bgmap", spe::GRUE_BGMAP, &|o| write_map(o, &level.bg, level.bg_w, level.bg_h));
        add("bg_scroll_rate", DATA, &|o| {
            o.u8(RC_32);
            for n in [level.bg_xmul, level.bg_xdiv, level.bg_ymul, level.bg_ydiv] {
                o.i32(n);
            }
        });
        add("area_list.v1", DATA, &|o| {
            o.u8(RC_32);
            o.u32(level.areas.len() as u32);
            for a in &level.areas {
                let place = [a.x, a.y, a.w, a.h, a.active, a.ambient, a.view_xoff, a.view_yoff];
                let speed = [a.ambient_speed, a.view_xoff_speed, a.view_yoff_speed];
                for n in place.into_iter().chain(speed) {
                    o.i32(n);
                }
            }
        });
        add("tick_counter", DATA, &|o| {
            o.u8(RC_32);
            o.u32(level.tick);
        });

        add("object_descripitions", DATA, &|o| o.u16(self.types.len() as u16));
        add("describe_names", DATA, &|o| {
            for n in &self.type_names {
                o.text(n);
            }
        });
        add("describe_states", DATA, &|o| {
            for t in &self.types {
                let states = t.seq.iter().zip(&t.seq_syms).filter(|s| s.0.is_some());
                let names: Vec<u32> = states.filter_map(|s| *s.1).collect();
                o.u16(names.len() as u16);
                for s in names {
                    o.text(&self.lisp.sym(s).name);
                }
            }
        });
        add("describe_lvars", DATA, &|o| {
            for t in &self.types {
                o.u16(t.total_vars as u16);
                for x in 0..t.total_vars {
                    for (v, _) in t.vars.iter().zip(&t.var_index).filter(|v| *v.1 == x) {
                        if let Some(s) = v {
                            o.text(&self.lisp.sym(*s).name);
                        }
                    }
                }
            }
        });

        add("object_list", DATA, &|o| o.u32(objects.len() as u32));
        add("type", DATA, &|o| {
            o.u8(RC_16);
            for &id in &objects {
                o.u16(self.objs[id].otype);
            }
        });
        add("state", DATA, &|o| {
            o.u8(RC_16);
            for &id in &objects {
                let t = self.type_of(id);
                let before = t.seq.iter().take(self.objs[id].state as usize).filter(|s| s.is_some()).count();
                o.u16(before as u16);
            }
        });
        add("lvars", DATA, &|o| {
            for &id in &objects {
                let total = self.type_of(id).total_vars;
                o.u16(total as u16);
                for i in 0..total {
                    o.u8(RC_32);
                    o.i32(self.lvar(id, i));
                }
            }
        });
        for (i, (name, bits)) in OBJECT_VARS.iter().enumerate() {
            add(name, DATA, &|o| {
                o.u8(size_code(*bits));
                for &id in &objects {
                    let v = self.objs[id].var(i);
                    match bits {
                        8 => o.u8(v as u8),
                        16 => o.u16(v as u16),
                        _ => o.i32(v),
                    }
                }
            });
        }

        add("lights", spe::LIGHT_LIST, &|o| {
            o.u32(self.lights.len() as u32);
            o.u32(0);
            for l in &self.lights {
                let Light { x, y, xshift, yshift, inner, outer, .. } = *l;
                for n in [x, y, xshift, yshift, inner, outer] {
                    o.i32(n);
                }
                o.u8(l.kind);
            }
        });
        add("object_links", DATA, &|o| {
            o.u8(RC_32);
            o.u32(objects.iter().map(|&id| self.objs[id].objs.len() as u32).sum());
            for (i, &id) in objects.iter().enumerate() {
                for other in &self.objs[id].objs {
                    o.u32(i as u32 + 1);
                    o.u32(numbers.get(other).copied().unwrap_or(0));
                }
            }
        });
        add("light_links", DATA, &|o| {
            o.u8(RC_32);
            o.u32(objects.iter().map(|&id| self.objs[id].lights.len() as u32).sum());
            for (i, &id) in objects.iter().enumerate() {
                for &light in &self.objs[id].lights {
                    o.u32(i as u32 + 1);
                    o.u32(self.lights.iter().position(|l| l.id == light).map_or(0, |p| p as u32 + 1));
                }
            }
        });

        add("player_info", DATA, &|o| {
            o.u32(self.players.len() as u32);
            for v in &self.players {
                o.u32(v.focus.and_then(|f| numbers.get(&f).copied()).unwrap_or(0));
            }
        });
        for name in VIEW_VARS {
            add(name, DATA, &|o| {
                o.u8(RC_32);
                for v in &self.players {
                    o.i32(v.var(name));
                }
            });
        }
        add("random_start", DATA, &|o| {
            o.u8(RC_32);
            o.u32(self.rand_on as u32);
        });
        add("weapon_array", DATA, &|o| {
            o.u8(RC_32);
            o.u32(self.weapon_types.len() as u32);
            for v in &self.players {
                for &w in &v.weapons {
                    o.i32(w);
                }
            }
        });
        add("player_names", DATA, &|o| {
            for v in &self.players {
                o.text(&v.name);
            }
        });
        let empty = Image::new(160, 100);
        let picture = self.thumbnail.as_ref().unwrap_or(&empty);
        add("thumb nail", spe::IMAGE, &|o| {
            o.u16(picture.w as u16);
            o.u16(picture.h as u16);
            o.0.extend_from_slice(&picture.data);
        });
        w.finish()
    }
}

fn write_map(o: &mut Out, tiles: &[u16], w: i32, h: i32) {
    o.u32(w as u32);
    o.u32(h as u32);
    for &t in tiles {
        o.u16(t);
    }
}
