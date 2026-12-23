//! Draws the game's current state onto the canvas, at any moment between two of its steps.

use crate::canvas::{colors, Canvas, Colors};
use crate::classic::Classic;
use crate::engine::Engine;
use crate::eye::{Eye, Motion};
use crate::hud::Hud;
use crate::image::Image;
use crate::modern::Modern;
use crate::stage::{SCALE, WIDE};

pub struct Scene {
    pub hud: Hud,
    pub colors: Colors,
    motion: Motion,
    classic: Classic,
    modern: Modern,
    /// Shows the game as it looked in 1996.
    pub plain: bool,
    /// What the canvas showed last.
    pub eye: Eye,
}

impl Scene {
    pub fn new(e: &mut Engine) -> Scene {
        let hud = Hud::new(e);
        Scene {
            modern: Modern::new(e, &hud),
            hud,
            colors: colors(e.palette()),
            motion: Motion::default(),
            classic: Classic::default(),
            plain: false,
            eye: Eye::default(),
        }
    }

    /// Call this after loading a level.
    pub fn enter(&mut self, e: &mut Engine) {
        e.collect_draws();
        self.motion.reset(e);
        self.modern.enter(e, &self.motion);
    }

    /// Call this after each step of the game.
    pub fn step(&mut self, e: &mut Engine) {
        e.collect_draws();
        self.motion.step(e);
        let (w, h) = if self.eye.w > 0 { (self.eye.w, self.eye.h) } else { WIDE };
        self.modern.step(e, &Eye::new(e, &self.motion, w, h, 1.0), &self.motion);
    }

    /// Whether the next step should take twice as long.
    pub fn slow(&self) -> bool {
        !self.plain && self.modern.slow()
    }

    /// The palette, with the flash that the player sees when something hurts.
    fn shown_colors(&self, e: &Engine) -> Colors {
        let tint = e.palette_tint;
        if tint == [0; 3] {
            return self.colors;
        }
        self.colors.map(|c| {
            let part = |shift: u32, add: i32| (((c >> shift & 255) as i32 + add).clamp(0, 255) as u32) << shift;
            part(16, tint[0]) | part(8, tint[1]) | part(0, tint[2])
        })
    }

    /// Draws the level. `part` is how far the time is between the last two steps, from 0 to 1.
    pub fn level(&mut self, e: &mut Engine, on: &mut Canvas, part: f32) {
        self.eye = Eye::new(e, &self.motion, on.w / SCALE, on.h / SCALE, part);
        if self.plain {
            self.classic.draw(e, &self.eye, &self.motion);
            let colors = self.shown_colors(e);
            on.solid(&self.classic.screen, &colors, 0, 0, SCALE);
        } else {
            self.modern.draw(e, &self.eye, &self.motion, on);
        }
        // Only one picture shows a colour that a script has asked for.
        if let Some(v) = e.players.first_mut() {
            v.draw_solid = -1;
        }
    }

    /// Draws what lies over the level.
    pub fn overlay(&self, e: &Engine, on: &mut Canvas) {
        if self.plain {
            self.hud.icons(e, on, &self.colors);
            self.hud.help(e, on, &self.colors);
            self.hud.status(e, on, &self.colors);
        } else {
            self.hud.icons(e, on, self.modern.colors());
            self.modern.overlay(e, on);
        }
    }

    pub fn sight(&self, e: &Engine, on: &mut Canvas, at: (f32, f32)) {
        // A script can have its own.
        if self.plain || e.cursor.is_some() {
            self.hud.sight(e, on, &self.colors, at);
        } else {
            self.modern.sight(on, at);
        }
    }

    pub fn pause(&self, on: &mut Canvas) {
        if self.plain {
            self.hud.pause(on, &self.colors);
        } else {
            self.modern.pause(on);
        }
    }

    /// The level the way the original's screen would show it, in half its size: the picture for a saved game.
    pub fn thumbnail(&mut self, e: &mut Engine) -> Image {
        let eye = Eye::new(e, &self.motion, 320, 200, 1.0);
        let mut small = Classic::default();
        small.draw(e, &eye, &self.motion);
        small.screen.scaled(160, 100)
    }

    /// Where a place on the canvas is in the level.
    pub fn to_level(&self, at: (f32, f32)) -> (i32, i32) {
        ((self.eye.x + at.0 / SCALE as f32) as i32, (self.eye.y + at.1 / SCALE as f32) as i32)
    }

    pub fn to_canvas(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.eye.x) * SCALE as f32, (y - self.eye.y) * SCALE as f32)
    }
}
