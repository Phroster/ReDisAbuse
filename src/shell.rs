//! The game around the levels: what the screens of the original have in common.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::canvas::{Canvas, Colors};
use crate::engine::{Engine, Front};
use crate::image::{Font, Image};
use crate::keys;
use crate::modern::Melt;
use crate::scene::Scene;
use crate::spe;
use crate::stage::{Stage, SCALE};

/// The time of one step when the screen gets brighter or darker.
const FADE_STEP: Duration = Duration::from_millis(25);

pub struct Shell {
    pub stage: Stage,
    pub scene: Scene,
    /// What is left of the last level on the screen.
    pub melt: Option<Melt>,
    /// Is there a recording to show when nobody touches the menu?
    pub has_demo: bool,
}

/// The engine reaches the shell through this while a script waits for an answer.
pub type SharedShell = Rc<RefCell<Shell>>;

impl Front for SharedShell {
    fn choose_slot(&mut self, engine: &mut Engine) -> i32 {
        self.borrow_mut().choose_save(engine)
    }

    fn show_stats(&mut self, engine: &mut Engine) {
        self.borrow_mut().level_report(engine);
    }
}

/// A rectangle on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn has(&self, at: (f32, f32)) -> bool {
        let (x, y) = (at.0 as i32 - self.x, at.1 as i32 - self.y);
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }
}

/// The part of the canvas with the shape of a monitor of the time.
pub fn monitor(on: &Canvas) -> Area {
    let w = on.h * 4 / 3;
    Area { x: (on.w - w) / 2, y: 0, w, h: on.h }
}

/// Draws a picture for the original's whole screen of 320 by 200.
pub fn full_picture(on: &mut Canvas, im: &Image, colors: &Colors) {
    let m = monitor(on);
    on.clear(0);
    if im.h >= 200 {
        on.stretched(im, colors, m.x, m.y, m.w, m.h);
    } else {
        // Smaller ones sit in the middle.
        let (w, h) = (im.w * m.w / 320, im.h * m.h / 200);
        on.stretched(im, colors, m.x + (m.w - w) / 2, (m.h - h) / 2, w, h);
    }
}

/// Breaks a text into lines. A `\n` in the scripts' own writing starts a new paragraph.
pub fn lines(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, paragraph) in text.split("\\n").enumerate() {
        if i > 0 {
            lines.push(String::new());
        }
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty() && line.len() + 1 + word.len() > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line += word;
        }
        lines.push(line);
    }
    lines
}

/// Draws the lines of a story that moves up the screen. They fade at the top and the bottom.
/// `y` is the place of the first line in pixels of the original's art.
pub fn story(on: &mut Canvas, font: &Font, lines: &[String], y: f32) {
    const EDGE: f32 = 32.0;
    let m = monitor(on);
    let height = (m.h / SCALE) as f32;
    let widest = lines.iter().map(|l| font.width(l)).max().unwrap_or(0) * SCALE;
    let x = m.x + (m.w - widest) / 2;
    for (i, line) in lines.iter().enumerate() {
        let top = y + (i as i32 * (font.h + 2)) as f32;
        let room = top.min(height - top - font.h as f32);
        if room <= 0.0 {
            continue;
        }
        let light = ((room / EDGE).min(1.0) * 256.0) as u32;
        let y = (top * SCALE as f32) as i32;
        on.text(font, x + SCALE, y + SCALE, line, 0, SCALE, light);
        on.text(font, x, y, line, 0xffffff, SCALE, light);
    }
}

impl Shell {
    /// Waits until the window has taken the canvas, and finds out what the player has done.
    pub fn show(&mut self) {
        self.stage.show();
        self.stage.listen();
    }

    /// The next key, mouse button or button of the gamepad, if the player has pressed one.
    pub fn press(&mut self) -> Option<i32> {
        self.stage.controls.next_press()
    }

    /// Makes the screen brighter or darker. Returns false when the player did not want to wait.
    pub fn fade(&mut self, steps: u32, brighter: bool, mut draw: impl FnMut(&mut Canvas)) -> bool {
        let start = Instant::now();
        loop {
            let part = (start.elapsed().as_secs_f32() / (FADE_STEP * steps).as_secs_f32()).min(1.0);
            draw(&mut self.stage.canvas);
            self.stage.canvas.dim(((if brighter { part } else { 1.0 - part }) * 256.0) as u32);
            self.show();
            if self.stage.closed || self.press().is_some() {
                return false;
            }
            if part >= 1.0 {
                return true;
            }
        }
    }

    /// Lets what is on the screen get darker.
    pub fn fade_out(&mut self, steps: u32) -> bool {
        let last = self.stage.canvas.clone();
        self.fade(steps, false, |on| on.pixels.copy_from_slice(&last.pixels))
    }

