//! The main menu with its windows, and the choice of a saved game.
//! Follows `menu.cpp`, `gamma.cpp` and `loadgame.cpp`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::canvas::Canvas;
use crate::engine::Engine;
use crate::image::Image;
use crate::keys;
use crate::settings::DIFFICULTIES;
use crate::shell::{full_picture, monitor, wish, Area, Shell, Wish};
use crate::spe::{self, Spe};
use crate::stage::SCALE;
use crate::window::Order;

/// The disc has numbers for this many.
const SLOTS: i32 = 5;
/// After this long without a touch the menu plays a recording.
const IDLE: Duration = Duration::from_secs(10);
/// The steps of the volume, from 0 to 127.
const VOLUME_STEP: i32 = 16;
/// How many shades of gray there are to pick from.
const GRAYS: i32 = 32;

/// What the player wants to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Return,
    Start,
    Load(i32),
    /// Shows a recorded game.
    Demo,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Return,
    Load,
    Start,
    Difficulty,
    Brightness,
    Volume,
    Credits,
    Quit,
}

pub fn save_name(slot: i32) -> String {
    format!("save{slot:04}.spe")
}

/// The brightness that makes one of the dark grays just visible. Follows `gamma.cpp`.
pub fn gamma(gray: i32) -> f32 {
    let level = |v: i32| (v as f32 / 255.0).ln();
    level((gray * 4).clamp(1, 128)) / level(16)
}

/// The picture inside a saved game.
fn thumbnail(e: &Engine, slot: i32) -> Option<Image> {
    let file = e.files.read_local(&save_name(slot)).and_then(Spe::parse)?;
    let entry = file.find_as("thumb nail", spe::IMAGE)?;
    Some(Image::read(&mut file.open(entry)))
}

impl Shell {
    fn icon(&self, e: &mut Engine, number: i32, state: i32) -> Rc<Image> {
        self.image(e, "art/icons.spe", &format!("newi{:04}.pcx", number * 3 + state))
    }

    /// The icons that make sense right now, from top to bottom.
    fn items(&self, e: &Engine) -> Vec<Item> {
        let mut items = Vec::new();
        if e.level.loaded {
            items.push(Item::Return);
        }
        if (1..=SLOTS).any(|s| e.files.read_local(&save_name(s)).is_some()) {
            items.push(Item::Load);
        }
        items.extend([Item::Start, Item::Difficulty, Item::Brightness, Item::Volume, Item::Credits, Item::Quit]);
        items
    }

    fn difficulty(&self) -> usize {
        DIFFICULTIES.iter().position(|d| *d == self.stage.settings.difficulty).unwrap_or(2)
    }

    fn set_difficulty(&mut self, e: &mut Engine, step: i32) {
        let total = DIFFICULTIES.len() as i32;
        let next = (self.difficulty() as i32 + step).rem_euclid(total) as usize;
        self.stage.settings.difficulty = DIFFICULTIES[next].to_string();
        e.set_difficulty(DIFFICULTIES[next]);
    }

