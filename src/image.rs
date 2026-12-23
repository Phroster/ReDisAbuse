//! Pictures with one palette index per pixel, and the palettes that give them colour.
//! Follows `imlib/image.cpp`, `transimage.cpp`, `palette.cpp` and `filter.cpp`.

use std::rc::Rc;

use crate::spe::Bytes;

/// A picture. Index zero is transparent wherever the original draws with transparency.
#[derive(Clone, Default)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

/// The part of a picture that may be drawn on: from the first corner up to, not including, the second.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clip {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl Image {
    pub fn new(w: i32, h: i32) -> Self {
        Image { w, h, data: vec![0; (w.max(0) * h.max(0)) as usize] }
    }

    pub fn read(b: &mut Bytes) -> Self {
        let w = b.u16() as i32;
        let h = b.u16() as i32;
        Image { w, h, data: b.take((w * h) as usize) }
    }

    pub fn full(&self) -> Clip {
        Clip { x1: 0, y1: 0, x2: self.w, y2: self.h }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.data[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.data[(y * self.w + x) as usize] = c;
        }
    }

    pub fn row(&self, y: i32) -> &[u8] {
        let from = (y * self.w) as usize;
        &self.data[from..from + self.w as usize]
    }

    pub fn flipped(&self) -> Image {
        let mut im = self.clone();
        if self.w > 0 {
            for row in im.data.chunks_mut(self.w as usize) {
                row.reverse();
            }
        }
        im
    }

    pub fn part(&self, x: i32, y: i32, w: i32, h: i32) -> Image {
        let mut im = Image::new(w, h);
        for j in 0..h {
            for i in 0..w {
                im.set(i, j, self.get(x + i, y + j));
            }
        }
        im
    }

    pub fn clear(&mut self, c: u8) {
        self.data.fill(c);
    }

    /// Visits each visible pixel of `self` drawn at (x, y): source index and the target slot.
    #[inline]
    pub fn each<F: FnMut(u8, &mut u8)>(&self, on: &mut Image, clip: Clip, x: i32, y: i32, mut f: F) {
        let x1 = x.max(clip.x1).max(0);
        let x2 = (x + self.w).min(clip.x2).min(on.w);
        if x1 >= x2 {
            return;
        }
        for sy in y.max(clip.y1).max(0)..(y + self.h).min(clip.y2).min(on.h) {
            let from = ((sy - y) * self.w + x1 - x) as usize;
            let to = (sy * on.w + x1) as usize;
            let n = (x2 - x1) as usize;
            for (s, d) in self.data[from..from + n].iter().zip(&mut on.data[to..to + n]) {
                if *s != 0 {
                    f(*s, d);
                }
            }
        }
    }

    /// Draws the picture with index zero left out.
    pub fn draw(&self, on: &mut Image, clip: Clip, x: i32, y: i32) {
        self.each(on, clip, x, y, |s, d| *d = s);
    }

    /// Draws the whole picture, index zero included.
    pub fn copy_to(&self, on: &mut Image, clip: Clip, x: i32, y: i32) {
        for j in 0..self.h {
            for i in 0..self.w {
                on.plot(clip, x + i, y + j, self.data[(j * self.w + i) as usize]);
            }
        }
    }

    #[inline]
    pub fn plot(&mut self, clip: Clip, x: i32, y: i32, c: u8) {
        if x >= clip.x1 && y >= clip.y1 && x < clip.x2 && y < clip.y2 {
            self.set(x, y, c);
        }
    }

    pub fn line(&mut self, clip: Clip, x1: i32, y1: i32, x2: i32, y2: i32, c: u8) {
        line_points(x1, y1, x2, y2, |x, y| self.plot(clip, x, y, c));
    }

    /// Shrinks or stretches by picking the nearest pixel.
    pub fn scaled(&self, w: i32, h: i32) -> Image {
        let mut im = Image::new(w, h);
        for y in 0..h {
            for x in 0..w {
                im.set(x, y, self.get(x * self.w / w, y * self.h / h));
            }
        }
        im
    }
}

