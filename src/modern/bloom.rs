//! Spreads the light of everything that is bright over what is around it. Follows `Bloom.cs` of
//! Disabuse.

use rayon::prelude::*;

use super::paint::{add_light, Tone};
use crate::canvas::Canvas;

/// Below this nothing glows.
const DARK: u32 = 128;

#[derive(Default)]
pub struct Bloom {
    glow: Vec<Tone>,
    work: Vec<Tone>,
}

/// Averages five neighbours in each row and turns the picture on its side.
fn blur(from: &[Tone], to: &mut [Tone], w: usize, h: usize) {
    for j in 0..h {
        let row = &from[j * w..(j + 1) * w];
        let at = |i: isize| row[i.clamp(0, w as isize - 1) as usize];
        let mut sum = at(0) * 3.0 + at(1) + at(2);
        for i in 0..w {
            to[i * h + j] = sum * 0.2;
            let i = i as isize;
            sum += at(i + 3) - at(i - 2);
        }
    }
}

impl Bloom {
    pub fn apply(&mut self, on: &mut Canvas) {
        let (w, h) = ((on.w as usize).div_ceil(4), (on.h as usize).div_ceil(4));
        self.glow.clear();
        self.glow.resize(w * h, Tone::BLACK);
        self.work.resize(w * h, Tone::BLACK);
        let rows = self.glow.par_chunks_mut(w).zip(on.pixels.par_chunks(4 * on.w as usize)).with_min_len(8);
        let any = rows.map(|(row, lines)| {
            let mut any = false;
            for (x, &p) in lines.chunks(on.w as usize).flat_map(|line| line.iter().enumerate()) {
                let (r, g, b) = (p >> 16 & 255, p >> 8 & 255, p & 255);
                let peak = r.max(g).max(b);
                if peak > DARK {
                    let k = (peak - DARK) as f32 / (127.0 * 16.0);
                    row[x / 4] += Tone(r as f32, g as f32, b as f32) * k;
                    any = true;
                }
            }
            any
        });
        if !any.reduce(|| false, |a, b| a | b) {
            return;
        }
        for _ in 0..3 {
            blur(&self.glow, &mut self.work, w, h);
            blur(&self.work, &mut self.glow, h, w);
        }
        // Without this, the mist would have visible blocks.
        let glow = &self.glow;
        on.pixels.par_chunks_mut(on.w as usize).with_min_len(32).enumerate().for_each(|(y, line)| {
            let top = ((y + 2) / 4).saturating_sub(1) * w;
            let bottom = ((y + 2) / 4).min(h - 1) * w;
            let v = ((y + 2) % 4) as f32 / 4.0 + 0.125;
            let at = |u: usize| glow[top + u].lerp(glow[bottom + u], v);
            let mut a = at(0);
            for u in 0..=w {
                let b = at(u.min(w - 1));
                let sum = a + b;
                if sum.0 * sum.0 + sum.1 * sum.1 + sum.2 * sum.2 > 0.5 {
                    let delta = (b - a) * 0.25;
                    let mut value = a + delta * 0.5;
                    for x in 4 * u as isize - 2..4 * u as isize + 2 {
                        if let Some(p) = usize::try_from(x).ok().and_then(|x| line.get_mut(x)) {
                            *p = add_light(*p, value);
                        }
                        value += delta;
                    }
                }
                a = b;
            }
        });
    }
}
