//! The data side of Abuse's Lisp: the heap, the symbols, the reader and the printer.
//!
//! This follows `lisp/lisp.cpp` from the original source, quirks included. Two of them matter to
//! the scripts and look like mistakes if you do not know them:
//!
//! * Numbers are objects, and `setq` on a variable that already holds a number writes *into* that
//!   object. Anything else that refers to the same object changes with it, even the literal in the
//!   script that the number came from.
//! * An unbound symbol evaluates to the symbol `:UNDEFINED`, which counts as true.
//!
//! Evaluation lives in `eval.rs`, because running a script needs the whole engine.

use std::collections::HashMap;
use std::rc::Rc;

use crate::object::ObjId;

/// A reference to a Lisp object. Zero is `nil`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct V(pub u32);

pub const NIL: V = V(0);

impl V {
    #[inline]
    pub fn is_nil(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub fn truthy(self) -> bool {
        self.0 != 0
    }
}

pub type SymId = u32;

/// What a Lisp pointer can point at. The original stores raw C++ pointers here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ptr {
    Obj(ObjId),
    Light(u32),
    Font(i32),
}

#[derive(Clone, Debug)]
pub enum Node {
    /// An unused slot, or `nil` in slot zero.
    Free,
    Cons(V, V),
    Num(i32),
    /// A 16.16 fixed point number.
    Fixed(i32),
    Char(u16),
    Str(Rc<[u8]>),
    Sym(SymId),
    Ptr(Ptr),
    Array(Box<[V]>),
    /// A variable that belongs to the current game object.
    ObjVar(u16),
    /// A function of the interpreter itself.
    Sys(u16),
    /// An engine function that returns a number; its arguments arrive evaluated.
    CFun(u16),
    /// An engine function that returns true or false; its arguments arrive evaluated.
    CBool(u16),
    /// An engine function that evaluates its own arguments and returns any object.
    LFun(u16),
    /// A function written in Lisp: its parameters and its body.
    User(V, V),
}

pub struct Symbol {
    pub name: Rc<str>,
    pub value: V,
    pub func: V,
    /// The heap object that stands for this symbol.
    pub node: V,
}

/// Symbols the interpreter itself looks at.
#[derive(Clone, Copy, Default)]
pub struct Known {
    pub undefined: V,
    pub t: V,
    pub string: V,
    pub quote: V,
    pub backquote: V,
    pub comma: V,
    pub r#in: V,
    pub r#do: V,
    pub aref: V,
    pub car: V,
    pub cdr: V,
    pub function: V,
    pub initial_contents: V,
    pub initial_element: V,
    pub load_warning: SymId,
}

pub struct Lisp {
    nodes: Vec<Node>,
    free: Vec<u32>,
    live_after_gc: usize,
    pub syms: Vec<Symbol>,
    by_name: HashMap<Rc<str>, SymId>,
    pub known: Known,
    /// Values that the evaluator is holding on to, like the original's `l_user_stack`.
    pub stack: Vec<V>,
}

impl Lisp {
    pub fn new() -> Self {
        let mut l = Lisp {
            nodes: vec![Node::Free],
            free: Vec::new(),
            live_after_gc: 0,
            syms: Vec::new(),
            by_name: HashMap::new(),
            known: Known::default(),
            stack: Vec::with_capacity(1024),
        };

        // `:UNDEFINED` has to come first: every other symbol starts out bound to it.
        let undefined = l.symbol(":UNDEFINED");
        l.known.undefined = l.syms[undefined as usize].node;
        l.syms[undefined as usize].value = NIL;
        l.syms[undefined as usize].func = NIL;

        l.known.t = l.sym_node("T");
        l.known.string = l.sym_node("string");
        l.known.quote = l.sym_node("quote");
        l.known.backquote = l.sym_node("backquote");
        l.known.comma = l.sym_node("comma");
        l.known.r#in = l.sym_node("in");
        l.known.r#do = l.sym_node("do");
        l.known.aref = l.sym_node("aref");
        l.known.car = l.sym_node("car");
        l.known.cdr = l.sym_node("cdr");
        l.known.function = l.sym_node("function");
        l.known.initial_contents = l.sym_node(":initial-contents");
        l.known.initial_element = l.sym_node(":initial-element");
        l.known.load_warning = l.symbol("load_warn");
        l
    }

