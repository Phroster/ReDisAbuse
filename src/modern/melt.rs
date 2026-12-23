//! Lets an old picture run down the screen in narrow strips, with a new one behind it. Follows
//! `ColumnMelt.cs` of DTC.Core by Dean Edis, whose note stands in `paint.rs`.

use std::time::Instant;

use super::paint::Dice;
use crate::canvas::Canvas;

/// The strips start up to this many steps after each other, and then take the rest.
const DELAY: i32 = 22;
const STEPS: i32 = DELAY + 48;
const STRIP: usize = 4;

pub struct Melt {
    old: Canvas,
    delays: Vec<i32>,
    start: Option<Instant>,
    seconds: f32,
}

impl Melt {
    pub fn new(old: Canvas, seconds: f32) -> Melt {
        let mut dice = Dice(1993);
        let mut delay = 10;
        let strips = (old.w as usize).div_ceil(STRIP);
        let delays = (0..strips)
            .map(|_| {
                delay = (delay + dice.pick(-3, 4)).clamp(0, DELAY);
                delay
            })
            .collect();
        Melt { old, delays, start: None, seconds }
    }

    /// Draws what is left of the old picture over the new one. Returns false when nothing is. The
    /// clock starts with the first picture, as loading a level takes a moment.
    pub fn draw(&mut self, on: &mut Canvas) -> bool {
        let start = *self.start.get_or_insert_with(Instant::now);
        let step = (start.elapsed().as_secs_f32() / self.seconds * STEPS as f32) as i32;
        step < STEPS && (on.w, on.h) == (self.old.w, self.old.h) && {
            self.draw_step(on, step);
            true
        }
    }

    fn draw_step(&self, on: &mut Canvas, step: i32) {
        let (w, h) = (on.w as usize, on.h);
        for (i, delay) in self.delays.iter().enumerate() {
            let t = (step - delay).max(0);
            let drop = t * (t + 3) * h / (5 * 480);
            let x = i * STRIP;
            let width = STRIP.min(w - x);
            for y in drop..h {
                let (from, to) = ((y - drop) as usize * w + x, y as usize * w + x);
                on.pixels[to..to + width].copy_from_slice(&self.old.pixels[from..from + width]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_picture_runs_out() {
        let mut old = Canvas::new(40, 48);
        old.clear(1);
        let melt = Melt::new(old, 1.0);
        let left = |step: i32| {
            let mut on = Canvas::new(40, 48);
            melt.draw_step(&mut on, step);
            on.pixels.iter().filter(|p| **p == 1).count()
        };
        assert_eq!(left(0), 40 * 48);
        assert!(left(40) < left(20));
        assert_eq!(left(STEPS), 0);
    }
}
