//! The original's pictures in twice their size and in full colour. Brightens them as `FactoryArt.cs`
//! of Disabuse does and smooths the slopes of the tiles as its `TileSmoothing.cs`.

use std::collections::HashMap;
use std::sync::Arc;

use super::paint::mix;
use crate::assets::AssetId;
use crate::canvas::{blend, rgb, Canvas};
use crate::draw::Paint;
use crate::engine::Engine;
use crate::image::Image;
use crate::stage::SCALE;

/// Marks a pixel that covers what is behind it.
pub const OPAQUE: u32 = 0xff000000;

/// A picture in full colour. Empty pixels are zero, all others have the `OPAQUE` bits.
#[derive(Clone, Default)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u32>,
    /// The part that is not empty: left, top, and the first column and row after it.
    pub area: (i32, i32, i32, i32),
}

impl Sprite {
    pub fn new(w: i32, h: i32, pixels: Vec<u32>) -> Sprite {
        let (mut x1, mut y1, mut x2, mut y2) = (w, h, 0, 0);
        for (i, _) in pixels.iter().enumerate().filter(|(_, p)| **p != 0) {
            let (x, y) = (i as i32 % w, i as i32 / w);
            (x1, y1, x2, y2) = (x1.min(x), y1.min(y), x2.max(x + 1), y2.max(y + 1));
        }
        let area = if x1 < x2 { (x1, y1, x2, y2) } else { (0, 0, 0, 0) };
        Sprite { w, h, pixels, area }
    }

    /// Doubles a picture. Index zero is empty.
    pub fn doubled(im: &Image, colors: &[u32; 256]) -> Sprite {
        let (w, h) = (im.w * SCALE, im.h * SCALE);
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let row = im.row(y / SCALE);
            pixels.extend((0..w).map(|x| match row[(x / SCALE) as usize] {
                0 => 0,
                c => colors[c as usize] | OPAQUE,
            }));
        }
        Sprite::new(w, h, pixels)
    }

    #[inline]
    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pixels[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    #[inline]
    pub fn opaque(&self, x: i32, y: i32) -> bool {
        self.pixel(x, y) != 0
    }

    /// Visits each pixel that is not empty: its colour, and where it goes.
    #[inline]
    pub fn each(&self, on: &mut Canvas, x: i32, y: i32, mut f: impl FnMut(u32, &mut u32)) {
        let (left, right) = (x.max(0), (x + self.w).min(on.w));
        if left >= right {
            return;
        }
        for j in y.max(0)..(y + self.h).min(on.h) {
            let from = ((j - y) * self.w + left - x) as usize;
            let to = (j * on.w + left) as usize;
            let n = (right - left) as usize;
            for (&s, d) in self.pixels[from..from + n].iter().zip(&mut on.pixels[to..to + n]) {
                if s != 0 {
                    f(s & !OPAQUE, d);
                }
            }
        }
    }

    pub fn draw(&self, on: &mut Canvas, x: i32, y: i32) {
        self.each(on, x, y, |s, d| *d = s);
    }

    /// Draws with `alpha` from 0 to 255.
    pub fn draw_faded(&self, on: &mut Canvas, x: i32, y: i32, alpha: i32) {
        let alpha = alpha.clamp(0, 255) as u32;
        let alpha = alpha + (alpha >> 7);
        self.each(on, x, y, |s, d| *d = blend(*d, s, alpha));
    }

    pub fn recolored(&self, f: impl Fn(u32) -> u32) -> Sprite {
        let pixels = self.pixels.iter().map(|&p| if p == 0 { 0 } else { f(p & !OPAQUE) | OPAQUE }).collect();
        Sprite { pixels, ..*self }
    }
}

// ---- slopes ------------------------------------------------------------------------------------

fn brightness(p: u32) -> i32 {
    ((p >> 16 & 255) + 2 * (p >> 8 & 255) + (p & 255)) as i32 / 4
}