    // ---- the heap ------------------------------------------------------------------------------

    pub fn alloc(&mut self, node: Node) -> V {
        if let Some(i) = self.free.pop() {
            self.nodes[i as usize] = node;
            V(i)
        } else {
            self.nodes.push(node);
            V(self.nodes.len() as u32 - 1)
        }
    }

    #[inline]
    pub fn node(&self, v: V) -> &Node {
        &self.nodes[v.0 as usize]
    }

    #[inline]
    pub fn cons(&mut self, car: V, cdr: V) -> V {
        self.alloc(Node::Cons(car, cdr))
    }

    #[inline]
    pub fn num(&mut self, n: i32) -> V {
        self.alloc(Node::Num(n))
    }

    #[inline]
    pub fn fixed(&mut self, n: i32) -> V {
        self.alloc(Node::Fixed(n))
    }

    pub fn str(&mut self, s: &str) -> V {
        self.alloc(Node::Str(Rc::from(s.as_bytes())))
    }

    pub fn bytes(&mut self, s: &[u8]) -> V {
        self.alloc(Node::Str(Rc::from(s)))
    }

    pub fn obj(&mut self, o: Option<ObjId>) -> V {
        match o {
            Some(o) => self.alloc(Node::Ptr(Ptr::Obj(o))),
            None => NIL,
        }
    }

    #[inline]
    pub fn bool(&self, b: bool) -> V {
        if b {
            self.known.t
        } else {
            NIL
        }
    }

    pub fn list(&mut self, items: &[V]) -> V {
        let mut l = NIL;
        for &i in items.iter().rev() {
            l = self.cons(i, l);
        }
        l
    }

    pub fn num_list(&mut self, items: &[i32]) -> V {
        let mut l = NIL;
        for &i in items.iter().rev() {
            let n = self.num(i);
            l = self.cons(n, l);
        }
        l
    }

    // ---- looking at values ---------------------------------------------------------------------

    /// The first half of a list cell, or `nil` for anything else.
    #[inline]
    pub fn car(&self, v: V) -> V {
        match self.nodes[v.0 as usize] {
            Node::Cons(a, _) => a,
            _ => NIL,
        }
    }

    /// The second half of a list cell, or `nil` for anything else.
    #[inline]
    pub fn cdr(&self, v: V) -> V {
        match self.nodes[v.0 as usize] {
            Node::Cons(_, d) => d,
            _ => NIL,
        }
    }

    pub fn cadr(&self, v: V) -> V {
        self.car(self.cdr(v))
    }

    pub fn caddr(&self, v: V) -> V {
        self.car(self.cdr(self.cdr(v)))
    }

    pub fn nth(&self, mut list: V, mut n: i32) -> V {
        while n > 0 && list.truthy() {
            list = self.cdr(list);
            n -= 1;
        }
        self.car(list)
    }

    pub fn len(&self, mut list: V) -> usize {
        let mut n = 0;
        while let Node::Cons(_, d) = self.nodes[list.0 as usize] {
            n += 1;
            list = d;
        }
        n
    }

    /// `nil` is an empty list, so it counts as a list cell.
    pub fn is_cons(&self, v: V) -> bool {
        v.is_nil() || matches!(self.node(v), Node::Cons(..))
    }

    pub fn set_car(&mut self, cell: V, to: V) {
        if let Node::Cons(a, _) = &mut self.nodes[cell.0 as usize] {
            *a = to;
        }
    }

    pub fn set_cdr(&mut self, cell: V, to: V) {
        if let Node::Cons(_, d) = &mut self.nodes[cell.0 as usize] {
            *d = to;
        }
    }

    pub fn set_array(&mut self, array: V, index: usize, to: V) {
        if let Node::Array(a) = &mut self.nodes[array.0 as usize] {
            a[index] = to;
        }
    }

    /// A number out of anything number-like, or `None`.
    #[inline]
    pub fn number(&self, v: V) -> Option<i32> {
        match self.node(v) {
            Node::Num(n) => Some(*n),
            Node::Fixed(x) => Some(*x >> 16),
            Node::Str(s) => Some(s.first().copied().unwrap_or(0) as i32),
            Node::Char(c) => Some(*c as i32),
            _ => None,
        }
    }

