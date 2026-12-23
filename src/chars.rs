//! How the scripts describe the types of objects and the tiles. Follows `chars.cpp` and `loader2.cpp`.

use std::rc::Rc;

use crate::assets::AssetId;
use crate::engine::Engine;
use crate::lisp::{Node, SymId, V};
use crate::object::*;
use crate::spe;

/// Grows a list so that `index` is inside it.
fn reach<T: Clone + Default>(list: &mut Vec<T>, index: usize) {
    if list.len() <= index {
        list.resize(index + 1, T::default());
    }
}

/// The number at the start of a tile's name.
fn leading_number(name: &str) -> Option<usize> {
    let name = name.trim_start();
    let end = name.find(|c: char| !c.is_ascii_digit()).unwrap_or(name.len());
    name[..end].parse().ok()
}

impl Engine {
    /// Gives an item of a file a number. A missing item is an error in the script, but not a reason
    /// to stop.
    pub fn register(&mut self, path: &str, name: &str, kind: u8) -> AssetId {
        match self.assets.register(&self.files, path, name, kind) {
            Ok(id) => id,
            Err(id) => {
                self.script_error(&format!("{path} has no {name}"));
                id
            }
        }
    }

    /// The same for a name that a script gives as `"item"` or as `("file" . "item")`.
    pub fn register_object(&mut self, path: &str, item: V, kind: u8) -> AssetId {
        if let Node::Cons(file, name) = *self.lisp.node(item) {
            let (file, name) = (self.string_of(file), self.string_of(name));
            self.register(&file, &name, kind)
        } else {
            let name = self.string_of(item);
            self.register(path, &name, kind)
        }
    }

    /// The second part of the pair that starts with a symbol, as in `(start_hp 50)`.
    fn property(&mut self, mut list: V, name: &str) -> Option<V> {
        let symbol = self.lisp.sym_node(name);
        while list.truthy() {
            let pair = self.car(list);
            if self.car(pair) == symbol {
                return Some(self.lisp.cadr(pair));
            }
            list = self.cdr(list);
        }
        None
    }

    /// `def_char`: the first argument is the type's name, the others are lists of properties.
    pub fn define_type(&mut self, args: V) -> V {
        let Some(symbol) = self.lisp.as_symbol(self.car(args)) else {
            self.script_error("def_char needs a name");
            return V::default();
        };
        let number = self.types.len();
        self.lisp.set_number(symbol, number as i32);
        let name = self.lisp.name(symbol);

        let mut t = CharType { abil: ABILITIES.map(|a| a.1), ..CharType::default() };
        let mut fields = self.cdr(args);
        while fields.truthy() {
            let field = self.car(fields);
            fields = self.cdr(fields);
            let kind = self.lisp.as_symbol(self.car(field)).map(|s| self.lisp.name(s));
            let list = self.cdr(field);
            match kind.as_deref().unwrap_or("") {
                "abilities" => {
                    for (i, (ability, _)) in ABILITIES.iter().enumerate() {
                        if let Some(v) = self.property(list, ability) {
                            t.abil[i] = self.eval_num(v);
                        }
                    }
                }
                "funs" => {
                    for (i, fun) in FUN_NAMES.iter().enumerate() {
                        if let Some(f) = self.property(list, fun).and_then(|f| self.lisp.as_symbol(f)) {
                            t.funs[i] = Some(f);
                        }
                    }
                }
                "flags" => {
                    for (i, flag) in CFLAG_NAMES.iter().enumerate() {
                        if let Some(f) = self.property(list, flag) {
                            if self.eval(f).truthy() {
                                t.cflags |= 1 << i;
                            }
                        }
                    }
                    if t.flag(CFLAG_IS_WEAPON) {
                        self.weapon_types.push(number as u16);
                    }
                }
                "range" => t.range = (self.eval_num(self.car(list)), self.eval_num(self.lisp.cadr(list))),
                "draw_range" => t.draw_range = (self.eval_num(self.car(list)), self.eval_num(self.lisp.cadr(list))),
                "states" => self.define_states(&mut t, list),
                "fields" => {
                    let mut list = list;
                    while list.truthy() {
                        let field = self.car(list);
                        let real = self.eval(self.car(field));
                        let real = self.string_of(real);
                        let shown = self.eval(self.lisp.cadr(field));
                        let shown = self.string_of(shown);
                        t.fields.push((real, shown));
                        list = self.cdr(list);
                    }
                }
                "logo" => {
                    let file = self.eval(self.car(list));
                    let file = self.string_of(file);
                    let item = self.eval(self.lisp.cadr(list));
                    let item = self.string_of(item);
                    t.logo = Some(self.register(&file, &item, spe::IMAGE));
                }
                "vars" => {
                    let mut list = list;
                    while list.truthy() {
                        match self.lisp.as_symbol(self.car(list)) {
                            Some(v) => self.define_var(&mut t, v),
                            None => self.script_error("a variable needs a name"),
                        }
                        list = self.cdr(list);
                    }
                }
                other => {
                    let what = format!("{other} is not a property of a type");
                    self.script_error(&what);
                }
            }
        }
        if !t.has_sequence(STOPPED) {
            self.script_error(&format!("{name} has no stopped state"));
        }
        self.types.push(Rc::new(t));
        self.type_names.push(name);
        self.lisp.num(number as i32)
    }