/// 1 if a pixel of the original picture is clearly brighter than the one below it, -1 if darker.
fn contrast(tile: &Sprite, x: i32, y: i32) -> i32 {
    let (a, b) = (tile.pixel(2 * x, 2 * y), tile.pixel(2 * x, 2 * y + 2));
    if a == 0 || b == 0 {
        return 0;
    }
    let difference = brightness(a) - brightness(b);
    if difference.abs() >= 22 { difference.signum() } else { 0 }
}

/// Finds diagonal edges in the original's pixels and softens their steps. Straight edges, short
/// details and windows stay as they are.
fn smoothed(tile: Sprite) -> Sprite {
    let (w, h) = (tile.w / 2, tile.h / 2);
    let mut steps = vec![0; (w * h) as usize];
    for y in 0..h - 1 {
        let mut x = 0;
        while x < w {
            let (start, sign) = (x, contrast(&tile, x, y));
            x += 1;
            if sign == 0 {
                continue;
            }
            while x < w && contrast(&tile, x, y) == sign {
                x += 1;
            }
            if x - start <= 2 {
                steps[(y * w + start) as usize] = sign * (x - start);
            }
        }
    }
    let mut pixels = tile.pixels.clone();
    for y in 0..h - 1 {
        for x in 0..w {
            let step: i32 = steps[(y * w + x) as usize];
            if step == 0 {
                continue;
            }
            let same = |u: i32, v: i32| u >= 0 && u < w && v >= 0 && v < h && steps[(v * w + u) as usize] == step;
            let run = step.abs();
            for dx in [-run, run] {
                if same(x - dx, y - 1) {
                    continue;
                }
                let mut count = 1;
                while same(x + count * dx, y + count) {
                    count += 1;
                }
                if count >= 3 {
                    (0..count).for_each(|i| soften(&tile, &mut pixels, x + i * dx, y + i, dx));
                }
            }
        }
    }
    Sprite { pixels, ..tile }
}

/// Covers the corner of one step by half, or by three and one quarters when the step is twice as wide.
fn soften(tile: &Sprite, pixels: &mut [u32], x: i32, y: i32, dx: i32) {
    let run = dx.abs();
    let row = 2 * y + 1;
    for i in 0..run {
        let (left, right) = (2 * x + i, 2 * (x + run) - 1 - i);
        let (top, bottom) = if dx > 0 { (left, right) } else { (right, left) };
        let alpha = if run == 1 { 128 } else if i == 0 { 192 } else { 64 };
        let (a, b) = (tile.pixel(top, row), tile.pixel(top, row + 1));
        pixels[(row * tile.w + top) as usize] = mix(a, b, alpha) | OPAQUE;
        let (a, b) = (tile.pixel(bottom, row + 1), tile.pixel(bottom, row));
        pixels[((row + 1) * tile.w + bottom) as usize] = mix(a, b, alpha) | OPAQUE;
    }
}

// ---- everything that has been drawn so far -----------------------------------------------------

/// The colours that a picture gets.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Dye {
    Plain,
    Tint(AssetId),
    Double(AssetId, AssetId),
    /// Like the walls around it.
    Steel,
}

impl Dye {
    pub fn of(paint: Paint) -> Dye {
        match paint {
            Paint::Plain | Paint::Fade { .. } | Paint::Predator => Dye::Plain,
            Paint::Tint(tint) | Paint::FadeTint { tint, .. } => Dye::Tint(tint),
            Paint::DoubleTint(one, two) => Dye::Double(one, two),
        }
    }
}

pub struct Art {
    /// As the original has them, which suits the far background.
    pub original: [u32; 256],
    /// With brighter middle tones, for everything that has its own light and shadow.
    pub lifted: [u32; 256],
    /// For the walls: the dark parts turn blue and the bright ones stand out.
    steel: [u32; 256],
    tiles: Vec<Option<Arc<Sprite>>>,
    backs: Vec<Option<Arc<Sprite>>>,
    sprites: HashMap<(AssetId, bool, Dye), Arc<Sprite>>,
}