    pub fn fixed_value(&self, v: V) -> Option<i32> {
        match self.node(v) {
            Node::Num(n) => Some(n.wrapping_shl(16)),
            Node::Fixed(x) => Some(*x),
            _ => None,
        }
    }

    pub fn string_bytes(&self, v: V) -> Option<Rc<[u8]>> {
        match self.node(v) {
            Node::Str(s) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn string(&self, v: V) -> Option<String> {
        self.string_bytes(v).map(|b| latin(&b))
    }

    pub fn as_symbol(&self, v: V) -> Option<SymId> {
        match self.node(v) {
            Node::Sym(s) => Some(*s),
            _ => None,
        }
    }

    pub fn eq(&self, a: V, b: V) -> bool {
        if a == b {
            return true;
        }
        match (self.node(a), self.node(b)) {
            (Node::Num(x), Node::Num(y)) => x == y,
            (Node::Char(x), Node::Char(y)) => x == y,
            _ => false,
        }
    }

    pub fn equal(&self, mut a: V, mut b: V) -> bool {
        loop {
            match (self.node(a), self.node(b)) {
                (Node::Str(x), Node::Str(y)) => return x == y,
                (Node::Cons(a1, a2), Node::Cons(b1, b2)) => {
                    if !self.equal(*a1, *b1) {
                        return false;
                    }
                    (a, b) = (*a2, *b2);
                }
                _ => return self.eq(a, b),
            }
        }
    }

    // ---- symbols -------------------------------------------------------------------------------

    /// Finds a symbol, making it when it does not exist yet.
    pub fn symbol(&mut self, name: &str) -> SymId {
        if let Some(&id) = self.by_name.get(name) {
            return id;
        }
        let id = self.syms.len() as SymId;
        let node = self.alloc(Node::Sym(id));
        let undefined = self.known.undefined;
        let name: Rc<str> = Rc::from(name);
        self.syms.push(Symbol {
            name: name.clone(),
            // A name that starts with a colon is a constant that stands for itself.
            value: if name.starts_with(':') { node } else { undefined },
            func: undefined,
            node,
        });
        self.by_name.insert(name, id);
        id
    }

    pub fn find_symbol(&self, name: &str) -> Option<SymId> {
        self.by_name.get(name).copied()
    }

    pub fn sym_node(&mut self, name: &str) -> V {
        let id = self.symbol(name);
        self.syms[id as usize].node
    }

    pub fn sym(&self, id: SymId) -> &Symbol {
        &self.syms[id as usize]
    }

    pub fn name(&self, id: SymId) -> Rc<str> {
        self.syms[id as usize].name.clone()
    }

    /// The symbol's value, or `None` while nothing has been assigned to it.
    pub fn defined(&self, id: SymId) -> Option<V> {
        let v = self.syms[id as usize].value;
        (v != self.known.undefined).then_some(v)
    }

    #[inline]
    pub fn set_value(&mut self, id: SymId, v: V) {
        self.syms[id as usize].value = v;
    }

    /// Writes into the number object that the symbol holds, or gives it a new one.
    pub fn set_number(&mut self, id: SymId, n: i32) {
        let v = self.syms[id as usize].value;
        if let Node::Num(x) = &mut self.nodes[v.0 as usize] {
            *x = n;
        } else {
            let v = self.num(n);
            self.syms[id as usize].value = v;
        }
    }

    // ---- garbage collection --------------------------------------------------------------------

    /// Worth collecting? Only ask between ticks, when no script is running.
    pub fn should_collect(&self) -> bool {
        let used = self.nodes.len() - self.free.len();
        used > self.live_after_gc * 2 + 200_000
    }

    /// Frees everything that no symbol can reach. The original instead resets its temporary space
    /// after every call into Lisp. Only call this when no script is running.
    pub fn collect(&mut self) {
        let mut marks = vec![false; self.nodes.len()];
        marks[0] = true;
        let mut todo: Vec<V> = Vec::with_capacity(1024);
        for s in &self.syms {
            todo.extend([s.value, s.func, s.node]);
        }
        todo.extend(self.stack.iter().copied());
        while let Some(mut v) = todo.pop() {
            while !marks[v.0 as usize] {
                marks[v.0 as usize] = true;
                match &self.nodes[v.0 as usize] {
                    Node::Cons(a, d) | Node::User(a, d) => {
                        todo.push(*a);
                        v = *d;
                    }
                    Node::Array(items) => todo.extend(items.iter().copied()),
                    _ => {}
                }
            }
        }
        self.free.clear();
        for i in (1..self.nodes.len()).rev() {
            if !marks[i] {
                self.nodes[i] = Node::Free;
                self.free.push(i as u32);
            }
        }
        self.live_after_gc = self.nodes.len() - self.free.len();
    }

    // ---- printing ------------------------------------------------------------------------------

    /// Writes a value the way `print` does. Strings and characters have no quotes in a file.
    pub fn print(&self, v: V, to_file: bool, out: &mut Vec<u8>) {
        match self.node(v) {
            Node::Free => out.extend(b"nil"),
            Node::Cons(..) => {
                out.push(b'(');
                let mut cell = v;
                while cell.truthy() {
                    if let Node::Cons(a, d) = *self.node(cell) {
                        self.print(a, to_file, out);
                        if d.truthy() {
                            out.push(b' ');
                        }
                        cell = d;
                    } else {
                        out.extend(b". ");
                        self.print(cell, to_file, out);
                        cell = NIL;
                    }
                }
                out.push(b')');
            }
            Node::Num(n) => out.extend(n.to_string().bytes()),
            Node::Fixed(x) => out.extend((*x as f64 / 65536.0).to_string().bytes()),
            Node::Char(c) if to_file => out.push(*c as u8),
            Node::Char(c) => {
                out.extend(b"#\\");
                match *c as u8 {
                    b'\n' => out.extend(b"newline"),
                    b' ' => out.extend(b"space"),
                    c => out.push(c),
                }
            }
            Node::Str(s) if to_file => out.extend(s.iter()),
            Node::Str(s) => {
                out.push(b'"');
                out.extend(s.iter());
                out.push(b'"');
            }
            Node::Sym(s) => out.extend(self.sym(*s).name.bytes()),
            Node::Ptr(p) => out.extend(format!("{p:?}").bytes()),
            Node::Array(items) => {
                out.extend(b"#(");
                for (i, &item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(b' ');
                    }
                    self.print(item, to_file, out);
                }
                out.push(b')');
            }
            Node::ObjVar(i) => out.extend(format!("#var{i}").bytes()),
            Node::Sys(_) | Node::User(..) => out.extend(b"err... function?"),
            Node::CFun(_) => out.extend(b"C function, returns number\n"),
            Node::CBool(_) => out.extend(b"C boolean function\n"),
            Node::LFun(_) => out.extend(b"External lisp function\n"),
        }
    }

    pub fn show(&self, v: V) -> String {
        let mut out = Vec::new();
        self.print(v, false, &mut out);
        latin(&out)
    }
}

/// The scripts are plain bytes from DOS. This keeps each byte as the character with that number.
pub fn latin(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

// ---- the reader --------------------------------------------------------------------------------

/// Turns script text into Lisp objects, one form at a time.
pub struct Reader<'a> {
    src: &'a [u8],
    pos: usize,
}

const DOS_EOF: u8 = 26;

impl<'a> Reader<'a> {
    pub fn new(src: &'a [u8]) -> Self {
        // C strings end at the first zero.
        let end = src.iter().position(|&b| b == 0).unwrap_or(src.len());
        Reader { src: &src[..end], pos: 0 }
    }

