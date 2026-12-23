//! Runs Abuse's Lisp. Follows `lisp/lisp.cpp` from the original source.
//!
//! This is not quite Common Lisp, and the scripts rely on the differences: `cond` takes one list of
//! clauses and tries every one of them, `let` assigns in order, `do` does not assign its step
//! values, and `mapcar` evaluates each element again.
//!
//! The original stops the program at the first script error. Here the error goes to the log, the
//! form evaluates to `nil`, and the game carries on.

use crate::engine::Engine;
use crate::lisp::{Node, Ptr, Reader, SymId, NIL, V};
use crate::object::ObjId;
use crate::trig;

/// Names and argument limits of the interpreter's own functions, in the original's order.
/// -1 as a minimum means that nothing is checked, -1 as a maximum that there is none.
const SYS_FUNCS: &[(&str, i32, i32)] = &[
    ("print", 1, -1),
    ("car", 1, 1),
    ("cdr", 1, 1),
    ("length", 0, -1),
    ("list", 0, -1),
    ("cons", 2, 2),
    ("quote", 1, 1),
    ("eq", 2, 2),
    ("+", 0, -1),
    ("-", 1, -1),
    ("if", 2, 3),
    ("setf", 2, 2),
    ("symbol-list", 0, 0),
    ("assoc", 2, 2),
    ("null", 1, 1),
    ("acons", 2, 2),
    ("pairlis", 2, 2),
    ("let", 1, -1),
    ("defun", 2, -1),
    ("atom", 1, 1),
    ("not", 1, 1),
    ("and", -1, -1),
    ("or", -1, -1),
    ("progn", -1, -1),
    ("equal", 2, 2),
    ("concatenate", 1, -1),
    ("char-code", 1, 1),
    ("code-char", 1, 1),
    ("*", -1, -1),
    ("/", 1, -1),
    ("cond", -1, -1),
    ("select", 1, -1),
    ("function", 1, 1),
    ("mapcar", 2, -1),
    ("funcall", 1, -1),
    (">", 2, 2),
    ("<", 2, 2),
    ("tmp-space", 0, 0),
    ("perm-space", 0, 0),
    ("symbol-name", 1, 1),
    ("trace", 0, -1),
    ("untrace", 0, -1),
    ("digstr", 2, 2),
    ("compile-file", 1, 1),
    ("abs", 1, 1),
    ("min", 2, 2),
    ("max", 2, 2),
    (">=", 2, 2),
    ("<=", 2, 2),
    ("backquote", 1, 1),
    ("comma", 1, 1),
    ("nth", 2, 2),
    ("resize-tmp", 1, 1),
    ("resize-perm", 1, 1),
    ("cos", 1, 1),
    ("sin", 1, 1),
    ("atan2", 2, 2),
    ("enum", 1, -1),
    ("quit", 0, 0),
    ("eval", 1, 1),
    ("break", 0, 0),
    ("mod", 2, 2),
    ("write_profile", 1, 1),
    ("setq", 2, 2),
    ("for", 4, -1),
    ("open_file", 2, -1),
    ("load", 1, 1),
    ("bit-and", 1, -1),
    ("bit-or", 1, -1),
    ("bit-xor", 1, -1),
    ("make-array", 1, -1),
    ("aref", 2, 2),
    ("if-1progn", 2, 3),
    ("if-2progn", 2, 3),
    ("if-12progn", 2, 3),
    ("eq0", 1, 1),
    ("preport", 1, 1),
    ("search", 2, 2),
    ("elt", 2, 2),
    ("listp", 1, 1),
    ("numberp", 1, 1),
    ("do", 2, 3),
    ("gc", 0, 0),
    ("schar", 2, 2),
    ("symbolp", 1, 1),
    ("num2str", 1, 1),
    ("nconc", 2, -1),
    ("first", 1, 1),
    ("second", 1, 1),
    ("third", 1, 1),
    ("fourth", 1, 1),
    ("fifth", 1, 1),
    ("sixth", 1, 1),
    ("seventh", 1, 1),
    ("eighth", 1, 1),
    ("ninth", 1, 1),
    ("tenth", 1, 1),
    ("substr", 3, 3),
    ("local_load", 1, 1),
];

/// The evaluated arguments of an engine function. They sit on the Lisp stack.
#[derive(Clone, Copy)]
pub struct Args {
    base: usize,
    pub n: usize,
}

impl Engine {
    pub(crate) fn define_system_functions(&mut self) {
        for (i, &(name, ..)) in SYS_FUNCS.iter().enumerate() {
            let f = self.lisp.alloc(Node::Sys(i as u16));
            let s = self.lisp.symbol(name);
            self.lisp.syms[s as usize].func = f;
        }
    }

    // ---- shorthand -----------------------------------------------------------------------------

    #[inline]
    pub fn car(&self, v: V) -> V {
        self.lisp.car(v)
    }

    #[inline]
    pub fn cdr(&self, v: V) -> V {
        self.lisp.cdr(v)
    }

