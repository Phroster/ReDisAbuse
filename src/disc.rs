//! Reads the player's own copy of the game: a disc image, a mounted disc or an installed folder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const BLOCK: usize = 2048;

/// The archives on the original disc, one for each of the floppies it started out on.
const ARCHIVES: [&str; 3] = ["disk1.dat", "disk2.dat", "disk3.dat"];

/// The folders of an installed copy that the game reads from.
const FOLDERS: [&str; 8] = ["addon", "art", "levels", "lisp", "music", "netlevel", "register", "sfx"];

enum Source {
    Packed(Packed),
    Plain(PathBuf),
}

struct Packed {
    archive: Rc<[u8]>,
    start: usize,
    packed: usize,
    size: usize,
    checksum: u16,
    stored: bool,
}

/// Every file of the original game, by its lower-case path with forward slashes.
pub struct Disc {
    files: HashMap<String, Source>,
    unpacked: RefCell<HashMap<String, Rc<[u8]>>>,
    archives: Vec<(&'static str, Rc<[u8]>)>,
}

impl Disc {
    /// Opens a disc image, or the folder of a mounted disc or an installed copy. Any file in such a
    /// folder will do as well.
    pub fn open(path: &Path) -> Result<Disc, String> {
        let mut disc = Disc { files: HashMap::new(), unpacked: RefCell::default(), archives: Vec::new() };
        if path.is_file() {
            if let Some(iso) = Iso::open(path) {
                for name in ARCHIVES {
                    if let Some(data) = iso.read(name)? {
                        disc.add_archive(name, data.into())?;
                    }
                }
            }
        }
        if disc.files.is_empty() {
            let folder = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
            disc.add_folder(folder)?;
        }
        // Any copy of Abuse has these.
        for needed in ["abuse.lsp", "art/title.spe", "levels/level00.spe", "sfx/zap2.wav", "music/intro.hmi"] {
            if !disc.files.contains_key(needed) {
                return Err(format!("This is not a complete copy of Abuse: {needed} is missing"));
            }
        }
        Ok(disc)
    }

    fn add_archive(&mut self, name: &'static str, data: Rc<[u8]>) -> Result<(), String> {
        for (path, packed) in lha_files(&data)? {
            self.files.insert(path, Source::Packed(packed));
        }
        self.archives.push((name, data));
        Ok(())
    }

    fn add_folder(&mut self, folder: &Path) -> Result<(), String> {
        let entries = fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if path.is_dir() {
                if FOLDERS.contains(&name.as_str()) {
                    self.add_tree(&path, &name, 0);
                }
            } else if let Some(archive) = ARCHIVES.into_iter().find(|a| *a == name) {
                let data = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                self.add_archive(archive, data.into())?;
            } else if name == "abuse.lsp" {
                self.files.insert(name, Source::Plain(path));
            }
        }
        Ok(())
    }

    fn add_tree(&mut self, folder: &Path, prefix: &str, depth: usize) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = format!("{prefix}/{}", entry.file_name().to_string_lossy().to_lowercase());
            if path.is_dir() {
                if depth < 8 {
                    self.add_tree(&path, &name, depth + 1);
                }
            } else {
                self.files.insert(name, Source::Plain(path));
            }
        }
    }

    /// Copies the game into a folder that [`Disc::open`] can read, so that the disc can go back in its box.
    pub fn install(&self, folder: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", folder.display());
        fs::create_dir_all(folder).map_err(fail)?;
        for (name, data) in &self.archives {
            fs::write(folder.join(name), data).map_err(fail)?;
        }
        for (name, source) in &self.files {
            if let Source::Plain(from) = source {
                let to = folder.join(name);
                fs::create_dir_all(to.parent().unwrap_or(folder)).map_err(fail)?;
                fs::copy(from, to).map_err(fail)?;
            }
        }
        Ok(())
    }

    pub fn read(&self, path: &str) -> Option<Rc<[u8]>> {
        let path = path.replace('\\', "/").to_lowercase();
        if let Some(data) = self.unpacked.borrow().get(&path) {
            return Some(data.clone());
        }
        let data: Rc<[u8]> = match self.files.get(&path)? {
            Source::Plain(file) => fs::read(file).ok()?.into(),
            Source::Packed(p) => match p.unpack() {
                Ok(data) => data.into(),
                Err(e) => {
                    eprintln!("{path}: {e}");
                    return None;
                }
            },
        };
        self.unpacked.borrow_mut().insert(path, data.clone());
        Some(data)
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.files.keys().cloned().collect();
        names.sort();
        names
    }
}

