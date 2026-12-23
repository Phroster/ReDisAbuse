//! The whole state of the game, and one step of it. Follows `game.cpp`.
//!
//! The original keeps all of this in global variables that everything else reaches for. Here it is
//! one struct, and each file adds the methods for its part.

use std::rc::Rc;

use crate::assets::{AssetId, Assets};
use crate::compiled::Compiled;
use crate::draw::Draw;
use crate::files::Files;
use crate::image::{ColorFilter, Font, Image, Palette};
use crate::level::{distance, Level};
use crate::light::Light;
use crate::lisp::Lisp;
use crate::object::{CharType, ObjId, Objects};
use crate::particle::ParticleAnim;
use crate::spe;
use crate::view::View;

/// Something to hear. Only the original's scripts and engine code ask for these.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    /// `volume` goes up to 127.
    Sound { id: AssetId, volume: i32 },
    Song(String),
    StopSong,
}

/// What the game around the engine does for it while a script waits.
pub trait Front {
    /// Lets the player choose where to save. Returns the slot, or 0 for none.
    fn choose_slot(&mut self, engine: &mut Engine) -> i32;
    /// The screen at the end of a level.
    fn show_stats(&mut self, engine: &mut Engine);
}

pub struct Engine {
    // the scripts
    pub lisp: Lisp,
    pub depth: u32,
    pub quit: bool,
    pub print_to: Option<Vec<u8>>,
    pub script_errors: u32,
    pub verbose: bool,
    /// The least and most arguments of the engine's functions, by their numbers.
    pub cfun_limits: Vec<(i32, i32)>,
    pub lfun_limits: Vec<(i32, i32)>,

    // what the scripts have defined
    pub files: Files,
    pub assets: Assets,
    pub color_filter: ColorFilter,
    /// The big, the small and the console font.
    pub font_images: [Option<AssetId>; 3],
    pub font: Font,
    pub types: Vec<Rc<CharType>>,
    pub no_type: Rc<CharType>,
    pub type_names: Vec<Rc<str>>,
    pub foretiles: Vec<Option<AssetId>>,
    pub backtiles: Vec<Option<AssetId>>,
    pub weapon_types: Vec<u16>,
    pub particle_seqs: Vec<Rc<Vec<AssetId>>>,
    /// The type that marks where a player starts.
    pub start_type: u16,
    pub player_type: u16,
    pub s: Compiled,
    pub bad_guys: Vec<bool>,
    pub dark_color: u8,
    pub medium_color: u8,
    pub bright_color: u8,

    // the level
    pub objs: Objects,
    /// The object that the running script belongs to.
    pub cur: ObjId,
    pub level: Level,
    pub players: Vec<View>,
    pub lights: Vec<Light>,
    pub next_light: u32,
    pub particles: Vec<ParticleAnim>,
    /// Where the game is in its table of random numbers.
    pub rand_on: u16,
    /// Writes down what every object does in a step, to compare with the original's recordings.
    pub trace: bool,
    pub last_tile_hit: (i32, i32),

    // what there is to see
    pub draws: Vec<Draw>,
    pub drawing: ObjId,
    /// How much further the window looks than the original's, to each side.
    pub draw_margin: (i32, i32),
    /// Added to the whole palette for one step.
    pub palette_tint: [i32; 3],
    pub ambient_ramp: i32,
    pub help_text: String,
    /// How long the help text has been there, or -1.
    pub help_frames: i32,
    pub cursor: Option<(AssetId, i32, i32)>,
    /// The picture for the next saved game.
    pub thumbnail: Option<Image>,

    // what the game around the engine has to do
    pub cues: Vec<Cue>,
    pub sfx_volume: i32,
    pub wanted_state: Option<i32>,
    pub wanted_level: Option<String>,
    pub wanted_end: bool,
    pub first_level: String,
    pub last_slot: i32,
    pub keys_down: Vec<bool>,
    pub front: Option<Box<dyn Front>>,
}