    /// The title screen with the icons. `fresh` lets it appear slowly.
    pub fn menu(&mut self, e: &mut Engine, fresh: bool) -> Choice {
        let mut back = Canvas::new(self.stage.canvas.w, self.stage.canvas.h);
        if let Some(title) = self.picture_of(e, "title_screen", "art/title.spe") {
            full_picture(&mut back, &title, &self.scene.colors);
        }
        self.stage.controls.release();
        if fresh {
            self.fade(32, true, |on| on.pixels.copy_from_slice(&back.pixels));
        }
        let mut items = self.items(e);
        let mut chosen = items.iter().position(|i| matches!(i, Item::Return | Item::Start)).unwrap_or(0);
        let mut pointer = self.stage.controls.pointer;
        let mut touched = Instant::now();
        loop {
            if self.stage.closed {
                return Choice::Quit;
            }
            self.stage.canvas.pixels.copy_from_slice(&back.pixels);
            let places = self.draw_icons(e, &items, chosen);
            self.draw_arrow();
            self.show();

            let now = self.stage.controls.pointer;
            let under = places.iter().position(|p| p.has(now));
            if now != pointer {
                (pointer, touched) = (now, Instant::now());
                chosen = under.unwrap_or(chosen);
            }
            while let Some(key) = self.press() {
                touched = Instant::now();
                let (accept, step) = match wish(key) {
                    Wish::Move(0, y) => {
                        chosen = (chosen as i32 + y).rem_euclid(items.len() as i32) as usize;
                        (false, 1)
                    }
                    Wish::Move(x, _) => (items[chosen] == Item::Difficulty, x),
                    Wish::Click => {
                        chosen = under.unwrap_or(chosen);
                        (under.is_some(), 1)
                    }
                    Wish::Accept => (true, 1),
                    Wish::Back if e.level.loaded => return Choice::Return,
                    Wish::Back if key != keys::MOUSE_RIGHT => {
                        if self.really_quit(e, &back) {
                            return Choice::Quit;
                        }
                        (false, 1)
                    }
                    Wish::Back | Wish::Other => (false, 1),
                };
                if !accept {
                    continue;
                }
                self.click(e);
                match items[chosen] {
                    Item::Return => return Choice::Return,
                    Item::Start => return Choice::Start,
                    Item::Load => {
                        if let Some(slot) = self.choose_load(e, &back) {
                            return Choice::Load(slot);
                        }
                    }
                    Item::Difficulty => self.set_difficulty(e, step),
                    Item::Brightness => self.brightness(e, &back),
                    Item::Volume => self.volume(e, &back),
                    Item::Credits => {
                        self.fade_out(16);
                        self.credits(e);
                        self.fade(8, true, |on| on.pixels.copy_from_slice(&back.pixels));
                    }
                    Item::Quit => {
                        if self.really_quit(e, &back) {
                            return Choice::Quit;
                        }
                    }
                }
                items = self.items(e);
                chosen = chosen.min(items.len() - 1);
                touched = Instant::now();
            }
            if self.has_demo && touched.elapsed() > IDLE && !e.level.loaded {
                return Choice::Demo;
            }
        }
    }

