//! Adds up all light in a grid over the level and paints it on. Follows `LevelLighting.cs` and
//! `WindowReflections.cs` of Disabuse.

use rayon::prelude::*;

use super::actor::{Actors, Cast};
use super::lamps::{Bulb, Lamp, STEP};
use super::occlusion::Occlusion;
use super::paint::{add_light, mix, shine, Tone};
use super::walls::{Blocks, Space, Walls};
use super::Frame;
use crate::canvas::Canvas;

pub const GREEN: u32 = 0x71ff42;
pub const RED: u32 = 0xff2108;
pub const BEACON: u32 = 0xff1008;

/// How many rows of the grid one thread works on at a time.
const BAND: usize = 6;

/// A few rows of the grid.
struct Band<'a> {
    columns: i32,
    /// The place of its first cell in the level.
    left: i32,
    top: i32,
    grid: &'a mut [Tone],
    blocked: &'a mut [Tone],
    wall_shadow: &'a mut [f32],
}

#[derive(Default)]
pub struct Lighting {
    columns: usize,
    rows: usize,
    left: i32,
    top: i32,
    grid: Vec<Tone>,
    /// What figures keep from the wall behind them.
    blocked: Vec<Tone>,
    wall_shadow: Vec<f32>,
    ambient: Tone,
    /// Everything that shines on the screen in this picture.
    pub lamps: Vec<Lamp>,
    /// A streak of light on glass, and how strong it is at each pixel.
    streak: Vec<u8>,
}

const STREAK: (i32, i32) = (34, 48);

/// The reflection of a lamp in a window: a soft spot and a cross with one long arm.
fn streak() -> Vec<u8> {
    let (w, h) = STREAK;
    (-h..h)
        .flat_map(|j| (-w..w).map(move |i| (i as f32 + 0.5, j as f32 + 0.5)))
        .map(|(x, y)| {
            let spot = |w: f32, h: f32| (-x * x / (w * w) - y * y / (h * h)).exp();
            (255.0 * (0.23 * spot(17.0, 19.0) + 0.22 * spot(4.0, 25.0) + 0.53 * spot(10.0, 2.6))).round() as u8
        })
        .collect()
}

/// The light that is there without any lamp. Disabuse only has areas with the usual level of 35.
/// The original goes up to 63, where its art shows with all of its brightness.
pub fn ambient(level: i32) -> Tone {
    let level = level.clamp(0, 63) as f32 / 63.0;
    let usual = 35.0 / 63.0;
    let dim = Tone(0.24, 0.31, 0.46);
    if level <= usual {
        dim * level
    } else {
        (dim * usual).lerp(Tone(0.70, 0.76, 0.88), (level - usual) / (1.0 - usual))
    }
}

