//! Small capital letters for the status bar and the level report. Follows `PixelFont.cs` of DTC.Core
//! by Dean Edis, whose note stands in `paint.rs`.

use super::paint::mix;
use crate::canvas::Canvas;

const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-/:";
/// Five rows of four dots for each letter, from the top left one down.
const DOTS: [u32; 39] = [
    0x699f9, 0xe9e9e, 0x78887, 0xe999e, 0xf8e8f, 0xf8e88, 0x78b97, 0x99f99, 0xe444e, 0x71196, 0x9aca9, 0x8888f,
    0x9ff99, 0x9db99, 0x69996, 0xe9e88, 0x699b7, 0xe9ea9, 0x78e1e, 0xe4444, 0x99996, 0x99964, 0x99ff9, 0x99699,
    0x99644, 0xf124f, 0x69996, 0x4c44e, 0xe168f, 0xe161e, 0x99f11, 0xf8e1e, 0x68e96, 0xf1244, 0x69696, 0x69716,
    0x00e00, 0x11248, 0x04040,
];
const W: i32 = 4;
const H: i32 = 5;

pub fn width(text: &str, size: i32) -> i32 {
    text.chars().count() as i32 * (W + 1) * size
}

impl Canvas {
    /// Writes in capital letters with dots of this size. `alpha` goes up to 255. It leaves out
    /// what it has no letter for.
    #[allow(clippy::too_many_arguments)]
    pub fn letters(&mut self, x: i32, y: i32, text: &str, size: i32, color: u32, alpha: i32) {
        if alpha <= 0 {
            return;
        }
        for (i, c) in text.chars().enumerate() {
            let Some(n) = LETTERS.find(c) else { continue };
            let left = x + i as i32 * (W + 1) * size;
            for bit in (0..W * H).filter(|bit| DOTS[n] >> (W * H - 1 - bit) & 1 != 0) {
                let (u, v) = (left + bit % W * size, y + bit / W * size);
                for j in v..v + size {
                    for i in u..u + size {
                        if let Some(p) = self.at(i, j) {
                            *p = mix(*p, color, alpha);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_its_dots() {
        assert_eq!(LETTERS.len(), DOTS.len());
        let mut on = Canvas::new(9, 5);
        on.letters(0, 0, "I1", 1, 1, 255);
        let row = |y: usize| on.pixels[y * 9..][..9].to_vec();
        assert_eq!(row(0), [1, 1, 1, 0, 0, 0, 1, 0, 0]);
        assert_eq!(row(4), [1, 1, 1, 0, 0, 1, 1, 1, 0]);
    }
}