    /// Argument `i` of an engine function, or `nil` when there is none.
    #[inline]
    pub fn arg(&self, a: Args, i: usize) -> V {
        if i < a.n {
            self.lisp.stack[a.base + i]
        } else {
            NIL
        }
    }

    /// Argument `i` as a number.
    #[inline]
    pub fn argn(&mut self, a: Args, i: usize) -> i32 {
        let v = self.arg(a, i);
        self.number(v)
    }

    pub fn arg_string(&mut self, a: Args, i: usize) -> String {
        let v = self.arg(a, i);
        self.string_of(v)
    }

    pub fn arg_obj(&mut self, a: Args, i: usize) -> Option<ObjId> {
        let v = self.arg(a, i);
        self.obj_of(v)
    }

    /// A number, or an error and zero.
    #[inline]
    pub fn number(&mut self, v: V) -> i32 {
        match self.lisp.number(v) {
            Some(n) => n,
            None => {
                self.wrong_type(v, "a number");
                0
            }
        }
    }

    pub fn fixed_of(&mut self, v: V) -> i32 {
        match self.lisp.fixed_value(v) {
            Some(n) => n,
            None => {
                self.wrong_type(v, "a number");
                0
            }
        }
    }

    pub fn string_of(&mut self, v: V) -> String {
        match self.lisp.string(v) {
            Some(s) => s,
            None => {
                self.wrong_type(v, "a string");
                String::new()
            }
        }
    }

    /// The game object behind a pointer. `nil` is no object.
    pub fn obj_of(&mut self, v: V) -> Option<ObjId> {
        match self.lisp.node(v) {
            Node::Ptr(Ptr::Obj(o)) => Some(*o),
            _ if v.is_nil() => None,
            _ => {
                self.wrong_type(v, "an object");
                None
            }
        }
    }

    pub fn light_of(&mut self, v: V) -> Option<u32> {
        match self.lisp.node(v) {
            Node::Ptr(Ptr::Light(l)) => Some(*l),
            _ if v.is_nil() => None,
            _ => {
                self.wrong_type(v, "a light");
                None
            }
        }
    }

    #[cold]
    fn wrong_type(&mut self, v: V, expected: &str) {
        let what = self.lisp.show(v);
        self.script_error(&format!("{what} is not {expected}"));
    }

    /// Evaluates a form as a number.
    pub fn eval_num(&mut self, form: V) -> i32 {
        let v = self.eval(form);
        self.number(v)
    }

    fn first_two(&mut self, args: V) -> (V, V) {
        let a = self.eval(self.car(args));
        let b = self.eval(self.lisp.cadr(args));
        (a, b)
    }

    fn two_numbers(&mut self, args: V) -> (i32, i32) {
        let a = self.eval_num(self.car(args));
        let b = self.eval_num(self.lisp.cadr(args));
        (a, b)
    }

    /// The value of a global variable, or `None` while it has none.
    pub fn global(&self, name: &str) -> Option<V> {
        self.lisp.find_symbol(name).and_then(|s| self.lisp.defined(s))
    }

    /// The number in a global variable, or `or` when it holds something else.
    pub fn global_number(&self, name: &str, or: i32) -> i32 {
        match self.global(name).map(|v| self.lisp.node(v)) {
            Some(Node::Num(n)) => *n,
            Some(Node::Fixed(x)) => *x >> 16,
            _ => or,
        }
    }

    /// A text from the language file, like the original's `symbol_str`.
    pub fn text(&self, name: &str) -> String {
        self.global(name).and_then(|v| self.lisp.string(v)).unwrap_or_else(|| name.to_string())
    }

    /// The symbol of a function that a script has defined.
    pub fn function_named(&self, name: &str) -> Option<SymId> {
        self.lisp.find_symbol(name).filter(|&s| self.lisp.sym(s).func != self.lisp.known.undefined)
    }

    // ---- calling -------------------------------------------------------------------------------

    /// Evaluates a form.
    pub fn eval(&mut self, v: V) -> V {
        match *self.lisp.node(v) {
            Node::Cons(f, args) => match *self.lisp.node(f) {
                Node::Sym(s) => self.call(s, args),
                _ => {
                    self.wrong_type(f, "a function name");
                    NIL
                }
            },
            Node::Sym(s) => {
                let value = self.lisp.syms[s as usize].value;
                if v == self.lisp.known.t {
                    v
                } else if let Node::ObjVar(i) = *self.lisp.node(value) {
                    let n = self.object_var(i);
                    self.lisp.num(n)
                } else {
                    value
                }
            }
            Node::Num(_) | Node::Fixed(_) | Node::Char(_) | Node::Str(_) | Node::Ptr(_) => v,
            _ => NIL,
        }
    }

    pub fn eval_block(&mut self, mut list: V) -> V {
        let mut ret = NIL;
        while let Node::Cons(form, rest) = *self.lisp.node(list) {
            ret = self.eval(form);
            list = rest;
        }
        ret
    }