    fn peek(&self, ahead: usize) -> u8 {
        self.src.get(self.pos + ahead).copied().unwrap_or(0)
    }

    fn skip_space(&mut self) {
        loop {
            while matches!(self.peek(0), b' ' | b'\t' | b'\n' | b'\r' | DOS_EOF) {
                self.pos += 1;
            }
            if self.peek(0) == b';' {
                while !matches!(self.peek(0), 0 | b'\n' | b'\r' | DOS_EOF) {
                    self.pos += 1;
                }
            } else if self.peek(0) == b'/' && self.peek(1) == b'*' {
                self.skip_comment();
            } else {
                return;
            }
        }
    }

    /// C comments nest.
    fn skip_comment(&mut self) {
        self.pos += 2;
        while self.peek(0) != 0 && !(self.peek(0) == b'*' && self.peek(1) == b'/') {
            if self.peek(0) == b'/' && self.peek(1) == b'*' {
                self.skip_comment();
            } else {
                self.pos += 1;
            }
        }
        if self.peek(0) != 0 {
            self.pos += 2;
        }
    }

    fn token(&mut self) -> &'a [u8] {
        self.skip_space();
        let start = self.pos;
        match self.peek(0) {
            0 => {}
            b'(' | b')' | b'\'' | b'`' | b',' | b'"' => self.pos += 1,
            b'#' => {
                self.pos += 1;
                if self.peek(0) != b'\'' && self.peek(0) != 0 {
                    self.pos += 1;
                }
            }
            _ => {
                while !matches!(self.peek(0), 0 | b'(' | b')' | b' ' | b'\n' | b'\r' | b'\t' | b';' | DOS_EOF) {
                    self.pos += 1;
                }
            }
        }
        &self.src[start..self.pos]
    }