    /// The pictures of each state: first the file, then pairs of a state and its frames.
    fn define_states(&mut self, t: &mut CharType, list: V) {
        let file = self.eval(self.car(list));
        let file = self.string_of(file);
        let mut list = self.cdr(list);
        while list.truthy() {
            let state = self.car(list);
            list = self.cdr(list);
            let Some(symbol) = self.lisp.as_symbol(self.car(state)) else {
                self.script_error("a state needs a name");
                continue;
            };
            // A state that other types have too keeps its number.
            let number = match self.lisp.defined(symbol).and_then(|v| self.lisp.number(v)) {
                Some(n) => n as usize,
                None => {
                    let n = t.seq.len().max(MAX_STATE);
                    self.lisp.set_number(symbol, n as i32);
                    n
                }
            };
            if number > 10_000 {
                self.script_error("this state has a strange number");
                continue;
            }
            reach(&mut t.seq, number);
            reach(&mut t.seq_syms, number);
            if t.seq[number].is_some() {
                let name = self.lisp.name(symbol);
                self.script_error(&format!("state {name} shares its number with another one"));
            }

            let frames = self.eval(self.lisp.cadr(state));
            let mut pictures = Vec::new();
            if self.lisp.string_bytes(frames).is_some() {
                pictures.push(self.register_object(&file, frames, spe::CHARACTER2));
            } else {
                let mut frames = frames;
                while frames.truthy() {
                    pictures.push(self.register_object(&file, self.car(frames), spe::CHARACTER2));
                    frames = self.cdr(frames);
                }
            }
            t.seq[number] = Some(Rc::new(pictures));
            t.seq_syms[number] = Some(symbol);
        }
    }

    /// A variable of its own. Types that use the same name share the number behind it.
    fn define_var(&mut self, t: &mut CharType, symbol: SymId) {
        let index = match self.lisp.defined(symbol).map(|v| self.lisp.node(v).clone()) {
            Some(Node::ObjVar(i)) => i as usize,
            Some(_) => {
                let name = self.lisp.name(symbol);
                self.script_error(&format!("{name} already has a value and cannot be a variable of a type"));
                return;
            }
            None => {
                // The last free number, like the original.
                let free = t.vars.iter().rposition(|v| v.is_none()).unwrap_or(t.vars.len());
                let v = self.lisp.alloc(Node::ObjVar(free as u16));
                self.lisp.set_value(symbol, v);
                free
            }
        };
        reach(&mut t.vars, index);
        reach(&mut t.var_index, index);
        if t.vars[index].is_some() {
            let name = self.lisp.name(symbol);
            self.script_error(&format!("variable {name} shares its number with another one"));
            return;
        }
        t.vars[index] = Some(symbol);
        t.var_index[index] = t.total_vars;
        t.total_vars += 1;
    }

    /// Adds the tiles of some files. Their names are their numbers, and later files win.
    pub fn load_tiles(&mut self, files: &[String]) {
        for path in files {
            let Some(s) = self.assets.spe(&self.files, path) else {
                self.script_error(&format!("cannot read the tiles in {path}"));
                continue;
            };
            for e in s.entries.iter().filter(|e| matches!(e.kind, spe::FORETILE | spe::BACKTILE)) {
                let Some(number) = leading_number(&e.name).filter(|&n| n < 0x4000) else {
                    self.script_error(&format!("tile {} in {path} has no number", e.name));
                    continue;
                };
                let id = self.register(path, &e.name, e.kind);
                let tiles = if e.kind == spe::FORETILE { &mut self.foretiles } else { &mut self.backtiles };
                reach(tiles, number);
                tiles[number] = Some(id);
            }
        }
    }
}
