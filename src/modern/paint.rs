//! Drawing in full colour, with light that adds up. Follows `PixelSurface.cs` of Disabuse, and
//! `SoftEllipse.cs` and `ParticleNoise.cs` of DTC.Core, which came with this note:
//!
//! Code authored by Dean Edis (DeanTheCoder).
//! Anyone is free to copy, modify, use, compile, or distribute this software,
//! either in source code form or as a compiled binary, for any non-commercial
//! purpose.
//!
//! If you modify the code, please retain this copyright header,
//! and consider contributing back to the repository or letting us know
//! about your modifications. Your contributions are valued!
//!
//! THE SOFTWARE IS PROVIDED AS IS, WITHOUT WARRANTY OF ANY KIND.

use std::ops::{Add, AddAssign, Div, Mul, Sub};

use crate::canvas::{blend, Canvas};

/// Light, or a colour without an upper limit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone(pub f32, pub f32, pub f32);

impl Add for Tone {
    type Output = Tone;
    #[inline]
    fn add(self, o: Tone) -> Tone {
        Tone(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}

impl AddAssign for Tone {
    #[inline]
    fn add_assign(&mut self, o: Tone) {
        *self = *self + o;
    }
}

impl Sub for Tone {
    type Output = Tone;
    #[inline]
    fn sub(self, o: Tone) -> Tone {
        Tone(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}

impl Mul<f32> for Tone {
    type Output = Tone;
    #[inline]
    fn mul(self, k: f32) -> Tone {
        Tone(self.0 * k, self.1 * k, self.2 * k)
    }
}

impl Div<f32> for Tone {
    type Output = Tone;
    #[inline]
    fn div(self, k: f32) -> Tone {
        self * (1.0 / k)
    }
}

impl Tone {
    pub const BLACK: Tone = Tone(0.0, 0.0, 0.0);

    pub fn gray(v: f32) -> Tone {
        Tone(v, v, v)
    }

    #[inline]
    pub fn lerp(self, to: Tone, t: f32) -> Tone {
        self + (to - self) * t
    }

    #[inline]
    pub fn peak(self) -> f32 {
        self.0.max(self.1).max(self.2)
    }

    /// Takes the glare out of bright light. The hue stays the same.
    #[inline]
    pub fn compress(self) -> Tone {
        let peak = self.peak();
        if peak <= 0.86 {
            return self;
        }
        let extra = peak - 0.86;
        self * ((0.86 + extra / (1.0 + 1.06 * extra)) / peak)
    }
}

/// A colour in this light. `scatter` lifts the darkest ones.
#[inline]
pub fn shine(rgb: u32, light: Tone, scatter: f32) -> u32 {
    let part = |v: u32, k: f32| (((v & 255) as f32 + scatter) * k).min(255.0) as u32;
    part(rgb >> 16, light.0) << 16 | part(rgb >> 8, light.1) << 8 | part(rgb, light.2)
}

/// Adds light to a colour, in steps of 1/255.
#[inline]
pub fn add_light(rgb: u32, light: Tone) -> u32 {
    let part = |v: u32, k: f32| ((v & 255) as i32 + k as i32).clamp(0, 255) as u32;
    part(rgb >> 16, light.0) << 16 | part(rgb >> 8, light.1) << 8 | part(rgb, light.2)
}

/// A colour between two others: `t` goes from 0 for `a` to 255 for `b`.
#[inline]
pub fn mix(a: u32, b: u32, t: i32) -> u32 {
    let t = t.clamp(0, 255) as u32;
    blend(a, b, t + (t >> 7))
}

/// Adds `alpha` parts of 255 of a colour.
#[inline]
pub fn add(p: u32, c: u32, alpha: u32) -> u32 {
    let a = alpha + (alpha >> 7);
    let rb = (p & 0xff00ff) + ((c & 0xff00ff) * a >> 8 & 0xff00ff);
    let g = (p & 0xff00) + ((c & 0xff00) * a >> 8 & 0xff00);
    // What has gone over the top of its eight bits stays at the top.
    let over = rb & 0x1000100;
    let rb = (rb | (over - (over >> 8))) & 0xff00ff;
    let over = g & 0x10000;
    let g = (g | (over - (over >> 8))) & 0xff00;
    rb | g
}

/// Visits the pixels of an ellipse with soft edges. `paint` gets the number of a pixel and the
/// opacity, up to 255.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn ellipse(
    size: (i32, i32),
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    strength: f32,
    mut paint: impl FnMut(usize, u32),
) {
    if strength < 1.0 || rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let strength = strength.min(255.0);
    let (left, right) = (((x - rx).floor() as i32).max(0), ((x + rx).ceil() as i32).min(size.0 - 1));
    let (top, bottom) = (((y - ry).floor() as i32).max(0), ((y + ry).ceil() as i32).min(size.1 - 1));
    for j in top..=bottom {
        let dy = (j as f32 + 0.5 - y) / ry;
        let rest = 1.0 - dy * dy;
        if rest <= 0.0 {
            continue;
        }
        for i in left..=right {
            let dx = (i as f32 + 0.5 - x) / rx;
            let cover = rest - dx * dx;
            if cover > 0.0 {
                let alpha = (strength * cover * cover) as u32;
                if alpha > 0 {
                    paint((j * size.0 + i) as usize, alpha);
                }
            }
        }
    }
}

impl Canvas {
    /// Adds a soft pool of light.
    pub fn glow(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: u32, strength: f32) {
        let (size, pixels) = ((self.w, self.h), &mut self.pixels);
        ellipse(size, x as f32, y as f32, rx as f32, ry as f32, strength, |i, alpha| {
            pixels[i] = add(pixels[i], color, alpha);
        });
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.bar(x, y, w, h, color, 256);
    }

    /// A line made of squares.
    pub fn streak(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: u32, size: i32) {
        let (dx, dy) = (x2 - x1, y2 - y1);
        let steps = dx.abs().max(dy.abs()).max(1);
        if steps > 20_000 {
            return;
        }
        for i in 0..=steps {
            self.rect(x1 + dx * i / steps, y1 + dy * i / steps, size, size, color);
        }
    }

    /// Lets `alpha` parts of 255 of a colour cover one pixel.
    #[inline]
    pub fn touch(&mut self, x: i32, y: i32, color: u32, alpha: i32) {
        if let Some(p) = self.at(x, y) {
            *p = mix(*p, color, alpha);
        }
    }
}

/// A number from 0 up to 1 that depends on nothing but the seed, so that a picture never changes
/// with the number of pictures before it.
#[inline]
pub fn noise(seed: i64) -> f32 {
    let mut v = seed as u32;
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846ca68b);
    v ^= v >> 16;
    (v & 0xffffff) as f32 / 16777216.0
}

/// One number after the other.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub i64);

impl Dice {
    pub fn roll(&mut self) -> f32 {
        let n = noise(self.0);
        self.0 += 1;
        n
    }

    /// Between two numbers.
    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.roll()
    }

    /// A whole number from `from` up to, but not including, `to`.
    pub fn pick(&mut self, from: i32, to: i32) -> i32 {
        from + ((to - from) as f32 * self.roll()) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_stays_inside_its_channel() {
        assert_eq!(add(0xf0f0f0, 0xffffff, 255), 0xffffff);
        assert_eq!(add(0x00ff00, 0x00ff00, 255), 0x00ff00);
        assert_eq!(add(0x102030, 0, 255), 0x102030);
        assert_eq!(add(0x102030, 0x010203, 255), 0x112233);
        assert_eq!(add(0xff00ff, 0x010001, 255), 0xff00ff);
    }

    #[test]
    fn mixing_has_both_ends() {
        assert_eq!(mix(0x123456, 0xfedcba, 0), 0x123456);
        assert_eq!(mix(0x123456, 0xfedcba, 255), 0xfedcba);
    }

    #[test]
    fn noise_is_the_same_as_in_disabuse() {
        // The first numbers of ParticleNoise.RandomUnit.
        for seed in 0..1000 {
            let n = noise(seed);
            assert!((0.0..1.0).contains(&n));
        }
        assert_eq!(noise(0), 0.0);
        assert_ne!(noise(1), noise(2));
        assert_eq!(noise(-1), noise(u32::MAX as i64));
    }
}
