//! Everything that the scripts register from the art and sound files, loaded when first used.
//! Follows `cache.cpp`, without the part that throws things out again when a 1996 PC runs out of memory.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::files::Files;
use crate::image::{Image, Palette};
use crate::items::{BackTile, Boundary, Figure, ForeTile, Particles, Tint, TILE_H, TILE_W};
use crate::spe::{self, Bytes, Spe};

pub type AssetId = u32;

struct Item {
    file: Rc<str>,
    kind: u8,
    /// Where the item starts in its file, or `None` when the file does not have it.
    offset: Option<usize>,
    data: OnceCell<Data>,
}

enum Data {
    Figure(Rc<Figure>),
    Fore(Rc<ForeTile>),
    Back(Rc<BackTile>),
    Image(Rc<Image>),
    Particles(Rc<Particles>),
    Tint(Rc<Tint>),
    Sound(Rc<Sound>),
}

/// One of the original's effects. All are 8-bit with one channel and 11025 samples in a second.
pub struct Sound {
    pub samples: Arc<[u8]>,
}

pub struct Assets {
    items: Vec<Item>,
    known: HashMap<(Rc<str>, usize), AssetId>,
    open: RefCell<HashMap<String, Option<Spe>>>,
    pub palette: Palette,
}

impl Assets {
    pub fn new() -> Self {
        Assets { items: Vec::new(), known: HashMap::new(), open: RefCell::default(), palette: Palette::default() }
    }

    /// The directory of a `.spe` file.
    pub fn spe(&self, files: &Files, path: &str) -> Option<Spe> {
        if let Some(s) = self.open.borrow().get(path) {
            return s.clone();
        }
        let s = files.read(path).and_then(Spe::parse);
        self.open.borrow_mut().insert(path.to_string(), s.clone());
        s
    }

