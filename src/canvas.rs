//! The picture that goes to the window, in full colour.

use crate::image::{Font, Image, Palette};

/// The colours of a palette as 0xRRGGBB.
pub type Colors = [u32; 256];

#[derive(Clone)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u32>,
}

pub fn rgb(c: [u8; 3]) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

pub fn colors(p: &Palette) -> Colors {
    std::array::from_fn(|i| rgb(p.0[i]))
}

/// A colour between two others: `t` goes from 0 for `a` to 256 for `b`.
#[inline]
pub fn blend(a: u32, b: u32, t: u32) -> u32 {
    let s = 256 - t;
    let rb = ((a & 0xff00ff) * s + (b & 0xff00ff) * t) >> 8 & 0xff00ff;
    let g = ((a & 0xff00) * s + (b & 0xff00) * t) >> 8 & 0xff00;
    rb | g
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Canvas { w, h, pixels: vec![0; (w * h) as usize] }
    }

    pub fn clear(&mut self, color: u32) {
        self.pixels.fill(color);
    }

    #[inline]
    pub fn at(&mut self, x: i32, y: i32) -> Option<&mut u32> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pixels.get_mut((y * self.w + x) as usize)
        } else {
            None
        }
    }

    /// Fills a box that starts at (x, y).
    pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: u32) {
        let (left, right) = (x.max(0), (x + w).min(self.w));
        if left >= right {
            return;
        }
        for j in y.max(0)..(y + h).min(self.h) {
            let row = j * self.w;
            let row = &mut self.pixels[(row + left) as usize..(row + right) as usize];
            row.iter_mut().for_each(|p| *p = blend(*p, color, alpha));
        }
    }

    /// Visits each pixel of a picture that is `scale` times as large here.
    fn each<F: FnMut(u8, &mut u32)>(&mut self, im: &Image, x: i32, y: i32, scale: i32, mut f: F) {
        let (x1, x2) = (x.max(0), (x + im.w * scale).min(self.w));
        for j in y.max(0)..(y + im.h * scale).min(self.h) {
            let row = im.row((j - y) / scale);
            for i in x1..x2 {
                f(row[((i - x) / scale) as usize], &mut self.pixels[(j * self.w + i) as usize]);
            }
        }
    }

    /// Draws a picture without its index zero.
    pub fn picture(&mut self, im: &Image, colors: &Colors, x: i32, y: i32, scale: i32) {
        self.each(im, x, y, scale, |c, p| {
            if c != 0 {
                *p = colors[c as usize];
            }
        });
    }

    /// Draws the whole rectangle of a picture.
    pub fn solid(&mut self, im: &Image, colors: &Colors, x: i32, y: i32, scale: i32) {
        self.each(im, x, y, scale, |c, p| *p = colors[c as usize]);
    }

    /// Stretches a picture over a box. Colours run into each other where they meet.
    pub fn stretched(&mut self, im: &Image, colors: &Colors, x: i32, y: i32, w: i32, h: i32) {
        for j in y.max(0)..(y + h).min(self.h) {
            for i in x.max(0)..(x + w).min(self.w) {
                // How much of this pixel the next picture element covers, if it covers any.
                let place = |n: i32, size: i32, from: i32| {
                    let start = n as f32 * from as f32 / size as f32;
                    let edge = (start + from as f32 / size as f32).floor();
                    let part = ((start + from as f32 / size as f32 - edge) * size as f32 / from as f32).min(1.0);
                    (start as i32, (edge as i32).min(from - 1), (part * 256.0) as u32)
                };
                let (u, u2, tu) = place(i - x, w, im.w);
                let (v, v2, tv) = place(j - y, h, im.h);
                let c = |x, y| colors[im.get(x, y) as usize];
                let top = if u == u2 { c(u, v) } else { blend(c(u, v), c(u2, v), tu) };
                let bottom = if u == u2 { c(u, v2) } else { blend(c(u, v2), c(u2, v2), tu) };
                self.pixels[(j * self.w + i) as usize] = if v == v2 { top } else { blend(top, bottom, tv) };
            }
        }
    }

    pub fn text(&mut self, font: &Font, mut x: i32, y: i32, text: &str, color: u32, scale: i32, alpha: u32) {
        for c in text.chars() {
            self.each(&font.letters[c as usize & 255], x, y, scale, |c, p| {
                if c != 0 {
                    *p = blend(*p, color, alpha);
                }
            });
            x += font.w * scale;
        }
    }

    /// Darkens everything: 256 changes nothing and 0 leaves black.
    pub fn dim(&mut self, light: u32) {
        if light < 256 {
            self.pixels.iter_mut().for_each(|p| *p = blend(0, *p, light));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blending_has_both_ends() {
        for (a, b) in [(0x123456, 0xfedcba), (0xffffff, 0), (0, 0xffffff)] {
            assert_eq!(blend(a, b, 0), a);
            assert_eq!(blend(a, b, 256), b);
        }
        assert_eq!(blend(0, 0x808080, 128), 0x404040);
    }

    #[test]
    fn boxes_end_at_the_edges() {
        let mut on = Canvas::new(4, 4);
        for (x, y) in [(-9, 0), (9, 0), (0, -9), (0, 9), (-9, -9), (9, 9)] {
            on.bar(x, y, 5, 5, 1, 256);
        }
        assert_eq!(on.pixels.iter().sum::<u32>(), 0);
        on.bar(-2, -2, 4, 4, 1, 256);
        on.bar(3, 3, 4, 4, 1, 256);
        assert_eq!(on.pixels.iter().sum::<u32>(), 5);
    }

    #[test]
    fn stretching_keeps_the_corners() {
        let mut im = Image::new(2, 2);
        im.data = vec![1, 2, 3, 4];
        let colors = std::array::from_fn(|i| i as u32 * 0x010101);
        let mut on = Canvas::new(9, 9);
        on.stretched(&im, &colors, 1, 1, 7, 7);
        assert_eq!(*on.at(1, 1).unwrap(), 0x010101);
        assert_eq!(*on.at(7, 1).unwrap(), 0x020202);
        assert_eq!(*on.at(7, 7).unwrap(), 0x040404);
        assert_eq!(*on.at(8, 8).unwrap(), 0);
    }
}
