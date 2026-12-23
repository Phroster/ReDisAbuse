//! Instruments and their recordings, from a Downloadable Sounds (DLS) level 1 file.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// How a recording is tuned and looped. A loop of length 0 plays once.
#[derive(Clone, Copy, Default)]
pub struct Tuning {
    pub key: i32,
    pub cents: i32,
    pub decibels: f32,
    pub loop_start: usize,
    pub loop_length: usize,
}

pub struct Wave {
    pub rate: u32,
    pub samples: Vec<f32>,
    pub tuning: Option<Tuning>,
}

/// Which keys play which recording, and how.
#[derive(Clone, Default)]
pub struct Region {
    keys: (u16, u16),
    velocities: (u16, u16),
    /// A note of the same key does not cut off the one before.
    pub overlaps: bool,
    /// Notes of the same group cut each other off.
    pub group: u16,
    pub wave: usize,
    pub tuning: Option<Tuning>,
    pub shape: Option<Rc<Shape>>,
}

/// The connections that shape a note, such as its envelopes and vibrato.
#[derive(Default)]
pub struct Shape(Vec<([u16; 3], i32)>);

impl Shape {
    fn scale(&self, source: u16, control: u16, target: u16) -> Option<i32> {
        self.0.iter().find(|(c, _)| *c == [source, control, target]).map(|c| c.1)
    }

    pub fn value(&self, source: u16, control: u16, target: u16) -> Option<f32> {
        self.scale(source, control, target).map(|s| s as f32 / 65536.0)
    }

    /// A time in seconds, which the velocity or the key of a note can stretch.
    pub fn seconds(&self, target: u16, source: u16, amount: f32) -> f32 {
        match self.scale(0, 0, target) {
            None | Some(i32::MIN) => 0.0,
            Some(s) => {
                let more = if source == 0 { 0.0 } else { amount * self.value(source, 0, target).unwrap_or(0.0) };
                ((s as f32 / 65536.0 + more) / 1200.0).exp2()
            }
        }
    }
}

pub struct Bank {
    data: Vec<u8>,
    instruments: HashMap<(u32, u32), Vec<Rc<Region>>>,
    wave_starts: Vec<usize>,
    waves: HashMap<usize, Rc<Wave>>,
}

const DRUMS: u32 = 0x8000_0000;

/// The chunks of a RIFF file. A list has its own type as the tag, and a range that covers its contents.
fn chunks(data: &[u8], mut pos: usize, end: usize) -> Vec<([u8; 4], usize, usize)> {
    let mut all = Vec::new();
    let end = end.min(data.len());
    while pos + 8 <= end {
        let tag = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
        let size = int(data, pos + 4) as usize;
        if size > end - pos - 8 {
            break;
        }
        if (tag == *b"RIFF" || tag == *b"LIST") && size >= 4 {
            let kind = [data[pos + 8], data[pos + 9], data[pos + 10], data[pos + 11]];
            all.push((kind, pos + 12, pos + 8 + size));
        } else {
            all.push((tag, pos + 8, pos + 8 + size));
        }
        pos += 8 + size + (size & 1);
    }
    all
}