    pub fn at_end(&mut self) -> bool {
        self.skip_space();
        self.pos >= self.src.len()
    }

    /// Reads one form.
    pub fn read(&mut self, l: &mut Lisp) -> Result<V, String> {
        let t = self.token();
        if t.is_empty() {
            return Err("unexpected end of program".into());
        }
        Ok(match t[0] {
            _ if t == b"nil" => NIL,
            b't' | b'T' if t.len() == 1 => l.known.t,
            b'\'' => self.wrapped(l, l.known.quote)?,
            b'`' => self.wrapped(l, l.known.backquote)?,
            b',' => self.wrapped(l, l.known.comma)?,
            b'(' => self.list(l)?,
            b')' => return Err(format!("mismatched ) at byte {}", self.pos)),
            b'"' => self.string(l),
            b'#' if t == b"#\\" => {
                let name = self.token();
                let c = match name {
                    b"newline" => b'\n',
                    b"space" => b' ',
                    _ => name.first().copied().unwrap_or(b' '),
                };
                l.alloc(Node::Char(c as u16))
            }
            b'#' if t == b"#" => self.wrapped(l, l.known.function)?,
            b'#' => return Err(format!("unknown # notation: {}", latin(t))),
            c if c.is_ascii_digit() || (c == b'-' && t.len() > 1 && t[1].is_ascii_digit()) => l.num(leading_number(t)),
            _ => l.sym_node(&latin(t)),
        })
    }

    fn wrapped(&mut self, l: &mut Lisp, with: V) -> Result<V, String> {
        let inner = self.read(l)?;
        Ok(l.list(&[with, inner]))
    }

    fn list(&mut self, l: &mut Lisp) -> Result<V, String> {
        let (mut first, mut last) = (NIL, NIL);
        loop {
            self.skip_space();
            match self.peek(0) {
                0 => return Err("unexpected end of program".into()),
                b')' => {
                    self.pos += 1;
                    return Ok(first);
                }
                _ => {}
            }
            let before = self.pos;
            if self.token() == b"." {
                if last.is_nil() {
                    return Err("token '.' not allowed here".into());
                }
                let tail = self.read(l)?;
                l.set_cdr(last, tail);
                last = NIL;
            } else if first.truthy() && last.is_nil() {
                return Err("illegal end of dotted list".into());
            } else {
                self.pos = before;
                let item = self.read(l)?;
                let cell = l.cons(item, NIL);
                if first.is_nil() {
                    first = cell;
                } else {
                    l.set_cdr(last, cell);
                }
                last = cell;
            }
        }
    }

    fn string(&mut self, l: &mut Lisp) -> V {
        let mut s = Vec::new();
        loop {
            match self.peek(0) {
                0 => break,
                b'"' if self.peek(1) == b'"' => {
                    s.push(b'"');
                    self.pos += 2;
                }
                b'"' => {
                    self.pos += 1;
                    break;
                }
                b'\\' => {
                    s.push(match self.peek(1) {
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        c => c,
                    });
                    self.pos += 2;
                }
                c => {
                    s.push(c);
                    self.pos += 1;
                }
            }
        }
        l.bytes(&s)
    }
}

/// What `sscanf("%ld")` makes of a token: the digits at its start.
fn leading_number(t: &[u8]) -> i32 {
    let (neg, digits) = match t[0] {
        b'-' => (true, &t[1..]),
        _ => (false, t),
    };
    let mut n = 0i32;
    for &d in digits.iter().take_while(|d| d.is_ascii_digit()) {
        n = n.wrapping_mul(10).wrapping_add((d - b'0') as i32);
    }
    if neg {
        n.wrapping_neg()
    } else {
        n
    }
}