    /// Keeps on drawing until a key goes down or the time is over. Returns the key.
    pub fn wait(&mut self, limit: Option<Duration>, mut draw: impl FnMut(&mut Canvas, f32)) -> Option<i32> {
        let start = Instant::now();
        loop {
            let time = start.elapsed();
            if self.stage.closed || limit.is_some_and(|l| time >= l) {
                return None;
            }
            draw(&mut self.stage.canvas, time.as_secs_f32());
            self.show();
            if let Some(key) = self.press() {
                return Some(key);
            }
        }
    }

    /// A picture that a script has named.
    pub fn picture_of(&self, e: &mut Engine, variable: &str, file: &str) -> Option<Rc<Image>> {
        let item = e.global(variable).filter(|v| v.truthy())?;
        let id = e.register_object(file, item, spe::IMAGE);
        Some(e.assets.image(&e.files, id))
    }

    pub fn image(&self, e: &mut Engine, file: &str, name: &str) -> Rc<Image> {
        let id = e.register(file, name, spe::IMAGE);
        e.assets.image(&e.files, id)
    }

    /// Draws a window the way the original's look, with its title. Returns the room inside.
    pub fn frame(&mut self, e: &Engine, w: i32, h: i32, title: &str) -> Area {
        let colors = &self.scene.colors;
        let [bright, medium, dark] = [e.bright_color, e.medium_color, e.dark_color].map(|c| colors[c as usize]);
        let on = &mut self.stage.canvas;
        let bar = (e.font.h + 5) * SCALE;
        let (w, h) = (w * SCALE, h * SCALE);
        let (x, y) = ((on.w - w) / 2, (on.h - h + bar) / 2);
        let edge = 3 * SCALE;
        on.bar(x - edge, y - edge - bar, w + 2 * edge, h + 2 * edge + bar, 0, 256);
        on.bar(x - edge + SCALE, y - edge - bar + SCALE, w + 2 * edge - 2 * SCALE, h + 2 * edge + bar - 2 * SCALE, medium, 256);
        on.bar(x - edge + SCALE, y - edge - bar + SCALE, w + 2 * edge - 2 * SCALE, SCALE, bright, 256);
        on.bar(x - edge + SCALE, y - edge - bar + SCALE, SCALE, h + 2 * edge + bar - 2 * SCALE, bright, 256);
        on.bar(x - edge + SCALE, y + h + edge - 2 * SCALE, w + 2 * edge - 2 * SCALE, SCALE, dark, 256);
        on.bar(x + w + edge - 2 * SCALE, y - edge - bar + SCALE, SCALE, h + 2 * edge + bar - 2 * SCALE, dark, 256);
        on.bar(x, y, w, h, 0, 256);
        on.text(&e.font, x + SCALE, y - bar + SCALE, title, dark, SCALE, 256);
        on.text(&e.font, x, y - bar, title, bright, SCALE, 256);
        Area { x, y, w, h }
    }

    /// A text with a shadow.
    pub fn write(&mut self, e: &Engine, x: i32, y: i32, text: &str, color: u8) {
        let color = self.scene.colors[color as usize];
        let on = &mut self.stage.canvas;
        on.text(&e.font, x + SCALE, y + SCALE, text, 0, SCALE, 256);
        on.text(&e.font, x, y, text, color, SCALE, 256);
    }

    /// Draws the mouse, if the player uses it.
    pub fn draw_arrow(&mut self) {
        if !self.stage.controls.uses_pad {
            self.scene.hud.arrow(&mut self.stage.canvas, &self.scene.colors, self.stage.controls.pointer);
        }
    }

    /// The sound of a button.
    pub fn click(&mut self, e: &Engine) {
        self.stage.play(e, e.s.button_press_snd, 127);
    }
}

/// What a key means in a menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Move(i32, i32),
    /// The mouse was pressed, so only what is under it counts.
    Click,
    Accept,
    Back,
    Other,
}

pub fn wish(key: i32) -> Wish {
    const W: i32 = 'w' as i32;
    const A: i32 = 'a' as i32;
    const S: i32 = 's' as i32;
    const D: i32 = 'd' as i32;
    match key {
        keys::UP | keys::PAD_UP | W => Wish::Move(0, -1),
        keys::DOWN | keys::TAB | keys::PAD_DOWN | S => Wish::Move(0, 1),
        keys::LEFT | keys::PAD_LEFT | A => Wish::Move(-1, 0),
        keys::RIGHT | keys::PAD_RIGHT | D => Wish::Move(1, 0),
        keys::MOUSE_LEFT => Wish::Click,
        keys::ENTER | keys::SPACE | keys::PAD_SOUTH | keys::PAD_START => Wish::Accept,
        keys::ESC | keys::MOUSE_RIGHT | keys::PAD_EAST | keys::PAD_SELECT => Wish::Back,
        _ => Wish::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_break_between_words() {
        assert_eq!(lines("one two three", 8), ["one two", "three"]);
        assert_eq!(lines("one\\n two", 8), ["one", "", "two"]);
        assert_eq!(lines("", 8), [""]);
    }
}