/// The palette of 1996 is dark. Brightens the middle and leaves black edges black.
fn lift(c: [u8; 3]) -> u32 {
    rgb(c.map(|v| (255.0 * (v as f32 / 255.0).powf(0.75)).round() as u8))
}

impl Art {
    pub fn new(e: &Engine) -> Art {
        let original = e.palette().0.map(rgb);
        let lifted = e.palette().0.map(lift);
        let steel = std::array::from_fn(|i| {
            let highlight = (brightness(original[i]) - 28) * 6;
            mix(mix(original[i], 0x081322, 98), lifted[i], highlight)
        });
        Art {
            original,
            lifted,
            steel,
            tiles: Vec::new(),
            backs: Vec::new(),
            sprites: HashMap::new(),
        }
    }

    /// A tile of the level.
    pub fn tile(&mut self, e: &Engine, n: u16) -> Arc<Sprite> {
        let n = n as usize;
        if self.tiles.len() <= n {
            self.tiles.resize(n + 1, None);
        }
        let steel = &self.steel;
        self.tiles[n]
            .get_or_insert_with(|| Arc::new(smoothed(Sprite::doubled(&e.fore_tile(n as u16).image, steel))))
            .clone()
    }

    /// A tile of the background, or the first one if there is none with this number. All of its
    /// pixels cover what is behind them.
    pub fn back(&mut self, e: &Engine, n: u16) -> Option<Arc<Sprite>> {
        let n = n as usize;
        let find = |n: usize| e.backtiles.get(n).copied().flatten();
        if self.backs.len() <= n {
            self.backs.resize(n + 1, None);
        }
        if self.backs[n].is_none() {
            let id = find(n).or_else(|| find(0)).or_else(|| e.backtiles.iter().flatten().next().copied())?;
            let tile = e.assets.back(&e.files, id);
            let mut sprite = Sprite::doubled(&tile.image, &self.original);
            let black = self.original[0] | OPAQUE;
            sprite.pixels.iter_mut().filter(|p| **p == 0).for_each(|p| *p = black);
            self.backs[n] = Some(Arc::new(sprite));
        }
        self.backs[n].clone()
    }

    /// A frame of a character.
    pub fn sprite(&mut self, e: &Engine, id: AssetId, backward: bool, dye: Dye) -> Arc<Sprite> {
        let (lifted, steel) = (&self.lifted, &self.steel);
        self.sprites
            .entry((id, backward, dye))
            .or_insert_with(|| {
                let figure = e.assets.figure(&e.files, id);
                let tint = |id| e.assets.tint(&e.files, id);
                let colors = match dye {
                    Dye::Plain => *lifted,
                    Dye::Steel => *steel,
                    Dye::Tint(t) => tint(t).1 .0.map(lift),
                    Dye::Double(one, two) => {
                        let (one, two) = (tint(one), tint(two));
                        std::array::from_fn(|i| lift(two.1 .0[one.0[i] as usize]))
                    }
                };
                let sprite = Sprite::doubled(if backward { &figure.backward } else { &figure.forward }, &colors);
                Arc::new(if dye == Dye::Steel { smoothed(sprite) } else { sprite })
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_long_slopes_get_softer() {
        let slope = |points: &[(i32, i32)]| {
            let mut im = Image::new(8, 8);
            im.clear(1);
            for &(x, y) in points {
                (y..8).for_each(|j| im.set(x, j, 2));
            }
            let mut colors = [0; 256];
            (colors[1], colors[2]) = (0x101010, 0xe0e0e0);
            let plain = Sprite::doubled(&im, &colors);
            let smooth = smoothed(plain.clone());
            plain.pixels.iter().zip(&smooth.pixels).filter(|(a, b)| a != b).count()
        };
        let steep: Vec<_> = (0..8).map(|x| (x, x)).collect();
        let flat: Vec<_> = (0..8).map(|x| (x, 4)).collect();
        assert!(slope(&steep) > 8);
        assert_eq!(slope(&flat), 0);
    }
}