// ---- ISO 9660 ----------------------------------------------------------------------------------

/// The files in the top folder of a disc image. Raw `.bin` tracks wrap each block in a larger sector.
struct Iso {
    path: PathBuf,
    sector: u64,
    offset: u64,
    files: HashMap<String, (u64, usize)>,
}

impl Iso {
    fn open(path: &Path) -> Option<Iso> {
        for (sector, offset) in [(BLOCK as u64, 0), (2352, 16), (2352, 24)] {
            let mut iso = Iso { path: path.to_path_buf(), sector, offset, files: HashMap::new() };
            let Ok(volume) = iso.blocks(16, BLOCK) else { continue };
            if &volume[1..6] != b"CD001" {
                continue;
            }
            let (start, size) = extent(&volume[156..]);
            let folder = iso.blocks(start, size).ok()?;
            let mut i = 0;
            while i < folder.len() {
                let length = folder[i] as usize;
                if length == 0 {
                    // Records never cross a block, so the rest of this one is padding.
                    i = (i / BLOCK + 1) * BLOCK;
                    continue;
                }
                let Some(record) = folder.get(i..i + length).filter(|r| r.len() > 33) else { break };
                i += length;
                let name = &record[33..(33 + record[32] as usize).min(record.len())];
                let name = String::from_utf8_lossy(name).to_lowercase();
                if record[25] & 2 == 0 {
                    iso.files.insert(name.split(';').next().unwrap_or("").to_string(), extent(record));
                }
            }
            return Some(iso);
        }
        None
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        match self.files.get(name) {
            Some(&(start, size)) => self.blocks(start, size).map(Some),
            None => Ok(None),
        }
    }

    fn blocks(&self, start: u64, size: usize) -> Result<Vec<u8>, String> {
        let damaged = || "The disc image is damaged".to_string();
        let mut file = File::open(&self.path).map_err(|e| e.to_string())?;
        let length = file.metadata().map_err(|e| e.to_string())?.len();
        if size as u64 > length {
            return Err(damaged());
        }
        let mut data = vec![0; size];
        for (i, block) in data.chunks_mut(BLOCK).enumerate() {
            file.seek(SeekFrom::Start((start + i as u64) * self.sector + self.offset)).map_err(|_| damaged())?;
            file.read_exact(block).map_err(|_| damaged())?;
        }
        Ok(data)
    }
}

/// Where a directory record says its file is: the first block and the size in bytes.
fn extent(record: &[u8]) -> (u64, usize) {
    let u32_at = |i: usize| u32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]);
    (u32_at(2) as u64, u32_at(10) as usize)
}

// ---- LHA ---------------------------------------------------------------------------------------

/// Lists an LHA archive. Each `.DAT` file is a DOS program with its archive on the end. The disc only
/// uses level 0 headers, with files either stored (`lh0`) or packed (`lh5`).
fn lha_files(data: &Rc<[u8]>) -> Result<Vec<(String, Packed)>, String> {
    let mut files = Vec::new();
    let Some(mut pos) = (0..data.len()).find(|&i| is_header(data, i)) else {
        return Ok(files);
    };
    while is_header(data, pos) {
        let header = &data[pos..pos + data[pos] as usize + 2];
        let start = pos + header.len();
        let u32_at = |i: usize| u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]) as usize;
        let (packed, size) = (u32_at(7), u32_at(11));
        let name_end = 22 + header[21] as usize;
        let name = String::from_utf8_lossy(&header[22..name_end]).replace('\\', "/").to_lowercase();
        let stored = header[5] == b'0';
        if packed > data.len() - start || size > 64 << 20 || (stored && size != packed) {
            return Err("An archive on the disc is damaged".into());
        }
        let checksum = u16::from_le_bytes([header[name_end], header[name_end + 1]]);
        files.push((name, Packed { archive: data.clone(), start, packed, size, checksum, stored }));
        pos = start + packed;
    }
    Ok(files)
}

fn is_header(data: &[u8], pos: usize) -> bool {
    let Some(&size) = data.get(pos) else { return false };
    let Some(h) = data.get(pos..pos + size as usize + 2) else { return false };
    size >= 22
        && &h[2..5] == b"-lh"
        && matches!(h[5], b'0' | b'5')
        && h[6] == b'-'
        && h[20] == 0
        && h[21] as usize + 22 <= size as usize
        && h[2..].iter().fold(0u8, |sum, &b| sum.wrapping_add(b)) == h[1]
}

