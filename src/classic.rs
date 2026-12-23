//! Draws the level the way the original does: in 256 colours, with light in blocks of 8 by 4.
//! Follows `game.cpp`, `light.cpp`, `transimage.cpp` and `particle.cpp`.

use crate::assets::AssetId;
use crate::draw::{Draw, Paint, Shape};
use crate::engine::Engine;
use crate::eye::{Eye, Motion};
use crate::image::{Clip, Image, Palette};
use crate::items::{TILE_H, TILE_W};
use crate::level::{FG_RAISED, FG_SEEN, FG_VALUE};
use crate::light::{Light, BRIGHT, DARK};
use crate::trig;

/// The size of a patch with the same light.
const PATCH_W: i32 = 8;
const PATCH_H: i32 = 4;

#[derive(Default)]
pub struct Classic {
    pub screen: Image,
    /// For each of the 64 levels of light, what becomes of each colour.
    light: Vec<u8>,
}

/// For each level of light, the nearest match to each colour with that much less of everything.
fn light_table(palette: &Palette) -> Vec<u8> {
    let mut table = Vec::with_capacity(64 * 256);
    for level in 0..64 {
        for c in palette.0 {
            let c = c.map(|c| c.saturating_sub(63 - level));
            table.push(if c == [0; 3] { 0 } else { palette.closest(c) });
        }
    }
    table
}

/// How bright a place is, from 0 to 63.
fn brightness(lights: &[&Light], ambient: i32, x: i32, y: i32) -> i32 {
    let mut level = ambient;
    for l in lights {
        let (x1, y1, x2, y2) = l.reach();
        if x < x1 || x > x2 || y < y1 || y > y2 {
            continue;
        }
        if l.kind == 9 {
            return l.inner.clamp(DARK, BRIGHT);
        }
        let dx = (l.x - x).abs() << l.xshift.clamp(0, 15);
        let dy = (l.y - y).abs() << l.yshift.clamp(0, 15);
        let distance = dx + dy - (dx.min(dy) >> 1);
        if distance < l.outer {
            level += (l.outer - distance).wrapping_mul(l.falloff()) >> 16;
        }
    }
    level.min(BRIGHT)
}

impl Classic {
    /// Draws everything in the level, with its light.
    pub fn draw(&mut self, e: &mut Engine, eye: &Eye, motion: &Motion) {
        if self.light.is_empty() {
            self.light = light_table(e.palette());
        }
        if (self.screen.w, self.screen.h) != (eye.w, eye.h) {
            self.screen = Image::new(eye.w, eye.h);
        }
        let solid = e.players.first().map_or(-1, |v| v.draw_solid);
        if solid != -1 {
            self.screen.clear(solid as u8);
            return;
        }
        self.screen.clear(0);
        let (x, y) = (eye.x.round() as i32, eye.y.round() as i32);
        self.background(e, x, y);
        self.foreground(e, x, y, false);
        for d in &e.draws {
            let (dx, dy) = motion.lag(d.owner, eye.part);
            self.shape(e, d, x - dx.round() as i32, y - dy.round() as i32);
        }
        for p in &e.particles {
            let parts = e.assets.particles(&e.files, p.frames[p.frame]);
            for &(px, py, c) in &parts.parts {
                let side = if p.direction > 0 { -(px as i32) } else { px as i32 };
                self.screen.set(p.x + side - x, p.y + py as i32 - y, c);
            }
        }
        self.foreground(e, x, y, true);
        self.shine(e, x, y);
    }

    fn background(&mut self, e: &Engine, x: i32, y: i32) {
        let l = &e.level;
        let tile = |n: u16| e.backtiles.get(n as usize).copied().flatten().map(|id| e.assets.back(&e.files, id));
        let Some(first) = tile(0).or_else(|| e.backtiles.iter().flatten().next().map(|&id| e.assets.back(&e.files, id)))
        else {
            return;
        };
        let (w, h) = (first.image.w.max(1), first.image.h.max(1));
        let (x, y) = (x * l.bg_xmul / l.bg_xdiv.max(1), y * l.bg_ymul / l.bg_ydiv.max(1));
        let clip = self.screen.full();
        for j in y / h..=(y + clip.y2) / h {
            for i in x / w..=(x + clip.x2) / w {
                let t = tile(l.get_bg(i, j)).unwrap_or_else(|| first.clone());
                t.image.copy_to(&mut self.screen, clip, i * w - x, j * h - y);
            }
        }
    }

    /// Draws the tiles behind the characters, or those in front of them.
    fn foreground(&mut self, e: &mut Engine, x: i32, y: i32, raised: bool) {
        let clip = self.screen.full();
        for j in y / TILE_H..=(y + clip.y2) / TILE_H {
            for i in x / TILE_W..=(x + clip.x2) / TILE_W {
                let tile = e.level.fg_at(i, j);
                if tile & FG_VALUE == 0 || (tile & FG_RAISED != 0) != raised {
                    continue;
                }
                e.fore_tile(tile & FG_VALUE).image.draw(&mut self.screen, clip, i * TILE_W - x, j * TILE_H - y);
                e.level.put_fg(i, j, tile | FG_SEEN);
            }
        }
    }