    /// Calls a function by its symbol. The arguments have not been evaluated yet.
    pub fn call(&mut self, name: SymId, args: V) -> V {
        let func = self.lisp.syms[name as usize].func;
        self.call_function(name, func, args)
    }

    /// Calls a global function by name, if a script has defined it.
    pub fn call_named(&mut self, name: &str, args: &[V]) -> Option<V> {
        let s = self.function_named(name)?;
        let args = self.lisp.list(args);
        Some(self.call(s, args))
    }

    /// Runs one of an object's functions with that object as the current one.
    pub fn call_for(&mut self, obj: ObjId, function: SymId, args: V) -> V {
        let old = std::mem::replace(&mut self.cur, obj);
        let ret = self.call(function, args);
        self.cur = old;
        ret
    }

    fn call_function(&mut self, name: SymId, func: V, args: V) -> V {
        let (number, returns_bool) = match *self.lisp.node(func) {
            Node::User(params, body) => return self.call_user(name, params, body, args),
            Node::Sys(n) => {
                let (_, min, max) = SYS_FUNCS[n as usize];
                if !self.arguments_fit(name, args, min, max) {
                    return NIL;
                }
                return self.call_system(n, args);
            }
            Node::LFun(n) => {
                let (min, max) = self.lfun_limits[n as usize];
                if !self.arguments_fit(name, args, min, max) {
                    return NIL;
                }
                return self.call_lisp_native(n, args);
            }
            Node::CFun(n) => (n, false),
            Node::CBool(n) => (n, true),
            _ => {
                let name = self.lisp.name(name);
                self.script_error(&format!("{name} is not a function"));
                return NIL;
            }
        };
        let (min, max) = self.cfun_limits[number as usize];
        if !self.arguments_fit(name, args, min, max) {
            return NIL;
        }

        let base = self.lisp.stack.len();
        let mut list = args;
        while let Node::Cons(form, rest) = *self.lisp.node(list) {
            let v = self.eval(form);
            self.lisp.stack.push(v);
            list = rest;
        }
        let a = Args { base, n: self.lisp.stack.len() - base };
        let ret = self.call_native(number, a);
        self.lisp.stack.truncate(base);
        if returns_bool {
            self.lisp.bool(ret != 0)
        } else {
            self.lisp.num(ret)
        }
    }

    fn arguments_fit(&mut self, name: SymId, args: V, min: i32, max: i32) -> bool {
        if min == -1 {
            return true;
        }
        let n = self.lisp.len(args) as i32;
        let wrong = if n < min {
            "few"
        } else if max != -1 && n > max {
            "many"
        } else {
            return true;
        };
        let name = self.lisp.name(name);
        self.script_error(&format!("too {wrong} parameters for {name}"));
        false
    }

    fn call_user(&mut self, name: SymId, params: V, body: V, mut args: V) -> V {
        self.depth += 1;
        if self.depth > 400 {
            self.depth -= 1;
            let name = self.lisp.name(name);
            self.script_error(&format!("{name} calls itself too deeply"));
            return NIL;
        }

        // Variables have dynamic scope: the old values wait on the stack until the call is over.
        let base = self.lisp.stack.len();
        let mut p = params;
        while let Node::Cons(s, rest) = *self.lisp.node(p) {
            let old = self.lisp.as_symbol(s).map_or(NIL, |s| self.lisp.sym(s).value);
            self.lisp.stack.push(old);
            p = rest;
        }
        let count = self.lisp.stack.len() - base;

        for _ in 0..count {
            let v = if args.is_nil() {
                let name = self.lisp.name(name);
                self.script_error(&format!("too few parameters for {name}"));
                NIL
            } else {
                self.eval(self.car(args))
            };
            self.lisp.stack.push(v);
            args = self.cdr(args);
        }
        self.bind(params, base + count);

        let ret = self.eval_block(body);

        self.bind(params, base);
        self.lisp.stack.truncate(base);
        self.depth -= 1;
        ret
    }

    /// Gives each symbol in a list the matching value from the stack.
    fn bind(&mut self, mut params: V, mut from: usize) {
        while let Node::Cons(s, rest) = *self.lisp.node(params) {
            if let Some(s) = self.lisp.as_symbol(s) {
                let v = self.lisp.stack[from];
                self.lisp.set_value(s, v);
            }
            from += 1;
            params = rest;
        }
    }

    // ---- the interpreter's own functions -------------------------------------------------------