impl Packed {
    fn unpack(&self) -> Result<Vec<u8>, String> {
        let input = &self.archive[self.start..self.start + self.packed];
        let data = if self.stored { input.to_vec() } else { Decoder { data: input, bit: 0 }.unpack(self.size)? };
        let mut crc = 0u16;
        for &b in &data {
            crc ^= b as u16;
            for _ in 0..8 {
                crc = crc >> 1 ^ (crc & 1) * 0xa001;
            }
        }
        if crc == self.checksum {
            Ok(data)
        } else {
            Err("the file on the disc is damaged".into())
        }
    }
}

/// Huffman codes over an 8 KB sliding window.
struct Decoder<'a> {
    data: &'a [u8],
    bit: usize,
}

/// Canonical codes: shorter ones first, then in symbol order.
enum Codes {
    Only(usize),
    Table { counts: [i32; 17], symbols: Vec<usize> },
}

type Damaged = Result<usize, String>;

fn damaged<T>() -> Result<T, String> {
    Err("the packed data is damaged".into())
}

impl Decoder<'_> {
    fn unpack(&mut self, size: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(size);
        let (mut symbols, mut offsets) = (Codes::Only(0), Codes::Only(0));
        let mut left = 0;
        while out.len() < size {
            if left == 0 {
                left = self.bits(16)?;
                let lengths = self.read_lengths(5, 3)?;
                symbols = self.read_symbols(&lengths)?;
                offsets = self.read_lengths(4, usize::MAX)?;
                if left == 0 {
                    return damaged();
                }
            }
            left -= 1;
            let symbol = self.next(&symbols)?;
            if symbol < 256 {
                out.push(symbol as u8);
                continue;
            }
            let mut offset = self.next(&offsets)?;
            if offset > 1 {
                offset = (1 << (offset - 1)) + self.bits(offset - 1)?;
            }
            let Some(from) = out.len().checked_sub(offset + 1) else { return damaged() };
            for i in from..from + symbol - 253 {
                if out.len() < size {
                    out.push(out[i]);
                }
            }
        }
        Ok(out)
    }

    fn bits(&mut self, count: usize) -> Damaged {
        let mut value = 0;
        for _ in 0..count {
            let Some(byte) = self.data.get(self.bit / 8) else { return damaged() };
            value = value << 1 | (byte >> (7 - self.bit % 8) & 1) as usize;
            self.bit += 1;
        }
        Ok(value)
    }

    fn read_lengths(&mut self, width: usize, gap: usize) -> Result<Codes, String> {
        let count = self.bits(width)?;
        if count == 0 {
            return Ok(Codes::Only(self.bits(width)?));
        }
        let mut lengths = Vec::new();
        while lengths.len() < count {
            let mut length = self.bits(3)?;
            if length == 7 {
                while self.bits(1)? == 1 {
                    length += 1;
                }
            }
            lengths.push(length);
            // Symbols 3 to 5 are often unused, so the format packs that gap into two bits.
            if lengths.len() == gap {
                let skip = self.bits(2)?;
                lengths.resize(gap + skip, 0);
            }
        }
        Codes::new(&lengths)
    }

    fn read_symbols(&mut self, codes: &Codes) -> Result<Codes, String> {
        let count = self.bits(9)?;
        if count == 0 {
            return Ok(Codes::Only(self.bits(9)?));
        }
        let mut lengths = Vec::new();
        while lengths.len() < count {
            let zeroes = match self.next(codes)? {
                0 => 1,
                1 => 3 + self.bits(4)?,
                2 => 20 + self.bits(9)?,
                length => {
                    lengths.push(length - 2);
                    continue;
                }
            };
            lengths.resize(lengths.len() + zeroes, 0);
        }
        Codes::new(&lengths)
    }

    fn next(&mut self, codes: &Codes) -> Damaged {
        let (counts, symbols) = match codes {
            Codes::Only(symbol) => return Ok(*symbol),
            Codes::Table { counts, symbols } => (counts, symbols),
        };
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in &counts[1..] {
            code |= self.bits(1)? as i32;
            if code - first < count {
                return symbols.get((index + code - first) as usize).copied().map_or_else(damaged, Ok);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        damaged()
    }
}

impl Codes {
    fn new(lengths: &[usize]) -> Result<Codes, String> {
        let mut counts = [0; 17];
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|&i| lengths[i] > 0).collect();
        for &i in &symbols {
            if lengths[i] > 16 {
                return damaged();
            }
            counts[lengths[i]] += 1;
        }
        symbols.sort_by_key(|&i| lengths[i]);
        Ok(Codes::Table { counts, symbols })
    }
}