impl Engine {
    /// Runs the original's scripts. After that everything is there to load a level.
    pub fn new(files: Files, verbose: bool) -> Result<Engine, String> {
        let mut e = Engine {
            lisp: Lisp::new(),
            depth: 0,
            quit: false,
            print_to: None,
            script_errors: 0,
            verbose,
            cfun_limits: Vec::new(),
            lfun_limits: Vec::new(),
            files,
            assets: Assets::new(),
            color_filter: ColorFilter::default(),
            font_images: [None; 3],
            font: Font::new(&Image::new(1, 1)),
            types: Vec::new(),
            no_type: Rc::new(CharType::default()),
            type_names: Vec::new(),
            foretiles: Vec::new(),
            backtiles: Vec::new(),
            weapon_types: Vec::new(),
            particle_seqs: Vec::new(),
            start_type: u16::MAX,
            player_type: 0,
            s: Compiled::default(),
            bad_guys: Vec::new(),
            dark_color: 0,
            medium_color: 0,
            bright_color: 0,
            objs: Objects::default(),
            cur: ObjId::NONE,
            level: Level::default(),
            players: Vec::new(),
            lights: Vec::new(),
            next_light: 1,
            particles: Vec::new(),
            rand_on: 0,
            trace: false,
            last_tile_hit: (0, 0),
            draws: Vec::new(),
            drawing: ObjId::NONE,
            draw_margin: (0, 0),
            palette_tint: [0; 3],
            ambient_ramp: 0,
            help_text: String::new(),
            help_frames: -1,
            cursor: None,
            thumbnail: None,
            cues: Vec::new(),
            sfx_volume: 127,
            wanted_state: None,
            wanted_level: None,
            wanted_end: false,
            first_level: "levels/level00.spe".to_string(),
            last_slot: 0,
            keys_down: vec![false; 512],
            front: None,
        };
        e.define_natives();
        if !e.load_script("abuse.lsp", false) {
            return Err("abuse.lsp is missing".to_string());
        }
        e.look_up_compiled();
        e.lisp.collect();

        match e.type_names.iter().position(|n| &**n == "START") {
            Some(n) => e.start_type = n as u16,
            None => return Err("The scripts define no START".to_string()),
        }
        if e.players.is_empty() {
            return Err("The scripts create no player".to_string());
        }
        // The original takes the small font on a screen of its own size.
        let Some(font) = e.font_images[1].or(e.font_images[0]) else {
            return Err("The scripts load no font".to_string());
        };
        e.font = Font::new(&e.assets.image(&e.files, font));

        // The colours of its windows, which the scripts use too.
        let frame = match e.global("frame_file") {
            Some(v) => e.string_of(v),
            None => "art/frame.spe".to_string(),
        };
        let colors = e.register(&frame, "window_colors", spe::IMAGE);
        let colors = e.assets.image(&e.files, colors);
        e.bright_color = colors.get(0, 0);
        e.medium_color = colors.get(1, 0);
        e.dark_color = colors.get(2, 0);
        Ok(e)
    }

    pub fn palette(&self) -> &Palette {
        &self.assets.palette
    }

    /// Lets the game around the engine do something, if there is one.
    pub fn with_front<T: Default>(&mut self, f: impl FnOnce(&mut dyn Front, &mut Engine) -> T) -> T {
        match self.front.take() {
            Some(mut front) => {
                let ret = f(&mut *front, self);
                self.front = Some(front);
                ret
            }
            None => T::default(),
        }
    }

    /// Plays a sound at a place in the level: quieter the further away from the player. `volume`
    /// goes up to 127. This follows the program of 1996. Later versions also play what is quieter
    /// than 15, and they let sounds come from the side.
    pub fn play_sound(&mut self, id: i32, volume: i32, x: i32, y: i32) {
        if volume < 15 || id < 0 {
            return;
        }
        let mut d = i32::MAX;
        for v in &self.players {
            let (cx, cy) = match v.focus {
                Some(f) => (self.objs[f].x, self.objs[f].y),
                None => ((v.cx1 + v.cx2) / 2, (v.cy1 + v.cy2) / 2),
            };
            d = d.min(distance((cx - x).abs(), (cy - y).abs()));
        }
        if d > 500 {
            return;
        }
        let d = (d - 100).max(0);
        let volume = (400 - d) * self.sfx_volume / 400 - (127 - volume);
        if volume > 0 {
            self.cues.push(Cue::Sound { id: id as AssetId, volume });
        }
    }

    /// The song that belongs to the level, if it has one of its own.
    pub fn level_song(&self) -> Option<String> {
        let name = self.level.first_name.replace('\\', "/");
        if !name.contains("levels/level") {
            return None;
        }
        // Sic: these are the characters that the original takes, wherever the level is.
        let digits: String = name.chars().skip(12).take(2).collect();
        let song = format!("music/abuse{digits}.hmi");
        self.files.read(&song).map(|_| song)
    }

    /// One step of the game, of which there are fifteen in a second.
    pub fn step(&mut self) {
        // Nothing but the symbols holds on to Lisp objects between two steps.
        if self.lisp.should_collect() {
            self.lisp.collect();
        }
        if !self.level.loaded {
            return;
        }
        self.unactivate_all();
        for p in 0..self.players.len() {
            self.scroll(p);
            let v = &self.players[p];
            if v.focus.is_some() {
                let (w, h) = (v.cx2 - v.cx1 + 1, v.cy2 - v.cy1 + 1);
                let (x, y) = (v.xoff(), v.yoff());
                self.add_actives(x - w / 4, y - h / 4, x + w + w / 4, y + h + h / 4);
            }
        }
        self.palette_tint = [0; 3];
        self.ambient_ramp = 0;
        for p in 0..self.players.len() {
            self.scroll(p);
        }
        self.level_tick();
    }

    /// Moves the camera after its player.
    fn scroll(&mut self, p: usize) {
        if let Some(f) = self.players[p].focus {
            let (x, y) = (self.objs[f].x, self.objs[f].y);
            self.players[p].update_scroll(x, y);
        }
    }
}
