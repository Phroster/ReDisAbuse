//! What the art files hold: tiles with their walkable outline, and the frames of characters.
//! Follows `items.cpp` and `points.cpp`.

use crate::image::{Image, Palette};
use crate::spe::{self, Bytes};

pub const TILE_W: i32 = 30;
pub const TILE_H: i32 = 15;

/// An outline made of straight lines, one point after the other.
#[derive(Clone, Default, Debug)]
pub struct Boundary {
    pub points: Vec<(u8, u8)>,
    /// For each line, which side of it is solid.
    pub inside: Vec<bool>,
}

fn read_points(b: &mut Bytes) -> Vec<(u8, u8)> {
    let n = b.u8() as usize;
    (0..n).map(|_| (b.u8(), b.u8())).collect()
}

impl Boundary {
    fn read(b: &mut Bytes) -> Self {
        Boundary::new(read_points(b), false)
    }

    /// The same outline for the mirrored picture. The points stay: the caller mirrors those.
    fn mirrored(&self) -> Self {
        Boundary::new(self.points.clone(), true)
    }

    /// Finds the solid side of every line by counting the lines beyond it. The two versions differ
    /// in upright lines only.
    fn new(points: Vec<(u8, u8)>, mirrored: bool) -> Self {
        let p: Vec<(i32, i32)> = points.iter().map(|&(x, y)| (x as i32, y as i32)).collect();
        let lines = p.len().saturating_sub(1);
        let mut inside = Vec::with_capacity(lines);
        for i in 0..lines {
            let ((x1, y1), (x2, y2)) = (p[i], p[i + 1]);
            let (mid_x, mid_y) = ((x1 + x2) / 2, (y1 + y2) / 2);
            let (mut left, mut right, mut down) = (false, false, false);
            if y1 == y2 {
                down = true;
            } else if x1 == x2 {
                left = !mirrored;
                right = mirrored;
            } else {
                down = true;
                left = (x1 < x2) == (y1 < y2);
                right = !left;
            }
            let (max_x, min_x, min_y) = (x1.max(x2), x1.min(x2), y1.min(y2));

            let (mut lines_left, mut lines_right, mut lines_down) = (0, 0, 0);
            let mut skip = false;
            for j in 0..lines {
                if std::mem::take(&mut skip) || j == i {
                    continue;
                }
                let ((ax, ay), (bx, by)) = (p[j], p[j + 1]);
                if (mid_x >= ax && mid_x <= bx) || (mid_x >= bx && mid_x <= ax) {
                    if down && ay > min_y && by > min_y {
                        lines_down += 1;
                    }
                    skip = mid_x == bx;
                } else if (mid_y >= ay && mid_y <= by) || (mid_y >= by && mid_y <= ay) {
                    if left && ax < max_x && bx < max_x {
                        lines_left += 1;
                    }
                    if right && ax > min_x && bx > min_x {
                        lines_right += 1;
                    }
                    skip = mid_y == by;
                }
            }
            if !down {
                lines_down = 1;
            }
            if !right {
                lines_right = 1;
            }
            if !left {
                lines_left = 1;
            }
            inside.push(!(lines_left & 1 == 1 && lines_right & 1 == 1 && lines_down & 1 == 1));
        }
        Boundary { points, inside }
    }
}

pub struct ForeTile {
    pub image: Image,
    pub outline: Boundary,
}

impl ForeTile {
    pub fn read(b: &mut Bytes) -> Self {
        let image = Image::read(b);
        // The next tile of an animation and the damage. The original does not use them either.
        (b.u16(), b.u8());
        ForeTile { image, outline: Boundary::read(b) }
    }
}

pub struct BackTile {
    pub image: Image,
}

impl BackTile {
    pub fn read(b: &mut Bytes) -> Self {
        BackTile { image: Image::read(b) }
    }
}

/// One frame of a character, facing both ways.
pub struct Figure {
    pub forward: Image,
    pub backward: Image,
    pub hit_damage: u8,
    /// The column of the character's centre.
    pub x_center: i32,
    /// How far the character moves when this frame starts.
    pub advance: i8,
    pub f_damage: Boundary,
    pub b_damage: Boundary,
    /// The line that hurts others.
    pub hit: Vec<(u8, u8)>,
}

impl Figure {
    pub fn read(b: &mut Bytes, kind: u8) -> Self {
        let forward = Image::read(b);
        let backward = forward.flipped();
        let hit_damage = b.u8();
        let x_center = b.u8() as i32;
        let advance = if kind == spe::CHARACTER {
            read_points(b);
            0
        } else {
            b.u8() as i8
        };
        let f_damage = Boundary::read(b);
        let b_damage = f_damage.mirrored();
        Figure { forward, backward, hit_damage, x_center, advance, f_damage, b_damage, hit: read_points(b) }
    }

    pub fn image(&self, direction: i32) -> &Image {
        if direction > 0 {
            &self.forward
        } else {
            &self.backward
        }
    }

    pub fn damage(&self, direction: i32) -> &Boundary {
        if direction > 0 {
            &self.f_damage
        } else {
            &self.b_damage
        }
    }
}

/// A frame of a particle animation.
pub struct Particles {
    pub parts: Vec<(i16, i16, u8)>,
}

impl Particles {
    pub fn read(b: &mut Bytes) -> Self {
        let n = b.u32().min(100_000);
        Particles { parts: (0..n).map(|_| (b.u16() as i16, b.u16() as i16, b.u8())).collect() }
    }
}

/// Replaces every colour of the game's palette by the nearest match to another palette, which it has too.
pub struct Tint(pub [u8; 256], pub Palette);

impl Tint {
    pub fn read(b: &mut Bytes, palette: &Palette) -> Self {
        let p = Palette::read(b);
        Tint(std::array::from_fn(|i| palette.closest(p.0[i])), p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solid_tile_is_solid_inside() {
        // A floor tile: right along the top, down, back along the bottom, up.
        let b = Boundary::new(vec![(0, 0), (29, 0), (29, 14), (0, 14), (0, 0)], false);
        assert_eq!(b.inside.len(), 4);
        // The top has one line below it, the bottom none.
        assert!(!b.inside[0]);
        assert!(b.inside[2]);
    }
}