    /// Draws the icons down the right side of the screen, and the name of the chosen one.
    fn draw_icons(&mut self, e: &mut Engine, items: &[Item], chosen: usize) -> Vec<Area> {
        const NAMES: [&str; 4] = ["ic_easy", "ic_medium", "ic_hard", "ic_extreme"];
        let difficulty = self.difficulty();
        let m = monitor(&self.stage.canvas);
        let mut y = m.h / 2 - 100 * SCALE;
        let mut places = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let (number, name) = match item {
                Item::Return => (7, "ic_return"),
                Item::Load => (1, "ic_load"),
                Item::Start => (0, "ic_start"),
                Item::Difficulty => ([3, 8, 9, 10][difficulty], NAMES[difficulty]),
                Item::Brightness => (4, "ic_gamma"),
                Item::Volume => (5, "ic_volume"),
                Item::Credits => (2, "ic_sell"),
                Item::Quit => (6, "ic_quit"),
            };
            let im = self.icon(e, number, if i == chosen { 1 } else { 2 });
            let place = Area { x: m.x + m.w - (im.w + 1) * SCALE, y, w: im.w * SCALE, h: im.h * SCALE };
            self.stage.canvas.picture(&im, &self.scene.colors, place.x, place.y, SCALE);
            if i == chosen {
                let name = e.global(name).map(|v| e.string_of(v)).unwrap_or_default();
                let x = place.x - e.font.width(&name) * SCALE - 6 * SCALE;
                let color = e.bright_color;
                self.write(e, x, y + (place.h - e.font.h * SCALE) / 2, &name, color);
            }
            places.push(place);
            y += place.h;
        }
        places
    }

    /// Shows a window over the menu, until the player closes it. `each` gets the window's inside, what
    /// the player wants and the mouse, and returns false to close it.
    fn window(
        &mut self,
        e: &mut Engine,
        back: &Canvas,
        size: (i32, i32),
        title: &str,
        mut each: impl FnMut(&mut Shell, &mut Engine, Area, Option<Wish>, (f32, f32)) -> bool,
    ) {
        while !self.stage.closed {
            let wish = self.press().map(wish);
            self.stage.canvas.pixels.copy_from_slice(&back.pixels);
            self.stage.canvas.dim(110);
            let room = self.frame(e, size.0, size.1, title);
            let pointer = self.stage.controls.pointer;
            if !each(self, e, room, wish, pointer) {
                return;
            }
            self.draw_arrow();
            self.show();
        }
    }

    fn text_of(&self, e: &mut Engine, name: &str) -> String {
        e.global(name).map(|v| e.string_of(v)).unwrap_or_default()
    }

    fn really_quit(&mut self, e: &mut Engine, back: &Canvas) -> bool {
        let (title, sure) = (self.text_of(e, "quit_title"), self.text_of(e, "sure?"));
        let answers = [self.text_of(e, "YES"), self.text_of(e, "NO")];
        let (mut chosen, mut quit) = (1, false);
        self.window(e, back, (130, 46), &title, |shell, e, room, wish, at| {
            let bright = e.bright_color;
            shell.write(e, room.x + (room.w - e.font.width(&sure) * SCALE) / 2, room.y + 6 * SCALE, &sure, bright);
            let w = room.w / 2;
            let places = [0, 1].map(|i| Area { x: room.x + i * w, y: room.y + 22 * SCALE, w, h: 18 * SCALE });
            if let Some(i) = places.iter().position(|p| p.has(at)) {
                if !shell.stage.controls.uses_pad {
                    chosen = i;
                }
            }
            for (i, (place, text)) in places.iter().zip(&answers).enumerate() {
                let x = place.x + (place.w - e.font.width(text) * SCALE) / 2;
                let y = place.y + (place.h - e.font.h * SCALE) / 2;
                if i == chosen {
                    let edge = 4 * SCALE;
                    let c = shell.scene.colors[e.medium_color as usize];
                    let wide = e.font.width(text) * SCALE + 2 * edge;
                    shell.stage.canvas.bar(x - edge, y - edge, wide, e.font.h * SCALE + 2 * edge, c, 256);
                }
                shell.write(e, x, y, text, bright);
            }
            match wish {
                Some(Wish::Move(..)) => chosen = 1 - chosen,
                Some(Wish::Accept) => quit = chosen == 0,
                Some(Wish::Click) if places.iter().any(|p| p.has(at)) => quit = chosen == 0,
                Some(Wish::Back) => {}
                _ => return true,
            }
            matches!(wish, Some(Wish::Move(..)))
        });
        quit
    }

    /// Two bars for the music and the effects.
    pub fn volume(&mut self, e: &mut Engine, back: &Canvas) {
        let title = self.text_of(e, "ic_volume");
        let names = [self.text_of(e, "MUSICv"), self.text_of(e, "SFXv")];
        // The original lets its user hear this one.
        let sample = e.register("sfx/ambtech1.wav", "sfx/ambtech1.wav", spe::EXTERN_SFX) as i32;
        let mut chosen = 0;
        self.window(e, back, (180, 50), &title, |shell, e, room, wish, at| {
            let mut set = None;
            for (i, name) in names.iter().enumerate() {
                let row = Area { x: room.x, y: room.y + (4 + 22 * i as i32) * SCALE, w: room.w, h: 20 * SCALE };
                let bar = Area { x: row.x + 48 * SCALE, y: row.y + 4 * SCALE, w: 124 * SCALE, h: 12 * SCALE };
                if row.has(at) && !shell.stage.controls.uses_pad {
                    chosen = i;
                }
                let s = &shell.stage.settings;
                let now = if i == 0 { s.music_volume } else { s.sfx_volume };
                let bright = if i == chosen { e.bright_color } else { e.medium_color };
                shell.write(e, row.x + 4 * SCALE, row.y + (row.h - e.font.h * SCALE) / 2, name, bright);
                let colors = &shell.scene.colors;
                let (on, off) = (colors[bright as usize], colors[e.dark_color as usize]);
                for n in 0..8 {
                    let w = bar.w / 8;
                    let lit = now > n * VOLUME_STEP;
                    let h = bar.h * (n + 3) / 10;
                    shell.stage.canvas.bar(bar.x + n * w, bar.y + bar.h - h, w - SCALE, h, if lit { on } else { off }, 256);
                }
                if wish == Some(Wish::Click) && bar.has(at) {
                    let part = (at.0 as i32 - bar.x) / (bar.w / 8);
                    let wanted = (part + 1) * VOLUME_STEP - 1;
                    set = Some((i, if part == 0 && now <= VOLUME_STEP { 0 } else { wanted }));
                }
            }
            match wish {
                Some(Wish::Move(0, _)) => chosen = 1 - chosen,
                Some(Wish::Move(x, _)) => {
                    let s = &shell.stage.settings;
                    let now = if chosen == 0 { s.music_volume } else { s.sfx_volume };
                    set = Some((chosen, (now + x * VOLUME_STEP).clamp(0, 127)));
                }
                Some(Wish::Back | Wish::Accept) => return false,
                Some(Wish::Click) if !room.has(at) => return false,
                _ => {}
            }
            match set {
                Some((0, volume)) => shell.stage.set_music_volume(volume),
                Some((_, volume)) => {
                    shell.stage.settings.sfx_volume = volume;
                    shell.stage.play(e, sample, 127);
                }
                None => {}
            }
            true
        });
    }

    /// Lets the player pick the darkest gray that they can see, to fit the game to their monitor.
    fn brightness(&mut self, e: &mut Engine, back: &Canvas) {
        let title = self.text_of(e, "ic_gamma");
        let old = self.stage.settings.gray;
        self.stage.tell(Order::Gamma(1.0));
        let mut keep = true;
        self.window(e, back, (GRAYS * 8 + 8, 56), &title, |shell, e, room, wish, at| {
            let text = "Pick the darkest gray you can see";
            let bright = e.bright_color;
            shell.write(e, room.x + (room.w - e.font.width(text) * SCALE) / 2, room.y + 6 * SCALE, text, bright);
            let (x, y, w, h) = (room.x + 4 * SCALE, room.y + 24 * SCALE, 8 * SCALE, 24 * SCALE);
            let mut picked = shell.stage.settings.gray;
            for i in 0..GRAYS {
                let place = Area { x: x + i * w, y, w, h };
                if i == picked {
                    let c = shell.scene.colors[bright as usize];
                    shell.stage.canvas.bar(place.x - SCALE, y - SCALE, w, h + 2 * SCALE, c, 256);
                }
                shell.stage.canvas.bar(place.x, y, w - 2 * SCALE, h, i as u32 * 4 * 0x010101, 256);
                if wish == Some(Wish::Click) && place.has(at) {
                    picked = i;
                }
            }
            match wish {
                Some(Wish::Move(x, 0)) => picked += x,
                Some(Wish::Accept) => return false,
                Some(Wish::Click) if !room.has(at) => return false,
                Some(Wish::Back) => {
                    keep = false;
                    return false;
                }
                _ => {}
            }
            shell.stage.settings.gray = picked.clamp(1, GRAYS - 1);
            true
        });
        if !keep {
            self.stage.settings.gray = old;
        }
        self.stage.tell(Order::Gamma(gamma(self.stage.settings.gray)));
    }

    // ---- saved games ---------------------------------------------------------------------------

    fn choose_load(&mut self, e: &mut Engine, back: &Canvas) -> Option<i32> {
        let saves: Vec<(i32, Image)> = (1..=SLOTS).filter_map(|s| Some((s, thumbnail(e, s)?))).collect();
        let title = self.text_of(e, "LOAD");
        self.choose_slot(e, back, &title, &saves, e.last_slot)
    }

    /// Lets the player choose where to save, with the level in the background.
    pub fn choose_save(&mut self, e: &mut Engine) -> i32 {
        let none = self.text_of(e, "no_saved");
        let saves: Vec<(i32, Image)> = (1..=SLOTS)
            .map(|s| {
                let empty = || {
                    let mut im = Image::new(160, 100);
                    let full = im.full();
                    e.font.draw(&mut im, full, 4, 4, &none, Some(e.medium_color));
                    im
                };
                (s, thumbnail(e, s).unwrap_or_else(empty))
            })
            .collect();
        e.thumbnail = Some(self.save_picture(e));
        let title = self.text_of(e, "SAVE");
        let mut back = Canvas::new(self.stage.canvas.w, self.stage.canvas.h);
        self.scene.level(e, &mut back, 1.0);
        self.stage.controls.release();
        let slot = self.choose_slot(e, &back, &title, &saves, e.last_slot.max(1));
        self.stage.controls.release();
        e.last_slot = slot.unwrap_or(e.last_slot);
        slot.unwrap_or(0)
    }

    /// What a saved game looks like in the list: the screen, the level's name and the time.
    fn save_picture(&mut self, e: &mut Engine) -> Image {
        let screen = self.scene.thumbnail(e);
        let mut im = Image::new(screen.w, screen.h + 2 * e.font.h);
        let full = im.full();
        screen.copy_to(&mut im, full, 0, 0);
        let name = e.level.first_name.clone();
        let time = chrono::Local::now().format("%T %A %B %d").to_string();
        for (i, text) in [name, time].iter().enumerate() {
            let x = (im.w - e.font.width(text)) / 2;
            e.font.draw(&mut im, full, x.max(0), screen.h + i as i32 * e.font.h, text, None);
        }
        im
    }

    /// The numbers of the saved games, and a picture of the chosen one.
    fn choose_slot(
        &mut self,
        e: &mut Engine,
        back: &Canvas,
        title: &str,
        saves: &[(i32, Image)],
        first: i32,
    ) -> Option<i32> {
        const ROWS: i32 = 5;
        if saves.is_empty() {
            return None;
        }
        let total = saves.len() as i32;
        let mut chosen = saves.iter().position(|s| s.0 == first).unwrap_or(0) as i32;
        let mut pointer = self.stage.controls.pointer;
        let mut slot = None;
        let tallest = saves.iter().map(|s| s.1.h).max().unwrap_or(0);
        self.window(e, back, (3 * 30 + 5 + 160, tallest.max(ROWS * 25)), title, |shell, e, room, wish, at| {
            let mut under = None;
            for (i, (number, _)) in saves.iter().enumerate() {
                let i = i as i32;
                let place =
                    Area { x: room.x + i / ROWS * 30 * SCALE, y: room.y + i % ROWS * 25 * SCALE, w: 30 * SCALE, h: 25 * SCALE };
                if place.has(at) {
                    under = Some(i);
                }
                let state = (number - 1) * 3 + if i == chosen { 2 } else { 1 };
                let im = shell.image(e, "art/icons.spe", &format!("nums{state:04}.pcx"));
                shell.stage.canvas.picture(&im, &shell.scene.colors, place.x, place.y, SCALE);
            }
            if at != pointer {
                pointer = at;
                chosen = under.unwrap_or(chosen);
            }
            let (_, im) = &saves[chosen as usize];
            shell.stage.canvas.solid(im, &shell.scene.colors, room.x + 95 * SCALE, room.y, SCALE);
            match wish {
                Some(Wish::Move(x, y)) => {
                    let next = chosen + x * ROWS + y;
                    if (0..total).contains(&next) {
                        chosen = next;
                    }
                }
                Some(Wish::Click) if under.is_some() => slot = Some(saves[chosen as usize].0),
                Some(Wish::Accept) => slot = Some(saves[chosen as usize].0),
                Some(Wish::Back) => return false,
                _ => {}
            }
            slot.is_none()
        });
        if slot.is_some() {
            self.click(e);
        }
        slot
    }
}