    /// Gives an item a number. Registering it again returns the same number.
    pub fn register(&mut self, files: &Files, path: &str, name: &str, kind: u8) -> Result<AssetId, AssetId> {
        let (found, kind) = if kind == spe::EXTERN_SFX {
            (files.read(path).map(|_| 0), kind)
        } else {
            let spe = self.spe(files, path);
            match spe.as_ref().and_then(|s| s.find_as(name, kind)) {
                Some(e) => (Some(e.offset), e.kind),
                None => (None, kind),
            }
        };
        let file: Rc<str> = Rc::from(path);
        if let Some(offset) = found {
            if let Some(&id) = self.known.get(&(file.clone(), offset)) {
                return Ok(id);
            }
        }
        let id = self.items.len() as AssetId;
        if let Some(offset) = found {
            self.known.insert((file.clone(), offset), id);
        }
        self.items.push(Item { file, kind, offset: found, data: OnceCell::new() });
        found.map(|_| id).ok_or(id)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// The file that an item comes from.
    pub fn file(&self, id: AssetId) -> &str {
        self.items.get(id as usize).map_or("", |i| &i.file)
    }

    fn data(&self, files: &Files, id: AssetId) -> Option<&Data> {
        let item = self.items.get(id as usize)?;
        item.offset?;
        Some(item.data.get_or_init(|| self.load(files, item)))
    }

    fn load(&self, files: &Files, item: &Item) -> Data {
        if item.kind == spe::EXTERN_SFX {
            return Data::Sound(Rc::new(files.read(&item.file).and_then(|d| Sound::parse(&d)).unwrap_or_default()));
        }
        let data = self.spe(files, &item.file).map(|s| s.data).unwrap_or_else(|| Rc::from([]));
        let mut b = Bytes::new(data, item.offset.unwrap_or(0));
        match item.kind {
            spe::CHARACTER | spe::CHARACTER2 => Data::Figure(Rc::new(Figure::read(&mut b, item.kind))),
            spe::FORETILE => Data::Fore(Rc::new(ForeTile::read(&mut b))),
            spe::BACKTILE => Data::Back(Rc::new(BackTile::read(&mut b))),
            spe::PARTICLE => Data::Particles(Rc::new(Particles::read(&mut b))),
            spe::PALETTE => Data::Tint(Rc::new(Tint::read(&mut b, &self.palette))),
            _ => Data::Image(Rc::new(Image::read(&mut b))),
        }
    }

    pub fn figure(&self, files: &Files, id: AssetId) -> Rc<Figure> {
        match self.data(files, id) {
            Some(Data::Figure(f)) => f.clone(),
            _ => Rc::new(Figure {
                forward: Image::new(1, 1),
                backward: Image::new(1, 1),
                hit_damage: 0,
                x_center: 0,
                advance: 0,
                f_damage: Boundary::default(),
                b_damage: Boundary::default(),
                hit: Vec::new(),
            }),
        }
    }

    pub fn fore(&self, files: &Files, id: AssetId) -> Rc<ForeTile> {
        match self.data(files, id) {
            Some(Data::Fore(t)) => t.clone(),
            _ => Rc::new(ForeTile { image: Image::new(TILE_W, TILE_H), outline: Boundary::default() }),
        }
    }

    pub fn back(&self, files: &Files, id: AssetId) -> Rc<BackTile> {
        match self.data(files, id) {
            Some(Data::Back(t)) => t.clone(),
            _ => Rc::new(BackTile { image: Image::new(1, 1) }),
        }
    }

    /// A picture. Characters and tiles have one too.
    pub fn image(&self, files: &Files, id: AssetId) -> Rc<Image> {
        match self.data(files, id) {
            Some(Data::Image(i)) => i.clone(),
            Some(Data::Figure(f)) => Rc::new(f.forward.clone()),
            Some(Data::Fore(t)) => Rc::new(t.image.clone()),
            Some(Data::Back(t)) => Rc::new(t.image.clone()),
            _ => Rc::new(Image::new(1, 1)),
        }
    }

    pub fn particles(&self, files: &Files, id: AssetId) -> Rc<Particles> {
        match self.data(files, id) {
            Some(Data::Particles(p)) => p.clone(),
            _ => Rc::new(Particles { parts: Vec::new() }),
        }
    }

    pub fn tint(&self, files: &Files, id: AssetId) -> Rc<Tint> {
        match self.data(files, id) {
            Some(Data::Tint(t)) => t.clone(),
            _ => Rc::new(Tint(std::array::from_fn(|i| i as u8), self.palette.clone())),
        }
    }

    /// The original's effect. There is never a stand-in: what the disc does not have stays silent.
    pub fn sound(&self, files: &Files, id: AssetId) -> Option<Rc<Sound>> {
        match self.data(files, id) {
            Some(Data::Sound(s)) if !s.samples.is_empty() => Some(s.clone()),
            _ => None,
        }
    }
}

impl Default for Sound {
    fn default() -> Self {
        Sound { samples: Arc::from([]) }
    }
}

impl Sound {
    /// Reads a WAV file. Like the original, it takes no notice of the rate in there.
    pub fn parse(data: &[u8]) -> Option<Sound> {
        if !data.starts_with(b"RIFF") || data.get(8..12)? != b"WAVE" {
            return None;
        }
        let u32_at = |i: usize| Some(u32::from_le_bytes(data.get(i..i + 4)?.try_into().ok()?));
        let mut pos = 12;
        let mut known = false;
        while let Some(size) = u32_at(pos + 4) {
            let start = pos + 8;
            let end = start.saturating_add(size as usize).min(data.len());
            match &data[pos..pos + 4] {
                b"fmt " => {
                    if data.get(start..start + 4)? != [1, 0, 1, 0] || data.get(start + 14)? != &8 {
                        return None;
                    }
                    known = true;
                }
                b"data" if known => return Some(Sound { samples: data[start..end].into() }),
                _ => {}
            }
            pos = end + (size as usize & 1);
        }
        None
    }
}
