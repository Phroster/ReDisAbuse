//! The screens that tell the story: the logo, the beginning, the end of a level and the end of the
//! game. Follows `do_title` in `game.cpp`, `endgame.cpp` and `show_stats` in `ant.cpp`.

use std::time::{Duration, Instant};

use crate::canvas::{colors, Canvas};
use crate::engine::Engine;
use crate::image::{Image, Palette};
use crate::modern::{Melt, Report};
use crate::shell::{full_picture, lines, monitor, story, Shell};
use crate::spe;
use crate::stage::SCALE;

/// The text at the start moves by one of the original's 200 lines in this many seconds.
const START_SPEED: f32 = 0.12;
/// The one at the end is slower.
const END_SPEED: f32 = 0.18;

/// How long the report runs down the screen when the next level starts.
const REPORT_MELT: f32 = 1.17;

/// How many letters of a story fit next to each other, with a small margin.
fn letters(e: &Engine, margin: i32) -> usize {
    ((320 - 2 * margin) / e.font.w.max(1)) as usize
}

impl Shell {
    /// The logo, the beginning of the story and the title. Any key ends each of them.
    pub fn title(&mut self, e: &mut Engine) {
        self.stage.play_song(&e.files, "music/intro.hmi");
        let Some(logo) = self.picture_of(e, "logo", "art/title.spe") else { return };
        let sound = e.global_number("LOGO_SND", -1);
        self.stage.play(e, sound, 127);
        let colors = self.scene.colors;
        let draw = |on: &mut Canvas| full_picture(on, &logo, &colors);
        let _ = self.fade(32, true, draw)
            && self.wait(Some(Duration::from_millis(400)), |on, _| draw(on)).is_none()
            && self.fade(32, false, draw);
        if !self.stage.closed {
            self.beginning(e);
        }
    }

    /// The story, in front of a smoking city with its own colours.
    fn beginning(&mut self, e: &mut Engine) {
        let Some(art) = e.assets.spe(&e.files, "art/smoke.spe") else { return };
        let Some(palette) = art.find_kind(spe::PALETTE).map(|p| Palette::read(&mut art.open(p))) else { return };
        // This one was made for half the range.
        let colors = colors(&Palette(palette.0.map(|c| c.map(|c| c << 1))));
        let picture = |name: &str| art.item(name).map(|mut b| Image::read(&mut b));
        let Some(back) = picture("gray_pict") else { return };
        let smoke: Vec<Image> = (1..=5)
            .filter_map(|i| {
                let mut all = back.clone();
                let full = all.full();
                picture(&format!("smoke{i:04}.pcx"))?.copy_to(&mut all, full, 24, 5);
                Some(all)
            })
            .collect();
        if smoke.is_empty() {
            return;
        }
        let text = e.global("plot_start").map(|v| e.string_of(v)).unwrap_or_default();
        let lines = lines(&text, letters(e, 15));
        let sound = e.global_number("SPACE_SND", -1);

        // The pictures change much more often than they need to be stretched.
        let mut frames: Vec<Canvas> = Vec::new();
        for im in &smoke {
            let mut frame = Canvas::new(self.stage.canvas.w, self.stage.canvas.h);
            full_picture(&mut frame, im, &colors);
            frames.push(frame);
        }
        if !self.fade(16, true, |on| on.pixels.copy_from_slice(&frames[0].pixels)) {
            return;
        }
        let start = Instant::now();
        let mut last_step = None;
        let height = self.stage.canvas.h / SCALE;
        let end = height + lines.len() as i32 * (e.font.h + 2);
        loop {
            let step = start.elapsed().as_secs_f32() / START_SPEED;
            let moved = step * height as f32 / 200.0;
            if self.stage.closed || moved as i32 > end {
                break;
            }
            let whole = step as usize;
            if whole.is_multiple_of(5) && last_step != Some(whole) {
                self.stage.play(e, sound, 90);
            }
            last_step = Some(whole);
            let on = &mut self.stage.canvas;
            on.pixels.copy_from_slice(&frames[whole % frames.len()].pixels);
            story(on, &e.font, &lines, height as f32 + 5.0 - moved);
            self.show();
            if self.press().is_some() {
                break;
            }
        }
        if !self.stage.closed {
            self.fade_out(16);
        }
    }

    /// The end of the last level.
    pub fn ending(&mut self, e: &mut Engine) {
        self.fade_out(16);
        let picture = self.image(e, "art/endgame.spe", "end.pcx");
        let colors = self.scene.colors;
        let mut back = Canvas::new(self.stage.canvas.w, self.stage.canvas.h);
        full_picture(&mut back, &picture, &colors);
        let draw = |on: &mut Canvas| on.pixels.copy_from_slice(&back.pixels);
        self.fade(32, true, draw);
        let text = e.global("plot_end").map(|v| e.string_of(v)).unwrap_or_default();
        let lines = lines(&text, letters(e, 10));
        let font = e.font.clone();
        let height = (self.stage.canvas.h / SCALE) as f32;
        self.wait(None, |on, time| {
            draw(on);
            story(on, &font, &lines, height + 5.0 - time / END_SPEED * height / 200.0);
        });
        if !self.stage.closed {
            self.fade_out(16);
            self.credits(e);
        }
    }