impl Lighting {
    /// Works out the light of everything in `lamps`, and then of `fill`, which makes sure that the
    /// player can always be seen. Paints it onto the canvas.
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &mut self,
        on: &mut Canvas,
        frame: &Frame,
        walls: &Walls,
        blocks: &Blocks,
        occlusion: &mut Occlusion,
        actors: &mut Actors,
        ambient: Tone,
        fill: Option<Lamp>,
    ) {
        if self.streak.is_empty() {
            self.streak = streak();
        }
        occlusion.finish();
        actors.all().iter().for_each(|a| a.contact(occlusion, walls));
        (self.left, self.top, self.ambient) = (occlusion.left, occlusion.top, ambient);
        (self.columns, self.rows) = (occlusion.columns as usize, occlusion.rows as usize);
        let size = self.columns * self.rows;
        self.grid.clear();
        self.grid.extend((0..size).map(|i| ambient * occlusion.lets_through(i)));
        self.blocked.clear();
        self.blocked.resize(size, Tone::BLACK);
        self.wall_shadow.clear();
        self.wall_shadow.resize(size, 0.0);

        self.lamps.retain(|l| l.power > 0.0 && frame.sees(l.reach.bounds()));
        let lamps = std::mem::take(&mut self.lamps);
        actors.prepare(&lamps, frame, walls, blocks, ambient);
        let shadows: Vec<_> = lamps.iter().enumerate().map(|(i, l)| actors.shadows_from(i, l)).collect();
        let (columns, left, top) = (self.columns, self.left, self.top);
        let size = columns * BAND;
        let bands = self.grid.par_chunks_mut(size).zip(self.blocked.par_chunks_mut(size));
        let bands = bands.zip(self.wall_shadow.par_chunks_mut(size)).enumerate();
        bands.for_each(|(n, ((grid, blocked), wall_shadow))| {
            let top = top + (n * BAND) as i32 * STEP;
            let mut band = Band { columns: columns as i32, left, top, grid, blocked, wall_shadow };
            for (lamp, shadows) in lamps.iter().zip(&shadows) {
                band.add(lamp, walls, blocks, shadows, None);
            }
            if let Some(fill) = &fill {
                band.add(fill, walls, blocks, &[], Some((occlusion, n * size)));
            }
            band.darken();
        });
        drop(shadows);
        self.paint(on, frame, walls, occlusion);
        for lamp in &lamps {
            self.reflect(on, frame, walls, blocks, occlusion, lamp);
        }
        self.lamps = lamps;
    }

    /// Windows keep most of the light that a figure takes from the wall around them.
    fn behind_glass(&self, i: usize, v: f32) -> Tone {
        let at = |i: usize| self.grid[i] + self.blocked[i] * 0.65;
        at(i).lerp(at(i + self.columns), v).compress()
    }

    /// Paints the light onto everything that is on the canvas.
    fn paint(&self, on: &mut Canvas, frame: &Frame, walls: &Walls, occlusion: &Occlusion) {
        let (dx, dy) = (frame.x - self.left, frame.y - self.top);
        let w = on.w;
        on.pixels.par_chunks_mut(w as usize).with_min_len(16).enumerate().for_each(|(y, line)| {
            let y = y as i32;
            let v = ((y + dy) % STEP) as f32 / STEP as f32;
            let row = ((y + dy) / STEP) as usize * self.columns;
            let at = |i: usize| self.grid[i].lerp(self.grid[i + self.columns], v).compress();
            let mut a = at(row);
            let mut i = row;
            let mut x = -dx;
            while x < w {
                let b = at(i + 1);
                let delta = (b - a) * (1.0 / STEP as f32);
                let shadow = [i, i + 1, i + self.columns, i + 1 + self.columns]
                    .iter()
                    .any(|&k| self.blocked[k] != Tone::BLACK);
                let mut light = a;
                for k in 0..STEP.min(w - x) {
                    if x + k >= 0 {
                        let p = &mut line[(x + k) as usize];
                        let shown = if shadow && occlusion.open(walls, x + k + dx, y + dy) {
                            self.behind_glass(i, v).lerp(self.behind_glass(i + 1, v), k as f32 / STEP as f32)
                        } else {
                            light
                        };
                        *p = shine(*p, shown, 7.0);
                    }
                    light += delta;
                }
                a = b;
                i += 1;
                x += STEP;
            }
        });
    }

    /// Mirrors a lamp in the windows behind it.
    fn reflect(
        &self,
        on: &mut Canvas,
        frame: &Frame,
        walls: &Walls,
        blocks: &Blocks,
        occlusion: &Occlusion,
        lamp: &Lamp,
    ) {
        // The reflection comes towards the viewer when the camera passes the lamp.
        let r = &lamp.reach;
        let x = r.x + ((frame.x as f32 + frame.w as f32 * 0.5 - r.x as f32) * 0.24).round() as i32;
        let y = r.y + ((frame.y as f32 + frame.h as f32 * 0.41 - r.y as f32) * 0.475).round() as i32;
        let (left, right) = ((x - STREAK.0).max(frame.x), (x + STREAK.0).min(frame.x + frame.w));
        let (top, bottom) = ((y - STREAK.1).max(frame.y), (y + STREAK.1).min(frame.y + frame.h));
        if left >= right || top >= bottom {
            return;
        }
        // Look for a window before anything that takes time.
        if !(top..bottom).step_by(12).any(|v| (left..right).step_by(12).any(|u| walls.glass(u, v))) {
            return;
        }
        let strength = lamp.anywhere(walls, blocks, x, y);
        if strength < 0.04 {
            return;
        }
        let shot = matches!(lamp.bulb, Bulb::Shot(_)) || lamp.tone.2 > 1.0;
        let tone = lamp.tone * (strength * if shot { 0.31 } else { 0.60 });
        for v in top..bottom {
            for u in left..right {
                let weight = self.streak[((v - y + STREAK.1) * STREAK.0 * 2 + u - x + STREAK.0) as usize];
                if weight < 3 || !occlusion.open(walls, u - self.left, v - self.top) {
                    continue;
                }
                let p = &mut on.pixels[((v - frame.y) * on.w + u - frame.x) as usize];
                *p = add_light(*p, tone * weight as f32);
            }
        }
    }

    /// The pools of light around the lamps that can be seen.
    pub fn bulbs(&self, on: &mut Canvas, frame: &Frame, blocks: &Blocks) {
        for lamp in &self.lamps {
            let (x, y) = (lamp.reach.x, lamp.reach.y);
            let (u, v) = (x - frame.x, y - frame.y);
            if u < -60 || u > frame.w + 60 || v < -50 || v > frame.h + 50 || blocks.covers(x, y) {
                continue;
            }
            let power = lamp.power;
            match lamp.bulb {
                Bulb::Strip(red) => {
                    let red = (red * 255.0) as i32;
                    on.glow(u, v, 20, 11, mix(GREEN, BEACON, red), 42.0 * power);
                    on.glow(u, v, 13, 4, mix(0xbaff5a, 0xff4632, red), 88.0 * power);
                }
                Bulb::Lens => on.glow(u, v, 25, 14, RED, 74.0 * power),
                Bulb::Screen => on.glow(u, v, 48, 24, 0x54eaff, 63.0 * power),
                Bulb::Button => {
                    on.glow(u, v, 16, 12, 0xff170b, 54.0 * power);
                    on.glow(u, v, 5, 4, 0xff4221, 147.0 * power);
                }
                Bulb::Beacon(_) => {
                    on.glow(u, v, 34, 28, BEACON, 87.0 * power);
                    on.glow(u, v, 10, 9, BEACON, 212.0 * power);
                    on.glow(u, v, 6, 4, 0xffb397, 232.0 * power);
                }
                Bulb::None | Bulb::Shot(_) => {}
            }
        }
    }

    /// Colours the two rows of green paint that a strip is made of when it fails or turns red.
    pub fn failing_strips(&self, on: &mut Canvas, frame: &Frame) {
        for lamp in &self.lamps {
            let Bulb::Strip(red) = lamp.bulb else { continue };
            if red == 0.0 && lamp.power >= 1.0 {
                continue;
            }
            let (u, v) = (lamp.reach.x - frame.x, lamp.reach.y - frame.y);
            for j in v - 1..v + 1 {
                for i in u - 9..u + 9 {
                    on.touch(i, j, 0xff2b1b, (red * 255.0) as i32);
                    on.touch(i, j, 0x152019, ((1.0 - lamp.power) * 255.0) as i32);
                }
            }
        }
    }

    fn index(&self, x: i32, y: i32) -> usize {
        let i = ((x - self.left) / STEP).clamp(0, self.columns as i32 - 1) as usize;
        let j = ((y - self.top) / STEP).clamp(0, self.rows as i32 - 1) as usize;
        j * self.columns + i
    }

    /// The light on the wall at some place of the level.
    pub fn light_at(&self, x: i32, y: i32) -> Tone {
        if self.grid.is_empty() {
            return Tone::BLACK;
        }
        self.grid[self.index(x, y)].compress()
    }

    /// A colour that floats in this light, such as smoke.
    #[inline]
    pub fn on_smoke(&self, x: i32, y: i32, rgb: u32) -> u32 {
        shine(rgb, self.light_at(x, y) * 0.79 + Tone::gray(0.17), 0.0)
    }

    /// What a wet floor mirrors: the light of each lamp above it, spread out. `left` is where the
    /// strip starts and `floor` is its height.
    pub fn floor_shine(&self, strip: &mut [Tone], frame: &Frame, space: &Space, left: i32, floor: i32) {
        strip.fill(Tone::BLACK);
        const REACH: f32 = 32.0;
        let size = strip.len() as i32;
        for lamp in &self.lamps {
            let r = &lamp.reach;
            let h = floor - r.y;
            if h < 0 || h > r.ry {
                continue;
            }
            let centre = (r.x - left) as f32 + (frame.x + frame.w / 2 - r.x) as f32 * 0.075;
            if centre < -REACH || centre > size as f32 + REACH {
                continue;
            }
            let x = left + (centre as i32).clamp(0, size - 1);
            let tone = lamp.tone * lamp.anywhere(space.walls, space.blocks, x, floor - 2);
            if tone == Tone::BLACK {
                continue;
            }
            for u in ((centre - REACH) as i32).max(0)..((centre + REACH) as i32).min(size) {
                let d = u as f32 - centre;
                strip[u as usize] += tone * (1.0 / (1.0 + d * d * 0.03) + 0.16 * (1.0 - d.abs() / REACH));
            }
        }
    }

    /// The light of the scene from left to right, for the edge of the status bar.
    pub fn along_the_bottom(&self, strip: &mut [Tone]) {
        let n = strip.len();
        for (i, s) in strip.iter_mut().enumerate() {
            let from = i * self.columns / n;
            let to = ((i + 1) * self.columns / n).max(from + 1).min(self.columns);
            let mut sum = Tone::BLACK;
            for x in from..to {
                for y in (1..self.rows).step_by(3) {
                    let light = self.grid[y * self.columns + x] - self.ambient;
                    sum += Tone(light.0.clamp(0.0, 2.0), light.1.clamp(0.0, 2.0), light.2.clamp(0.0, 2.0));
                }
            }
            *s = (sum * (3.0 / (self.rows * (to - from)).max(1) as f32)).compress();
        }
    }
}