/// Numbers past the end of a damaged file are 0.
fn int(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn short(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}

impl Bank {
    /// The Roland set that Windows uses to play MIDI files.
    pub fn system() -> Option<Bank> {
        let windows = std::env::var_os("SystemRoot")?;
        let path: PathBuf = [windows, "System32".into(), "drivers".into(), "gm.dls".into()].iter().collect();
        Bank::parse(std::fs::read(path).ok()?)
    }

    pub fn parse(data: Vec<u8>) -> Option<Bank> {
        let mut bank =
            Bank { data, instruments: HashMap::new(), wave_starts: Vec::new(), waves: HashMap::new() };
        let &(kind, start, end) = chunks(&bank.data, 0, bank.data.len()).first()?;
        if kind != *b"DLS " {
            return None;
        }
        let mut pool = 0;
        for (tag, a, b) in chunks(&bank.data, start, end) {
            match &tag {
                b"ptbl" => {
                    let first = a + int(&bank.data, a) as usize;
                    let count = (int(&bank.data, a + 4) as usize).min(bank.data.len() / 4);
                    bank.wave_starts = (0..count).map(|i| int(&bank.data, first + 4 * i) as usize).collect();
                }
                b"wvpl" => pool = a,
                b"lins" => {
                    for (_, c, d) in chunks(&bank.data, a, b) {
                        let (id, regions) = bank.read_instrument(c, d);
                        bank.instruments.insert(id, regions);
                    }
                }
                _ => {}
            }
        }
        for s in &mut bank.wave_starts {
            *s += pool;
        }
        Some(bank)
    }

    fn read_instrument(&self, start: usize, end: usize) -> ((u32, u32), Vec<Rc<Region>>) {
        let (mut id, mut regions, mut shared) = ((0, 0), Vec::new(), Rc::new(Shape::default()));
        for (tag, a, b) in chunks(&self.data, start, end) {
            match &tag {
                b"insh" => id = (int(&self.data, a + 4), int(&self.data, a + 8)),
                b"lrgn" => regions = chunks(&self.data, a, b).iter().map(|r| self.read_region(r.1, r.2)).collect(),
                b"lart" => shared = self.read_shape(a, b),
                _ => {}
            }
        }
        for r in &mut regions {
            r.shape.get_or_insert_with(|| shared.clone());
        }
        (id, regions.into_iter().map(Rc::new).collect())
    }

    fn read_region(&self, start: usize, end: usize) -> Region {
        let mut r = Region::default();
        for (tag, a, b) in chunks(&self.data, start, end) {
            let word = |i: usize| short(&self.data, a + 2 * i);
            match &tag {
                b"rgnh" => {
                    r.keys = (word(0), word(1));
                    r.velocities = (word(2), word(3));
                    r.overlaps = word(4) & 1 != 0;
                    r.group = word(5);
                }
                b"wsmp" => r.tuning = Some(self.read_tuning(a)),
                b"wlnk" => r.wave = int(&self.data, a + 8) as usize,
                b"lart" => r.shape = Some(self.read_shape(a, b)),
                _ => {}
            }
        }
        r
    }

    fn read_shape(&self, start: usize, end: usize) -> Rc<Shape> {
        let mut shape = Shape::default();
        for (tag, a, b) in chunks(&self.data, start, end) {
            if tag == *b"art1" {
                let first = a + int(&self.data, a) as usize;
                let count = (int(&self.data, a + 4) as usize).min((b - a) / 12);
                for at in (0..count).map(|i| first + 12 * i) {
                    let word = |i: usize| short(&self.data, at + 2 * i);
                    shape.0.push(([word(0), word(1), word(2)], int(&self.data, at + 8) as i32));
                }
            }
        }
        Rc::new(shape)
    }

    fn read_tuning(&self, pos: usize) -> Tuning {
        let mut t = Tuning {
            key: short(&self.data, pos + 4) as i32,
            cents: short(&self.data, pos + 6) as i16 as i32,
            decibels: int(&self.data, pos + 8) as i32 as f32 / 655360.0,
            ..Default::default()
        };
        if int(&self.data, pos + 16) > 0 {
            let at = pos + int(&self.data, pos) as usize;
            t.loop_start = int(&self.data, at + 8) as usize;
            t.loop_length = int(&self.data, at + 12) as usize;
        }
        t
    }

    pub fn wave(&mut self, index: usize) -> Option<Rc<Wave>> {
        if let Some(w) = self.waves.get(&index) {
            return Some(w.clone());
        }
        let start = *self.wave_starts.get(index)?;
        let end = start + 8 + int(&self.data, start + 4) as usize;
        let mut wave = Wave { rate: 22050, samples: Vec::new(), tuning: None };
        let mut wide = true;
        for (tag, a, b) in chunks(&self.data, start + 12, end) {
            match &tag {
                b"fmt " => {
                    wave.rate = int(&self.data, a + 4).max(1);
                    wide = short(&self.data, a + 14) == 16;
                }
                b"wsmp" => wave.tuning = Some(self.read_tuning(a)),
                b"data" => {
                    let bytes = &self.data[a..b];
                    wave.samples = if wide {
                        bytes.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect()
                    } else {
                        bytes.iter().map(|&s| (s as f32 - 128.0) / 128.0).collect()
                    };
                }
                _ => {}
            }
        }
        let wave = Rc::new(wave);
        self.waves.insert(index, wave.clone());
        Some(wave)
    }

    /// The region for a note. Without the right instrument, the first one takes its place.
    pub fn find(&self, channel: u8, bank: u8, program: u8, key: u8, velocity: u8) -> Option<Rc<Region>> {
        let drums = if channel == 9 { DRUMS } else { 0 };
        let inside = |range: (u16, u16), n: u8| (range.0..=range.1).contains(&(n as u16));
        [(drums | (bank as u32) << 8, program as u32), (drums, program as u32), (drums, 0)].iter().find_map(|id| {
            let regions = self.instruments.get(id)?;
            regions.iter().find(|r| inside(r.keys, key) && inside(r.velocities, velocity)).cloned()
        })
    }
}