    /// The people who made Abuse.
    pub fn credits(&mut self, e: &mut Engine) {
        let picture = match self.picture_of(e, "sell_screens", "art/help.spe") {
            Some(im) if im.w > 1 => im,
            _ => self.image(e, "art/endgame.spe", "credit"),
        };
        let colors = self.scene.colors;
        let draw = |on: &mut Canvas| full_picture(on, &picture, &colors);
        self.fade(16, true, draw);
        self.wait(None, |on, _| draw(on));
        if !self.stage.closed {
            self.fade_out(16);
        }
    }

    /// The page that shows the keys. Each key goes to the next page, if there is one.
    pub fn help(&mut self, e: &mut Engine) {
        let Some(list) = e.global("help_screens").filter(|v| v.truthy()) else { return };
        let file = e.lisp.car(list);
        let file = e.string_of(file);
        let mut pages = e.lisp.cdr(list);
        while pages.truthy() && !self.stage.closed {
            let name = e.lisp.car(pages);
            let name = e.string_of(name);
            let page = self.image(e, &file, &name);
            let colors = self.scene.colors;
            self.wait(None, |on, _| full_picture(on, &page, &colors));
            pages = e.lisp.cdr(pages);
        }
        self.new_keys(e);
    }

    /// The keys that the original did not have.
    fn new_keys(&mut self, e: &Engine) {
        const KEYS: [(&str, &str); 9] = [
            ("F2", "scan lines on or off"),
            ("F3", "new graphics or those of 1996"),
            ("F11", "full screen or window"),
            ("W A S D", "move, like the arrows"),
            ("E, Shift", "special power, like the right mouse button"),
            ("Wheel, 1 - 7", "weapons"),
            ("P", "pause"),
            ("V", "volume"),
            ("Gamepad", "left stick moves, right stick aims, triggers fire"),
        ];
        let font = e.font.clone();
        let colors = self.scene.colors;
        let [bright, medium] = [e.bright_color, e.medium_color].map(|c| colors[c as usize]);
        self.wait(None, |on, _| {
            on.clear(0);
            let m = monitor(on);
            let row = (font.h + 6) * SCALE;
            let top = (m.h - row * KEYS.len() as i32) / 2;
            for (i, (key, what)) in KEYS.into_iter().enumerate() {
                let y = top + row * i as i32;
                on.text(&font, m.x + 12 * SCALE, y, key, bright, SCALE, 256);
                on.text(&font, m.x + 92 * SCALE, y, what, medium, SCALE, 256);
            }
        });
    }

    /// The game as it is after its last step.
    fn last_picture(&mut self, e: &mut Engine) -> Canvas {
        let mut on = Canvas::new(self.stage.canvas.w, self.stage.canvas.h);
        self.scene.level(e, &mut on, 1.0);
        self.scene.overlay(e, &mut on);
        on
    }

    /// Counts what the player has done, over the last picture of the level.
    fn new_level_report(&mut self, e: &mut Engine, report: &Report) {
        let last = self.last_picture(e);
        // Nothing that the player has pressed for the game counts here.
        self.stage.controls.release();
        let start = Instant::now();
        let mut skipped = 0;
        loop {
            let age = (start.elapsed().as_secs_f32() * 60.0) as i64 + skipped;
            let on = &mut self.stage.canvas;
            report.draw(on, &last, age);
            if age >= report.end() || self.stage.closed {
                self.melt = Some(Melt::new(self.stage.canvas.clone(), REPORT_MELT));
                return;
            }
            self.show();
            if self.press().is_some() {
                // The first key ends the counting, and the next one the report.
                skipped += if age < report.counted() { report.counted() } else { report.end() } - age;
            }
        }
    }

    /// What the player sees between two levels.
    pub fn level_report(&mut self, e: &mut Engine) {
        if !self.scene.plain {
            if let Some(report) = Report::new(e) {
                self.new_level_report(e, &report);
                return;
            }
        }
        self.fade_out(8);
        let picture = self.image(e, "art/frame.spe", "end_level_screen");
        let name = e.level.first_name.trim_end_matches(".spe").to_string();
        let digits: String = name.chars().skip(name.chars().count().saturating_sub(2)).collect();
        let number = digits.parse::<u32>().map_or(name, |n| n.to_string());
        let done = e.global("lev_complete").map(|v| e.string_of(v)).unwrap_or_default();
        let message = format!("{done} : {number}");
        let colors = self.scene.colors;
        let [bright, medium, dark] = [e.bright_color, e.medium_color, e.dark_color].map(|c| colors[c as usize]);
        let font = e.font.clone();
        let draw = |on: &mut Canvas, time: f32| {
            on.clear(0);
            let m = monitor(on);
            let w = picture.w * m.w / 320;
            on.stretched(&picture, &colors, m.x, m.y, w, picture.h * m.h / 200);
            if time < 0.0 {
                return;
            }
            let (tw, th) = (font.width(&message) * SCALE, font.h * SCALE);
            let (x, y) = (m.x + w + (m.w - w - tw) / 2, (m.h - th) / 2);
            for (edge, color) in [(10, bright), (9, medium)] {
                let edge = edge * SCALE;
                on.bar(x - edge, y - edge, tw + 2 * edge, th + 2 * edge, color, 256);
            }
            on.text(&font, x + SCALE, y + SCALE, &message, dark, SCALE, 256);
            on.text(&font, x, y, &message, bright, SCALE, 256);
        };
        if self.fade(16, true, |on| draw(on, -1.0)) {
            // The original only waits half a second, but its levels took much longer to load.
            self.wait(Some(Duration::from_millis(2500)), draw);
        }
    }
}
