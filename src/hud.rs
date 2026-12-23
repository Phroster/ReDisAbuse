//! What lies over the level: the status bar, messages, icons and the gun sight.
//! Follows `statbar.cpp` and the end of `draw_map`.

use std::rc::Rc;

use crate::assets::AssetId;
use crate::canvas::{Canvas, Colors};
use crate::draw::Shape;
use crate::engine::Engine;
use crate::image::Image;
use crate::spe;
use crate::stage::SCALE;

/// The original's whole screen.
const SCREEN_W: i32 = 320;
const SCREEN_H: i32 = 200;

/// The weapons of which the status bar has pictures.
const WEAPONS: i32 = 8;

pub struct Hud {
    bar: Rc<Image>,
    number_pad: Rc<Image>,
    /// The weapon in the player's hands.
    pub bright: Vec<Rc<Image>>,
    dark: Vec<Rc<Image>>,
    /// Ten large digits for the health, ten for the ammunition and ten brighter ones.
    pub digits: Vec<Rc<Image>>,
    sight: Rc<Image>,
    arrow: Rc<Image>,
    pause: Rc<Image>,
}

/// The original's screen is black behind the round ends of the status bar. Here the level shows there.
fn without_corners(bar: &Image) -> Image {
    let mut bar = bar.clone();
    let (w, h) = (bar.w, bar.h);
    let mut open: Vec<(i32, i32)> = (0..h).flat_map(|y| [(0, y), (w - 1, y)]).collect();
    let black = bar.get(0, 0);
    while let Some((x, y)) = open.pop() {
        if x >= 0 && y >= 0 && x < w && y < h && black != 0 && bar.get(x, y) == black {
            bar.set(x, y, 0);
            open.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }
    bar
}

impl Hud {
    pub fn new(e: &mut Engine) -> Hud {
        let name = |e: &mut Engine, variable: &str, usual: &str| match e.global(variable) {
            Some(v) => e.string_of(v),
            None => usual.to_string(),
        };
        let bar = name(e, "sbar_file", "art/statbar.spe");
        let frame = name(e, "frame_file", "art/frame.spe");
        let mut load = |file: &str, item: &str| {
            let id = e.register(file, item, spe::IMAGE);
            e.assets.image(&e.files, id)
        };
        Hud {
            bar: Rc::new(without_corners(&load(&bar, "sbar"))),
            number_pad: load(&bar, "sbar_numpad"),
            bright: (1..=WEAPONS).map(|i| load(&bar, &format!("bweap{i:04}.pcx"))).collect(),
            dark: (1..=WEAPONS).map(|i| load(&bar, &format!("dweap{i:04}.pcx"))).collect(),
            digits: (0..30).map(|i| load(&bar, &format!("bnum{i:02}"))).collect(),
            sight: load("art/dev.spe", "c_target"),
            arrow: load("art/dev.spe", "c_normal"),
            pause: load(&frame, "pause_image"),
        }
    }

    fn number(&self, on: &mut Canvas, colors: &Colors, x: i32, y: i32, number: i32, set: usize) {
        let number = number.clamp(0, 999) as usize;
        for (i, digit) in [number / 100, number / 10 % 10, number % 10].into_iter().enumerate() {
            let im = &self.digits[set * 10 + digit];
            on.solid(im, colors, x + i as i32 * im.w * SCALE, y, SCALE);
        }
    }

    /// The health and the weapons, at the bottom of the screen.
    pub fn status(&self, e: &Engine, on: &mut Canvas, colors: &Colors) {
        let Some(v) = e.players.first().filter(|_| !e.weapon_types.is_empty()) else { return };
        let (left, top) = ((on.w - self.bar.w * SCALE) / 2, on.h - self.bar.h * SCALE);
        on.picture(&self.bar, colors, left, top, SCALE);
        if let Some(focus) = v.focus {
            self.number(on, colors, left + 17 * SCALE, top + 11 * SCALE, e.objs[focus].hp as i32, 0);
        }
        for i in 0..WEAPONS.min(e.weapon_types.len() as i32) {
            if !v.has_weapon(i) {
                continue;
            }
            let (x, now) = (left + (40 + 34 * i) * SCALE, v.current_weapon == i);
            on.picture(&(if now { &self.bright } else { &self.dark })[i as usize], colors, x, top, SCALE);
            on.picture(&self.number_pad, colors, x - 2 * SCALE, top + 21 * SCALE, SCALE);
            self.number(on, colors, x + 12 * SCALE, top + 25 * SCALE, v.weapon_total(i), if now { 2 } else { 1 });
        }
    }

    /// What objects draw at a fixed place on the screen, such as the sign of a special power.
    pub fn icons(&self, e: &Engine, on: &mut Canvas, colors: &Colors) {
        // Things keep their distance from the nearest edge, as this screen is larger.
        let (w, h) = (on.w / SCALE, on.h / SCALE);
        let x_of = |x: i32| if x < SCREEN_W / 2 { x } else { x + w - SCREEN_W };
        let y_of = |y: i32| if y < SCREEN_H / 2 { y } else { y + h - SCREEN_H };
        for d in &e.draws {
            match &d.shape {
                Shape::Picture { image, x, y } => {
                    let im = e.assets.image(&e.files, *image);
                    on.picture(&im, colors, x_of(*x) * SCALE, y_of(*y) * SCALE, SCALE);
                }
                Shape::Bar { x1, y1, x2, y2, color, filled } => {
                    let (x, y) = (x_of(*x1) * SCALE, y_of(*y1) * SCALE);
                    let (w, h) = ((x2 - x1 + 1) * SCALE, (y2 - y1 + 1) * SCALE);
                    let c = colors[*color as usize];
                    if *filled {
                        on.bar(x, y, w, h, c, 256);
                    } else {
                        on.bar(x, y, w, SCALE, c, 256);
                        on.bar(x, y + h - SCALE, w, SCALE, c, 256);
                        on.bar(x, y, SCALE, h, c, 256);
                        on.bar(x + w - SCALE, y, SCALE, h, c, 256);
                    }
                }
                Shape::Text { x, y, text, color } => {
                    let c = colors[color.unwrap_or(e.bright_color) as usize];
                    on.text(&e.font, x_of(*x) * SCALE, y_of(*y) * SCALE, text, c, SCALE, 256);
                }
                _ => {}
            }
        }
    }

    /// A message from the level, which fades after a while.
    pub fn help(&self, e: &Engine, on: &mut Canvas, colors: &Colors) {
        if e.help_frames < 0 || e.help_text.is_empty() {
            return;
        }
        let color = colors[(if e.help_frames < 10 { 2 } else { 2 + e.help_frames - 10 }).clamp(0, 255) as usize];
        let h = (e.font.h + 10) * SCALE;
        let w = on.w;
        on.bar(0, 0, w, h, 0, 110);
        on.bar(0, 0, w, SCALE, color, 256);
        on.bar(0, h, w, SCALE, color, 256);
        on.text(&e.font, 5 * SCALE, 5 * SCALE, &e.help_text, color, SCALE, 256);
    }

    /// Marks where the player aims.
    pub fn sight(&self, e: &Engine, on: &mut Canvas, colors: &Colors, at: (f32, f32)) {
        let (im, dx, dy) = match e.cursor {
            Some((id, dx, dy)) => (e.assets.image(&e.files, id as AssetId), dx, dy),
            None => (self.sight.clone(), 8, 8),
        };
        on.picture(&im, colors, at.0 as i32 - dx * SCALE, at.1 as i32 - dy * SCALE, SCALE);
    }

    /// The mouse in the menus.
    pub fn arrow(&self, on: &mut Canvas, colors: &Colors, at: (f32, f32)) {
        on.picture(&self.arrow, colors, at.0 as i32 - SCALE, at.1 as i32 - SCALE, SCALE);
    }

    pub fn pause(&self, on: &mut Canvas, colors: &Colors) {
        let x = (on.w - self.pause.w * SCALE) / 2;
        on.picture(&self.pause, colors, x, 12 * SCALE, SCALE);
    }
}