    fn shape(&mut self, e: &Engine, d: &Draw, x: i32, y: i32) {
        let clip = self.screen.full();
        match &d.shape {
            Shape::Sprite { figure, x: sx, y: sy, direction, paint } => {
                let f = e.assets.figure(&e.files, *figure);
                let im = f.image(*direction as i32);
                let left = if *direction < 0 { sx - (im.w - f.x_center - 1) } else { sx - f.x_center };
                self.sprite(e, im, clip, left - x, sy - im.h + 1 - y, *paint);
            }
            Shape::Above { figure, x: sx, y: sy, direction, top } => {
                let f = e.assets.figure(&e.files, *figure);
                let im = f.image(*direction as i32);
                if im.h == 0 {
                    return;
                }
                let left = if *direction < 0 { sx - (im.w - f.x_center - 1) } else { sx - f.x_center };
                let line = im.part(0, 0, im.w, 1);
                for row in *top..sy - im.h + 1 {
                    line.draw(&mut self.screen, clip, left - x, row - y);
                }
            }
            &Shape::Line { x1, y1, x2, y2, color } => {
                self.screen.line(clip, x1 - x, y1 - y, x2 - x, y2 - y, color);
            }
            &Shape::Scatter { x1, y1, x2, y2, color, around, spread, seed } => {
                for (px, py) in scatter(x1, y1, x2, y2, spread, seed) {
                    let (px, py) = (px - x, py - y);
                    self.screen.set(px, py, color);
                    if let Some(c) = around {
                        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            self.screen.set(px + dx, py + dy, c);
                        }
                    }
                }
            }
            // These go on top of everything, after the light.
            Shape::Picture { .. } | Shape::Bar { .. } | Shape::Text { .. } => {}
        }
    }

    fn sprite(&mut self, e: &Engine, im: &Image, clip: Clip, x: i32, y: i32, paint: Paint) {
        let on = &mut self.screen;
        let tint = |id: AssetId| e.assets.tint(&e.files, id);
        match paint {
            Paint::Plain => im.draw(on, clip, x, y),
            Paint::Fade { count, max } => {
                im.each(on, clip, x, y, |c, p| *p = fade(e, c, *p, count, max));
            }
            Paint::Tint(id) => {
                let t = tint(id);
                im.each(on, clip, x, y, |c, p| *p = t.0[c as usize]);
            }
            Paint::FadeTint { count, max, tint: id } => {
                let t = tint(id);
                im.each(on, clip, x, y, |c, p| *p = fade(e, t.0[c as usize], *p, count, max));
            }
            Paint::DoubleTint(one, two) => {
                let (one, two) = (tint(one), tint(two));
                im.each(on, clip, x, y, |c, p| *p = two.0[one.0[c as usize] as usize]);
            }
            Paint::Predator => {
                for j in y.max(0)..(y + im.h).min(on.h - 2) {
                    for i in x.max(0)..(x + im.w).min(on.w) {
                        if im.get(i - x, j - y) != 0 {
                            let below = on.get(i, j + 2);
                            on.set(i, j, below);
                        }
                    }
                }
            }
        }
    }

    /// Darkens what no light reaches.
    fn shine(&mut self, e: &Engine, x: i32, y: i32) {
        let ambient = e.players.first().map_or(BRIGHT, |v| v.ambient);
        if ambient == BRIGHT {
            return;
        }
        let ambient = (ambient + e.ambient_ramp).clamp(DARK, BRIGHT);
        let (w, h) = (self.screen.w, self.screen.h);
        let lights: Vec<&Light> = e
            .lights
            .iter()
            .filter(|l| {
                let (x1, y1, x2, y2) = l.reach();
                x2 >= x && x1 < x + w && y2 >= y && y1 < y + h
            })
            .collect();
        for top in (y - y.rem_euclid(PATCH_H)..y + h).step_by(PATCH_H as usize) {
            let rows = (top - y).max(0)..(top - y + PATCH_H).min(h);
            for left in (x - x.rem_euclid(PATCH_W)..x + w).step_by(PATCH_W as usize) {
                let level = brightness(&lights, ambient, left, top);
                if level == BRIGHT {
                    continue;
                }
                let table = &self.light[level as usize * 256..][..256];
                let (from, to) = ((left - x).max(0), (left - x + PATCH_W).min(w));
                for j in rows.clone() {
                    for p in &mut self.screen.data[(j * w + from) as usize..(j * w + to) as usize] {
                        *p = table[*p as usize];
                    }
                }
            }
        }
    }
}

/// A colour on its way from a picture to the background.
fn fade(e: &Engine, from: u8, to: u8, count: i32, max: i32) -> u8 {
    let p = &e.palette().0;
    let part = (count << 16) / max.max(1);
    let (a, b) = (p[from as usize], p[to as usize]);
    let mix = |k: usize| (((b[k] as i32 - a[k] as i32) * part >> 16) + a[k] as i32) as u8;
    e.color_filter.lookup(mix(0), mix(1), mix(2))
}

/// The dots of a lightning bolt.
pub fn scatter(x1: i32, y1: i32, x2: i32, y2: i32, spread: i32, mut seed: u16) -> Vec<(i32, i32)> {
    let steps = (x2 - x1).abs().max((y2 - y1).abs()) + 1;
    if steps > 10_000 {
        return Vec::new();
    }
    let spread = spread.clamp(0, 15);
    let (dx, dy) = (((x2 - x1) << 16) / steps, ((y2 - y1) << 16) / steps);
    let (mut x, mut y) = (x1 << 16, y1 << 16);
    let mut stray = || {
        let r = trig::random(seed);
        seed = seed.wrapping_add(1);
        (r >> (15 - spread)) - (1 << spread)
    };
    (0..steps)
        .map(|_| {
            let dot = ((x >> 16) + stray(), (y >> 16) + stray());
            x += dx;
            y += dy;
            dot
        })
        .collect()
}
