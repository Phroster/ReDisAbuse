//! `.spe` files: a directory of named items, followed by their data. Levels use them too.

use std::rc::Rc;

pub const COLOR_TABLE: u8 = 1;
pub const PALETTE: u8 = 2;
pub const IMAGE: u8 = 4;
pub const FORETILE: u8 = 5;
pub const BACKTILE: u8 = 6;
pub const CHARACTER: u8 = 7;
pub const EXTERN_SFX: u8 = 11;
pub const LIGHT_LIST: u8 = 17;
pub const GRUE_FGMAP: u8 = 18;
pub const GRUE_BGMAP: u8 = 19;
pub const DATA_ARRAY: u8 = 20;
pub const CHARACTER2: u8 = 21;
pub const PARTICLE: u8 = 22;

const SIGNATURE: &[u8] = b"SPEC1.0\0";

/// Reads little-endian values out of a file. Past the end it reads zeroes, like the original.
#[derive(Clone)]
pub struct Bytes {
    pub data: Rc<[u8]>,
    pub pos: usize,
}

impl Bytes {
    pub fn new(data: Rc<[u8]>, pos: usize) -> Self {
        Bytes { data, pos }
    }

    pub fn u8(&mut self) -> u8 {
        let b = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        b
    }

    pub fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }

    pub fn u32(&mut self) -> u32 {
        u32::from_le_bytes([self.u8(), self.u8(), self.u8(), self.u8()])
    }

    pub fn i32(&mut self) -> i32 {
        self.u32() as i32
    }

    pub fn take(&mut self, n: usize) -> Vec<u8> {
        let from = self.pos.min(self.data.len());
        let to = (self.pos + n).min(self.data.len());
        let mut v = self.data[from..to].to_vec();
        v.resize(n, 0);
        self.pos += n;
        v
    }

    /// A text with its length in front, which may include a closing zero.
    pub fn text(&mut self) -> String {
        let n = self.u8() as usize;
        let mut b = self.take(n);
        if let Some(end) = b.iter().position(|&c| c == 0) {
            b.truncate(end);
        }
        crate::lisp::latin(&b)
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.data.len()
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: u8,
    pub name: String,
    pub offset: usize,
}

#[derive(Clone)]
pub struct Spe {
    pub data: Rc<[u8]>,
    pub entries: Rc<Vec<Entry>>,
}

impl Spe {
    pub fn parse(data: Rc<[u8]>) -> Option<Spe> {
        if !data.starts_with(SIGNATURE) {
            return None;
        }
        let mut b = Bytes::new(data.clone(), 8);
        let total = b.u16();
        let mut entries = Vec::with_capacity(total as usize);
        for _ in 0..total {
            let kind = b.u8();
            let name = b.text();
            let _flags = b.u8();
            let _size = b.u32();
            let offset = b.u32() as usize;
            entries.push(Entry { kind, name, offset });
        }
        Some(Spe { data, entries: Rc::new(entries) })
    }

    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    pub fn find_kind(&self, kind: u8) -> Option<&Entry> {
        self.entries.iter().find(|e| e.kind == kind)
    }

    /// An item by name, preferring one of the right kind.
    pub fn find_as(&self, name: &str, kind: u8) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name && e.kind == kind).or_else(|| self.find(name))
    }

    pub fn open(&self, e: &Entry) -> Bytes {
        Bytes::new(self.data.clone(), e.offset)
    }

    /// Opens an item by name.
    pub fn item(&self, name: &str) -> Option<Bytes> {
        self.find(name).map(|e| self.open(e))
    }
}

/// Builds a `.spe` file.
#[derive(Default)]
pub struct Writer {
    items: Vec<(u8, String, Vec<u8>)>,
}

impl Writer {
    pub fn add(&mut self, kind: u8, name: &str, data: Vec<u8>) {
        self.items.push((kind, name.to_string(), data));
    }

    pub fn finish(self) -> Vec<u8> {
        let head: usize = 10 + self.items.iter().map(|(_, n, _)| 2 + n.len() + 1 + 1 + 8).sum::<usize>();
        let mut out = SIGNATURE.to_vec();
        out.extend((self.items.len() as u16).to_le_bytes());
        let mut offset = head;
        for (kind, name, data) in &self.items {
            out.push(*kind);
            out.push(name.len() as u8 + 1);
            out.extend(name.bytes());
            out.push(0);
            out.push(0);
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((offset as u32).to_le_bytes());
            offset += data.len();
        }
        for (_, _, data) in &self.items {
            out.extend(data);
        }
        out
    }
}

/// Little-endian output, the other half of [`Bytes`].
#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    pub fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.0.extend(v.to_le_bytes());
    }

    /// A text with its length in front and a zero behind.
    pub fn text(&mut self, s: &str) {
        let b: Vec<u8> = s.chars().map(|c| c as u32 as u8).take(254).collect();
        self.u8(b.len() as u8 + 1);
        self.0.extend(b);
        self.0.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut w = Writer::default();
        w.add(IMAGE, "one", vec![1, 2, 3]);
        w.add(DATA_ARRAY, "second thing", vec![9; 40]);
        let file = Spe::parse(w.finish().into()).unwrap();
        assert_eq!(file.entries.len(), 2);
        assert_eq!(file.item("one").unwrap().take(3), vec![1, 2, 3]);
        assert_eq!(file.item("second thing").unwrap().take(40), vec![9; 40]);
        assert!(file.item("third").is_none());
    }
}