/// Walks a line from its upper end to its lower end, like the original's `image::line`.
pub fn line_points<F: FnMut(i32, i32)>(mut x1: i32, mut y1: i32, mut x2: i32, mut y2: i32, mut f: F) {
    if x1 > x2 {
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y1, &mut y2);
    }
    if y1 > y2 {
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y1, &mut y2);
    }
    let (n, m) = ((x2 - x1).abs(), y2 - y1);
    if n > 20_000 || m > 20_000 {
        return;
    }
    let step = if x2 < x1 { -1 } else { 1 };
    let (mut x, mut y, mut error) = (x1, y1, 0);
    for _ in 0..=n.max(m) {
        f(x, y);
        if n > m {
            if error > 0 {
                y += 1;
                error -= 2 * n;
            }
            error += 2 * m;
            x += step;
        } else {
            if error > 0 {
                x += step;
                error -= 2 * m;
            }
            error += 2 * n;
            y += 1;
        }
    }
}

/// 256 colours.
#[derive(Clone, PartialEq)]
pub struct Palette(pub [[u8; 3]; 256]);

impl Default for Palette {
    fn default() -> Self {
        Palette([[0; 3]; 256])
    }
}

impl Palette {
    pub fn read(b: &mut Bytes) -> Self {
        let n = b.u16() as usize;
        let mut p = Palette::default();
        for i in 0..n {
            let c = [b.u8(), b.u8(), b.u8()];
            if i < 256 {
                p.0[i] = c;
            }
        }
        p
    }

    /// The nearest colour, and of equals the first.
    pub fn closest(&self, c: [u8; 3]) -> u8 {
        let mut best = (0, i32::MAX);
        for (i, p) in self.0.iter().enumerate() {
            let d: i32 = (0..3).map(|k| (c[k] as i32 - p[k] as i32).pow(2)).sum();
            if d < best.1 {
                best = (i, d);
            }
        }
        best.0 as u8
    }
}

/// Finds the palette index for any colour, in a cube of five bits per channel.
#[derive(Clone, Default)]
pub struct ColorFilter {
    size: usize,
    table: Vec<u8>,
}

impl ColorFilter {
    pub fn read(b: &mut Bytes) -> Self {
        let size = b.u16() as usize;
        ColorFilter { size, table: b.take(size * size * size) }
    }

    #[inline]
    pub fn lookup(&self, r: u8, g: u8, b: u8) -> u8 {
        let i = ((r >> 3) as usize * self.size + (g >> 3) as usize) * self.size + (b >> 3) as usize;
        self.table.get(i).copied().unwrap_or(0)
    }
}

/// A font: 32 by 8 characters in one picture.
#[derive(Clone)]
pub struct Font {
    pub w: i32,
    pub h: i32,
    pub letters: Rc<Vec<Image>>,
}

impl Font {
    pub fn new(sheet: &Image) -> Self {
        let w = (sheet.w + 1) / 32;
        let h = (sheet.h + 1) / 8;
        let letters = (0..256).map(|c| sheet.part(c % 32 * w, c / 32 * h, w, h)).collect();
        Font { w, h, letters: Rc::new(letters) }
    }

    /// Draws a text in its own colours, or all in `color`.
    pub fn draw(&self, on: &mut Image, clip: Clip, mut x: i32, y: i32, text: &str, color: Option<u8>) {
        for c in text.chars() {
            let letter = &self.letters[c as usize & 255];
            match color {
                Some(color) => letter.each(on, clip, x, y, |_, d| *d = color),
                None => letter.draw(on, clip, x, y),
            }
            x += self.w;
        }
    }

    pub fn width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * self.w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_stays_inside() {
        let mut on = Image::new(10, 10);
        let mut dot = Image::new(3, 3);
        dot.clear(7);
        let clip = Clip { x1: 2, y1: 2, x2: 8, y2: 8 };
        for (x, y) in [(-5, -5), (0, 0), (7, 7), (9, 9), (20, 20)] {
            dot.draw(&mut on, clip, x, y);
        }
        assert_eq!(on.get(1, 1), 0);
        assert_eq!(on.get(2, 2), 7);
        assert_eq!(on.get(7, 7), 7);
        assert_eq!(on.get(8, 8), 0);
    }

    #[test]
    fn lines_reach_both_ends() {
        for (x, y) in [(5, 0), (0, 5), (5, 3), (3, 5), (-5, 3), (-3, -5), (0, 0)] {
            let mut points = Vec::new();
            line_points(0, 0, x, y, |x, y| points.push((x, y)));
            assert!(points.contains(&(0, 0)) && points.contains(&(x, y)), "{x},{y}: {points:?}");
        }
    }
}