impl Band<'_> {
    /// Adds the light of one lamp. `occlusion` comes with the number of the first cell here.
    fn add(
        &mut self,
        lamp: &Lamp,
        walls: &Walls,
        blocks: &Blocks,
        shadows: &[Cast],
        occlusion: Option<(&Occlusion, usize)>,
    ) {
        let r = &lamp.reach;
        let (x1, y1, x2, y2) = r.bounds();
        let cell = |v: i32, from: i32| (v - from).div_euclid(STEP);
        let (left, right) = (cell(x1, self.left).max(0), (cell(x2, self.left) + 1).min(self.columns - 1));
        let rows = self.grid.len() as i32 / self.columns;
        let (top, bottom) = (cell(y1, self.top).max(0), (cell(y2, self.top) + 1).min(rows - 1));
        if top > bottom || left > right {
            return;
        }
        let stopped = blocks.near(r.x, r.y, r.rx, r.ry);
        for j in top..=bottom {
            let y = self.top + j * STEP;
            for i in left..=right {
                let x = self.left + i * STEP;
                let mut strength = lamp.at(walls, x, y);
                if strength <= 0.0 {
                    continue;
                }
                if stopped {
                    strength *= blocks.lets_through(r.x, r.y, x, y);
                }
                let k = (j * self.columns + i) as usize;
                let mut direct = match occlusion {
                    Some((o, first)) => strength * o.lets_through(first + k),
                    None => strength,
                };
                for a in shadows {
                    direct *= a.lets_through(x, y, strength, &mut self.wall_shadow[k]);
                }
                if !shadows.is_empty() {
                    self.blocked[k] += lamp.tone * (strength - direct);
                }
                self.grid[k] += lamp.tone * direct;
            }
        }
    }

    /// Takes away what is in the shadow of somebody.
    fn darken(&mut self) {
        for ((light, blocked), dark) in self.grid.iter_mut().zip(self.blocked.iter_mut()).zip(self.wall_shadow.iter()) {
            *blocked += *light * *dark;
            *light = *light * (1.0 - dark);
        }
    }
}

/// Smoke with this much soot, up to 255.
pub fn smoke_color(soot: i32) -> u32 {
    mix(0xb7c8cd, 0x212633, soot)
}