    fn call_system(&mut self, number: u16, args: V) -> V {
        match number {
            // print
            0 => {
                let mut ret = NIL;
                let mut list = args;
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    ret = self.eval(form);
                    self.print(ret);
                    list = rest;
                }
                ret
            }
            // car, cdr
            1 => {
                let v = self.eval(self.car(args));
                self.car(v)
            }
            2 => {
                let v = self.eval(self.car(args));
                self.cdr(v)
            }
            // length
            3 => {
                let v = self.eval(self.car(args));
                let n = match self.lisp.node(v) {
                    Node::Str(s) => s.len(),
                    _ => self.lisp.len(v),
                };
                self.lisp.num(n as i32)
            }
            // list
            4 => {
                let (mut first, mut last) = (NIL, NIL);
                let mut list = args;
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    let v = self.eval(form);
                    let cell = self.lisp.cons(v, NIL);
                    if first.is_nil() {
                        first = cell;
                    } else {
                        self.lisp.set_cdr(last, cell);
                    }
                    last = cell;
                    list = rest;
                }
                first
            }
            // cons
            5 => {
                let (a, b) = self.first_two(args);
                self.lisp.cons(a, b)
            }
            // quote
            6 => self.car(args),
            // eq
            7 => {
                let (a, b) = self.first_two(args);
                self.lisp.bool(self.lisp.eq(a, b))
            }
            // +
            8 => {
                let mut sum = 0i32;
                let mut list = args;
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    sum = sum.wrapping_add(self.eval_num(form));
                    list = rest;
                }
                self.lisp.num(sum)
            }
            // -
            9 => {
                let mut n = self.eval_num(self.car(args));
                let mut list = self.cdr(args);
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    n = n.wrapping_sub(self.eval_num(form));
                    list = rest;
                }
                self.lisp.num(n)
            }
            // if
            10 => {
                let rest = self.cdr(args);
                if self.eval(self.car(args)).truthy() {
                    self.eval(self.car(rest))
                } else {
                    self.eval(self.lisp.cadr(rest))
                }
            }
            // setf, setq
            11 | 63 => self.set(args),
            // symbol-list
            12 => NIL,
            // assoc
            13 => {
                let (item, mut list) = self.first_two(args);
                while let Node::Cons(pair, rest) = *self.lisp.node(list) {
                    if self.lisp.eq(self.car(pair), item) {
                        return pair;
                    }
                    list = rest;
                }
                NIL
            }
            // null, not
            14 | 20 => {
                let v = self.eval(self.car(args));
                self.lisp.bool(v.is_nil())
            }
            // acons
            15 => {
                let (a, b) = self.first_two(args);
                self.lisp.cons(a, b)
            }
            // pairlis
            16 => {
                let (mut a, mut b) = self.first_two(args);
                let tail = self.eval(self.lisp.caddr(args));
                let mut pairs = Vec::new();
                while a.truthy() && b.truthy() {
                    let pair = self.lisp.cons(self.car(a), self.car(b));
                    pairs.push(pair);
                    (a, b) = (self.cdr(a), self.cdr(b));
                }
                pairs.into_iter().rev().fold(tail, |list, pair| self.lisp.cons(pair, list))
            }
            // let
            17 => self.let_block(args),
            // defun
            18 => {
                let name = self.car(args);
                let Some(s) = self.lisp.as_symbol(name) else {
                    self.script_error("defun: expected a symbol");
                    return NIL;
                };
                let rest = self.cdr(args);
                let (params, body) = (self.car(rest), self.cdr(rest));
                let f = self.lisp.alloc(Node::User(params, body));
                self.lisp.syms[s as usize].func = f;
                name
            }
            // atom
            19 => {
                let v = self.eval(self.car(args));
                self.lisp.bool(!self.lisp.is_cons(v))
            }
            // and
            21 => {
                let mut list = args;
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    if self.eval(form).is_nil() {
                        return NIL;
                    }
                    list = rest;
                }
                self.lisp.known.t
            }
            // or
            22 => {
                let mut list = args;
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    if self.eval(form).truthy() {
                        return self.lisp.known.t;
                    }
                    list = rest;
                }
                NIL
            }
            // progn
            23 => self.eval_block(args),
            // equal
            24 => {
                let (a, b) = self.first_two(args);
                self.lisp.bool(self.lisp.equal(a, b))
            }
            // concatenate
            25 => self.concatenate(args),
            // char-code
            26 => {
                let v = self.eval_num(self.car(args));
                self.lisp.num(v)
            }
            // code-char
            27 => {
                let v = self.eval_num(self.car(args));
                self.lisp.alloc(Node::Char(v as u16))
            }
            // *
            28 => self.multiply(args),
            // /
            29 => {
                let mut quotient = self.eval_num(self.car(args));
                let mut list = self.cdr(args);
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    let by = self.eval_num(form);
                    if by == 0 {
                        self.script_error("division by zero");
                        return self.lisp.num(0);
                    }
                    quotient = quotient.wrapping_div(by);
                    list = rest;
                }
                self.lisp.num(quotient)
            }
            // cond: one list of clauses, and a later match replaces an earlier one
            30 => {
                let mut ret = NIL;
                let mut list = self.car(args);
                while let Node::Cons(clause, rest) = *self.lisp.node(list) {
                    if self.eval(self.car(clause)).truthy() {
                        ret = self.eval(self.lisp.cadr(clause));
                    }
                    list = rest;
                }
                ret
            }
            // select
            31 => {
                let selector = self.eval(self.car(args));
                let mut list = self.cdr(args);
                while let Node::Cons(case, rest) = *self.lisp.node(list) {
                    let key = self.eval(self.car(case));
                    if self.lisp.equal(selector, key) {
                        return self.eval_block(self.cdr(case));
                    }
                    list = rest;
                }
                NIL
            }
            // function
            32 => {
                let v = self.eval(self.car(args));
                self.lisp.as_symbol(v).map_or(NIL, |s| self.lisp.sym(s).func)
            }
            // mapcar
            33 => self.mapcar(args),
            // funcall
            34 => {
                let f = self.eval(self.car(args));
                self.call_value(f, self.cdr(args))
            }
            // >, <, >=, <=
            35 => {
                let (a, b) = self.two_numbers(args);
                self.lisp.bool(a > b)
            }
            36 => {
                let (a, b) = self.two_numbers(args);
                self.lisp.bool(a < b)
            }
            47 => {
                let (a, b) = self.two_numbers(args);
                self.lisp.bool(a >= b)
            }
            48 => {
                let (a, b) = self.two_numbers(args);
                self.lisp.bool(a <= b)
            }
            // tmp-space, perm-space: there is one space here, and the collector looks after it
            37 | 38 => self.lisp.known.t,
            // symbol-name
            39 => {
                let v = self.eval(self.car(args));
                match self.lisp.as_symbol(v) {
                    Some(s) => {
                        let name = self.lisp.name(s);
                        self.lisp.str(&name)
                    }
                    None => NIL,
                }
            }
            // trace, untrace
            40 | 41 => NIL,
            // digstr
            42 => {
                let (n, digits) = self.two_numbers(args);
                let width = digits.clamp(0, 40) as usize;
                let s = if n == 0 && width == 0 { String::new() } else { format!("{n:0width$}") };
                self.lisp.str(&s)
            }
            // load, compile-file, local_load
            43 | 66 | 98 => {
                let name = self.eval(self.car(args));
                let path = self.string_of(name);
                if self.load_script(&path, number == 98) {
                    name
                } else {
                    NIL
                }
            }
            // abs, min, max
            44 => {
                let n = self.eval_num(self.car(args));
                self.lisp.num(n.wrapping_abs())
            }
            45 => {
                let (a, b) = self.two_numbers(args);
                self.lisp.num(a.min(b))
            }
            46 => {
                let (a, b) = self.two_numbers(args);
                self.lisp.num(a.max(b))
            }
            // backquote
            49 => self.backquote(self.car(args)),
            // comma
            50 => {
                self.script_error("comma is illegal outside of backquote");
                NIL
            }
            // nth
            51 => {
                let n = self.eval_num(self.car(args));
                let list = self.eval(self.lisp.cadr(args));
                self.lisp.nth(list, n)
            }
            // resize-tmp, resize-perm
            52 | 53 => NIL,
            // cos, sin, atan2
            54 => {
                let n = self.eval_num(self.car(args));
                self.lisp.fixed(trig::cos(n))
            }
            55 => {
                let n = self.eval_num(self.car(args));
                self.lisp.fixed(trig::sin(n))
            }
            56 => {
                let (y, x) = self.two_numbers(args);
                self.lisp.num(trig::atan2(y, x))
            }
            // enum
            57 => {
                self.enumerate(args);
                NIL
            }
            // quit
            58 => {
                self.quit = true;
                NIL
            }
            // eval
            59 => {
                let v = self.eval(self.car(args));
                self.eval(v)
            }
            // break
            60 => {
                self.script_error("break");
                NIL
            }
            // mod
            61 => {
                let (a, b) = self.two_numbers(args);
                if b == 0 {
                    self.script_error("mod: division by zero");
                }
                self.lisp.num(a.wrapping_rem(if b == 0 { 1 } else { b }))
            }
            // for X in LIST do ...
            64 => self.for_loop(args),
            // open_file: everything printed inside goes to the file
            65 => {
                let (name, _mode) = self.first_two(args);
                let name = self.string_of(name);
                let outer = self.print_to.replace(Vec::new());
                let ret = self.eval_block(self.cdr(self.cdr(args)));
                let written = std::mem::replace(&mut self.print_to, outer).unwrap_or_default();
                self.files.write_local(&name, &written);
                ret
            }
            // bit-and, bit-or, bit-xor
            67..=69 => {
                let mut n = self.eval_num(self.car(args));
                let mut list = self.cdr(args);
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    let m = self.eval_num(form);
                    match number {
                        67 => n &= m,
                        68 => n |= m,
                        _ => n ^= m,
                    }
                    list = rest;
                }
                self.lisp.num(n)
            }
            // make-array
            70 => self.make_array(args),
            // aref
            71 => {
                let i = self.eval_num(self.lisp.cadr(args));
                let a = self.eval(self.car(args));
                match self.lisp.node(a) {
                    Node::Array(items) if (0..items.len() as i32).contains(&i) => items[i as usize],
                    _ => {
                        self.script_error(&format!("array reference out of bounds ({i})"));
                        NIL
                    }
                }
            }
            // if-1progn, if-2progn, if-12progn
            72..=74 => {
                let rest = self.cdr(args);
                if self.eval(self.car(args)).truthy() {
                    let then = self.car(rest);
                    if number == 73 {
                        self.eval(then)
                    } else {
                        self.eval_block(then)
                    }
                } else {
                    let other = self.lisp.cadr(rest);
                    if number == 72 {
                        self.eval(other)
                    } else {
                        self.eval_block(other)
                    }
                }
            }
            // eq0
            75 => {
                let v = self.eval(self.car(args));
                self.lisp.bool(matches!(self.lisp.node(v), Node::Num(0)))
            }
            // write_profile, preport
            62 | 76 => NIL,
            // search
            77 => {
                let (needle, haystack) = self.first_two(args);
                let (needle, haystack) = (self.string_of(needle), self.string_of(haystack));
                match haystack.find(&needle) {
                    Some(at) => {
                        let chars = haystack[..at].chars().count();
                        self.lisp.num(chars as i32)
                    }
                    None => NIL,
                }
            }
            // elt, schar
            78 | 83 => {
                let s = self.eval(self.car(args));
                let i = self.eval_num(self.lisp.cadr(args));
                let s = self.lisp.string_bytes(s).unwrap_or_default();
                match usize::try_from(i).ok().and_then(|i| s.get(i).copied()) {
                    Some(c) => self.lisp.alloc(Node::Char(c as u16)),
                    None => {
                        self.script_error("elt: out of range of string");
                        NIL
                    }
                }
            }
            // listp, numberp, symbolp
            79 => {
                let v = self.eval(self.car(args));
                self.lisp.bool(self.lisp.is_cons(v))
            }
            80 => {
                let v = self.eval(self.car(args));
                self.lisp.bool(matches!(self.lisp.node(v), Node::Num(_) | Node::Fixed(_)))
            }
            84 => {
                let v = self.eval(self.car(args));
                self.lisp.bool(matches!(self.lisp.node(v), Node::Sym(_)))
            }
            // do
            81 => self.do_loop(args),
            // gc
            82 => NIL,
            // num2str
            85 => {
                let n = self.eval_num(self.car(args));
                self.lisp.str(&n.to_string())
            }
            // nconc
            86 => {
                let mut list = args;
                let mut first = NIL;
                while let Node::Cons(form, rest) = *self.lisp.node(list) {
                    let v = self.eval(form);
                    if first.is_nil() {
                        first = v;
                    } else {
                        let mut last = first;
                        while self.cdr(last).truthy() {
                            last = self.cdr(last);
                        }
                        self.lisp.set_cdr(last, v);
                    }
                    list = rest;
                }
                first
            }
            // first ... tenth
            87..=96 => {
                let v = self.eval(self.car(args));
                self.lisp.nth(v, number as i32 - 87)
            }
            // substr
            97 => {
                let (from, to) = self.two_numbers(args);
                let s = self.eval(self.lisp.caddr(args));
                let s = self.lisp.string_bytes(s).unwrap_or_default();
                if from < 0 || from > to || to as usize >= s.len() {
                    self.script_error("substr: bad range");
                    return NIL;
                }
                self.lisp.bytes(&s[from as usize..=to as usize])
            }
            _ => NIL,
        }
    }

    fn let_block(&mut self, args: V) -> V {
        let base = self.lisp.stack.len();
        let vars = self.car(args);
        let mut list = vars;
        while let Node::Cons(var, rest) = *self.lisp.node(list) {
            if let Some(s) = self.lisp.as_symbol(self.car(var)) {
                let old = self.lisp.sym(s).value;
                self.lisp.stack.push(old);
                let v = self.eval(self.lisp.cadr(var));
                self.lisp.set_value(s, v);
            } else {
                self.script_error("let: expected a symbol");
                self.lisp.stack.push(NIL);
            }
            list = rest;
        }

        let ret = self.eval_block(self.cdr(args));

        let mut from = base;
        let mut list = vars;
        while let Node::Cons(var, rest) = *self.lisp.node(list) {
            if let Some(s) = self.lisp.as_symbol(self.car(var)) {
                let old = self.lisp.stack[from];
                self.lisp.set_value(s, old);
            }
            from += 1;
            list = rest;
        }
        self.lisp.stack.truncate(base);
        ret
    }

    fn set(&mut self, args: V) -> V {
        let to = self.eval(self.lisp.cadr(args));
        let place = self.car(args);
        if let Some(s) = self.lisp.as_symbol(place) {
            let value = self.lisp.sym(s).value;
            match (self.lisp.node(value), self.lisp.node(to)) {
                (Node::Num(_), &Node::Num(n)) => self.lisp.set_number(s, n),
                (&Node::ObjVar(i), _) => {
                    let n = self.number(to);
                    self.set_object_var(i, n);
                }
                _ => self.lisp.set_value(s, to),
            }
            return self.lisp.sym(s).value;
        }

        let what = self.car(place);
        let known = self.lisp.known;
        if what == known.car || what == known.cdr {
            let cell = self.eval(self.lisp.cadr(place));
            if cell.is_nil() || !self.lisp.is_cons(cell) {
                self.script_error("setq: not a list cell");
            } else if what == known.car {
                self.lisp.set_car(cell, to);
            } else {
                self.lisp.set_cdr(cell, to);
            }
        } else if what == known.aref {
            let a = self.eval(self.lisp.cadr(place));
            let i = self.eval_num(self.lisp.caddr(place));
            match self.lisp.node(a) {
                Node::Array(items) if (0..items.len() as i32).contains(&i) => {
                    self.lisp.set_array(a, i as usize, to);
                }
                _ => self.script_error(&format!("aref: value out of bounds ({i})")),
            }
        } else {
            self.script_error("expected (aref, car, cdr, or symbol) in setq");
        }
        to
    }

    fn multiply(&mut self, args: V) -> V {
        let mut v = self.eval(self.car(args));
        let mut list = self.cdr(args);
        if matches!(self.lisp.node(v), Node::Fixed(_)) {
            let mut product = 1i32 << 16;
            loop {
                product = (product >> 8).wrapping_mul(self.fixed_of(v) >> 8);
                if list.is_nil() {
                    return self.lisp.fixed(product);
                }
                v = self.eval(self.car(list));
                list = self.cdr(list);
            }
        }
        let mut product = 1i32;
        loop {
            product = product.wrapping_mul(self.number(v));
            if list.is_nil() {
                return self.lisp.num(product);
            }
            v = self.eval(self.car(list));
            list = self.cdr(list);
        }
    }

    /// Calls whatever a script handed over as a function: a symbol, or `#'symbol`.
    fn call_value(&mut self, f: V, args: V) -> V {
        match *self.lisp.node(f) {
            Node::Sym(s) => self.call(s, args),
            _ => self.call_function(0, f, args),
        }
    }

    fn mapcar(&mut self, args: V) -> V {
        let f = self.eval(self.car(args));
        let mut lists = Vec::new();
        let mut list = self.cdr(args);
        while let Node::Cons(form, rest) = *self.lisp.node(list) {
            lists.push(self.eval(form));
            list = rest;
        }
        let mut results = Vec::new();
        while !lists.is_empty() && lists.iter().all(|l| l.truthy()) {
            let items: Vec<V> = lists.iter().map(|&l| self.car(l)).collect();
            let call = self.lisp.list(&items);
            results.push(self.call_value(f, call));
            for l in &mut lists {
                *l = self.lisp.cdr(*l);
            }
        }
        self.lisp.list(&results)
    }

    fn concatenate(&mut self, args: V) -> V {
        if self.eval(self.car(args)) != self.lisp.known.string {
            self.script_error("concatenate: only 'string is supported");
            return NIL;
        }
        let mut out = Vec::new();
        let mut list = self.cdr(args);
        while let Node::Cons(form, rest) = *self.lisp.node(list) {
            let mut v = self.eval(form);
            if let Node::Str(s) = self.lisp.node(v) {
                out.extend(s.iter());
            }
            while let Node::Cons(c, more) = *self.lisp.node(v) {
                match self.lisp.node(c) {
                    Node::Char(c) => out.push(*c as u8),
                    _ => self.script_error("concatenate: not a character"),
                }
                v = more;
            }
            list = rest;
        }
        self.lisp.bytes(&out)
    }

    fn backquote(&mut self, args: V) -> V {
        let Node::Cons(head, _) = *self.lisp.node(args) else {
            return args;
        };
        let comma = self.lisp.known.comma;
        if head == comma {
            return self.eval(self.lisp.cadr(args));
        }
        let (mut first, mut last) = (NIL, NIL);
        let mut list = args;
        while list.truthy() {
            match *self.lisp.node(list) {
                Node::Cons(item, _) if item == comma => {
                    let tail = self.eval(self.lisp.cadr(list));
                    self.lisp.set_cdr(last, tail);
                    break;
                }
                Node::Cons(item, rest) => {
                    let v = self.backquote(item);
                    let cell = self.lisp.cons(v, NIL);
                    if first.is_nil() {
                        first = cell;
                    } else {
                        self.lisp.set_cdr(last, cell);
                    }
                    last = cell;
                    list = rest;
                }
                _ => {
                    self.lisp.set_cdr(last, list);
                    break;
                }
            }
        }
        first
    }

    fn enumerate(&mut self, args: V) {
        let mut n = 0;
        let mut list = args;
        while let Node::Cons(form, rest) = *self.lisp.node(list) {
            let v = self.eval(form);
            let mut name = v;
            if let Node::Cons(s, value) = *self.lisp.node(v) {
                name = self.eval(s);
                n = self.eval_num(self.car(value));
            }
            match self.lisp.as_symbol(name) {
                Some(s) => {
                    let v = self.lisp.num(n);
                    self.lisp.set_value(s, v);
                }
                None => self.script_error("enum: expected a symbol"),
            }
            n += 1;
            list = rest;
        }
    }

    fn make_array(&mut self, args: V) -> V {
        let n = self.eval_num(self.car(args));
        if !(1..2 << 16).contains(&n) {
            self.script_error(&format!("bad array size {n}"));
            return NIL;
        }
        let mut items = vec![NIL; n as usize];
        let rest = self.cdr(args);
        if rest.truthy() {
            let option = self.eval(self.car(rest));
            let mut value = self.eval(self.lisp.cadr(rest));
            if option == self.lisp.known.initial_contents {
                if self.lisp.len(value) != items.len() {
                    self.script_error("make-array: incorrect list length");
                }
                for item in &mut items {
                    *item = self.lisp.car(value);
                    value = self.lisp.cdr(value);
                }
            } else if option == self.lisp.known.initial_element {
                items.fill(value);
            } else {
                self.script_error("make-array: bad option");
            }
        }
        self.lisp.alloc(Node::Array(items.into_boxed_slice()))
    }

    fn for_loop(&mut self, args: V) -> V {
        let Some(var) = self.lisp.as_symbol(self.car(args)) else {
            self.script_error("for: expected a symbol");
            return NIL;
        };
        let rest = self.cdr(self.cdr(args));
        let mut list = self.eval(self.car(rest));
        let rest = self.cdr(rest);
        if self.lisp.cadr(args) != self.lisp.known.r#in || self.car(rest) != self.lisp.known.r#do {
            self.script_error("for: expected (for X in LIST do ...)");
            return NIL;
        }
        let block = self.cdr(rest);
        let old = self.lisp.sym(var).value;
        let mut ret = NIL;
        while let Node::Cons(item, more) = *self.lisp.node(list) {
            self.lisp.set_value(var, item);
            ret = self.eval_block(block);
            list = more;
        }
        self.lisp.set_value(var, old);
        ret
    }

    /// `(do ((var init step) ...) (test result) body ...)`. The step is evaluated, not assigned.
    fn do_loop(&mut self, args: V) -> V {
        let vars = self.car(args);
        let mut names = Vec::new();
        let mut steps = Vec::new();
        let mut list = vars;
        while let Node::Cons(var, rest) = *self.lisp.node(list) {
            let Some(s) = self.lisp.as_symbol(self.car(var)) else {
                self.script_error("do: expected a symbol");
                return NIL;
            };
            names.push((s, self.lisp.sym(s).value));
            steps.push(self.lisp.caddr(var));
            list = rest;
        }
        let mut values = Vec::new();
        let mut list = vars;
        while let Node::Cons(var, rest) = *self.lisp.node(list) {
            values.push(self.eval(self.lisp.cadr(var)));
            list = rest;
        }
        for (&(s, _), &v) in names.iter().zip(&values) {
            self.lisp.set_value(s, v);
        }

        let end = self.lisp.cadr(args);
        let body = self.cdr(self.cdr(args));
        let mut turns = 0;
        while self.eval(self.car(end)).is_nil() {
            self.eval_block(body);
            for &step in &steps {
                self.eval(step);
            }
            turns += 1;
            if turns > 10_000_000 {
                self.script_error("do: never ends");
                break;
            }
        }
        let ret = self.eval(self.lisp.cadr(end));
        for (s, old) in names {
            self.lisp.set_value(s, old);
        }
        ret
    }

    // ---- input and output ----------------------------------------------------------------------

    fn print(&mut self, v: V) {
        if let Some(mut out) = self.print_to.take() {
            self.lisp.print(v, true, &mut out);
            self.print_to = Some(out);
        } else {
            let s = self.lisp.string(v).unwrap_or_else(|| self.lisp.show(v));
            self.log(&s);
        }
    }

    /// Runs a script file. A `local` one lives next to the saved games, the rest are on the disc.
    pub fn load_script(&mut self, path: &str, local: bool) -> bool {
        let data = if local { self.files.read_local(path) } else { self.files.read(path) };
        let Some(data) = data else {
            let warn = self.lisp.defined(self.lisp.known.load_warning).is_some_and(|v| v.truthy());
            if warn && !local {
                self.log(&format!("Warning: file {path} does not exist"));
            }
            return false;
        };
        self.run_text(&data, path);
        true
    }

    /// Runs every form in a text and returns the value of the last one.
    pub fn run_text(&mut self, text: &[u8], path: &str) -> V {
        let mut reader = Reader::new(text);
        let mut ret = NIL;
        while !reader.at_end() && !self.quit {
            match reader.read(&mut self.lisp) {
                Ok(form) => ret = self.eval(form),
                Err(e) => {
                    self.script_error(&format!("{path}: {e}"));
                    break;
                }
            }
        }
        ret
    }

    #[cold]
    pub fn script_error(&mut self, what: &str) {
        self.script_errors += 1;
        if self.script_errors <= 200 {
            let who = self.objs.get(self.cur).map(|o| self.type_name(o.otype)).unwrap_or_default();
            let who = if who.is_empty() { who } else { format!(" ({who})") };
            self.log(&format!("Script error{who}: {what}"));
        }
    }

    pub fn log(&mut self, line: &str) {
        if self.verbose {
            eprintln!("{line}");
        }
    }
}
