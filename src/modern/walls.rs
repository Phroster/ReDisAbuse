//! Where a level is solid, for light and for everything that flies around. Follows `LevelMap.cs`
//! and the moving parts of `MapDevices.cs` of Disabuse. All places are in pixels of the canvas.

use std::sync::Arc;

use super::art::{Art, Sprite};
use crate::engine::Engine;
use crate::items::{Boundary, TILE_H, TILE_W};
use crate::level::FG_VALUE;
use crate::stage::SCALE;

pub const TILE: (i32, i32) = (TILE_W * SCALE, TILE_H * SCALE);
const AREA: usize = (TILE.0 * TILE.1) as usize;

const SOLID: u8 = 1;
/// The background shows here.
const GLASS: u8 = 2;

/// What each pixel of a tile is like.
type Mask = Box<[u8; AREA]>;

/// The map as it is now.
#[derive(Default)]
pub struct Walls {
    pub w: i32,
    pub h: i32,
    columns: i32,
    /// The map, as the engine has it.
    map: Vec<u16>,
    masks: Vec<Option<Mask>>,
}

/// Fills the closed outline of a tile.
fn fill(outline: &Boundary, mask: &mut Mask) {
    let mut points: Vec<(f32, f32)> = outline.points.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
    match points.first() {
        Some(&first) if points.last() != Some(&first) => points.push(first),
        _ => {}
    }
    for row in 0..TILE.1 {
        let y = (row as f32 + 0.5) * (TILE_H - 1) as f32 / TILE.1 as f32;
        for line in points.windows(2) {
            let ((x1, y1), (x2, y2)) = (line[0], line[1]);
            if (y1 > y) == (y2 > y) {
                continue;
            }
            let edge = x1 + (x2 - x1) * (y - y1) / (y2 - y1);
            for column in 0..TILE.0 {
                if (column as f32 + 0.5) * (TILE_W - 1) as f32 / TILE.0 as f32 >= edge {
                    break;
                }
                mask[(row * TILE.0 + column) as usize] ^= SOLID;
            }
        }
    }
}

impl Walls {
    /// A level with nothing in it.
    #[cfg(test)]
    pub fn open(w: i32, h: i32) -> Walls {
        let columns = w / TILE.0 + 1;
        let map = vec![0; (columns * (h / TILE.1 + 1)) as usize];
        Walls { w, h, columns, map, masks: vec![None] }
    }

    /// Takes over the level's map. Returns whether anything has changed.
    pub fn update(&mut self, e: &Engine, art: &mut Art) -> bool {
        let l = &e.level;
        let same = self.columns == l.fg_w
            && self.map.len() == l.fg.len()
            && self.map.iter().zip(&l.fg).all(|(a, b)| *a == b & FG_VALUE);
        if same {
            return false;
        }
        (self.w, self.h, self.columns) = (l.fg_w * TILE.0, l.fg_h * TILE.1, l.fg_w);
        self.map.clear();
        self.map.extend(l.fg.iter().map(|t| t & FG_VALUE));
        for &t in &self.map {
            let t = t as usize;
            if self.masks.len() <= t {
                self.masks.resize_with(t + 1, || None);
            }
            if t == 0 || self.masks[t].is_some() {
                continue;
            }
            let tile = art.tile(e, t as u16);
            let mut mask: Mask = Box::new([0; AREA]);
            fill(&e.fore_tile(t as u16).outline, &mut mask);
            for (i, m) in mask.iter_mut().enumerate() {
                if !tile.opaque(i as i32 % TILE.0, i as i32 / TILE.0) {
                    *m |= GLASS;
                }
            }
            self.masks[t] = Some(mask);
        }
        true
    }

    #[inline]
    fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return SOLID;
        }
        let (u, v) = (x as u32, y as u32);
        let (tw, th) = (TILE.0 as u32, TILE.1 as u32);
        let t = self.map[(v / th * self.columns as u32 + u / tw) as usize];
        match &self.masks[t as usize] {
            Some(mask) => mask[(v % th * tw + u % tw) as usize],
            None => GLASS,
        }
    }

    /// Nothing gets through here. What is outside the level is solid too.
    #[inline]
    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.at(x, y) & SOLID != 0
    }

    /// The far background shows through the level here.
    #[inline]
    pub fn glass(&self, x: i32, y: i32) -> bool {
        self.at(x, y) & GLASS != 0
    }

    /// The first solid row from here on down.
    pub fn floor_below(&self, x: i32, mut y: i32) -> i32 {
        while y < self.h && !self.solid(x, y) {
            y += 1;
        }
        y
    }

    /// The tile of a square of the map.
    pub fn tile(&self, i: i32, j: i32) -> u16 {
        if i < 0 || j < 0 || i >= self.columns {
            return 0;
        }
        self.map.get((j * self.columns + i) as usize).copied().unwrap_or(0)
    }
}

/// How far light gets into the face of something solid.
const FACE: f32 = 23.0;

/// Something that stops light and everything else, such as a door.
#[derive(Clone)]
pub struct Block {
    pub left: i32,
    pub top: i32,
    pub sprite: Arc<Sprite>,
    /// The part of it that throws a shadow, if any: from the first corner up to the second.
    pub shade: Option<(i32, i32, i32, i32)>,
}

impl Block {
    /// Covers this place.
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.sprite.opaque(x - self.left, y - self.top)
    }

    /// How much of the light of a lamp at (x1, y1) reaches (x2, y2).
    fn lets_through(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> f32 {
        let Some(s) = self.shade else { return 1.0 };
        if x1.max(x2) <= s.0 || x1.min(x2) >= s.2 || y1.max(y2) <= s.1 || y1.min(y2) >= s.3 {
            return 1.0;
        }
        let (dx, dy) = ((x2 - x1) as f32, (y2 - y1) as f32);
        let (mut from, mut to) = (0f32, 1f32);
        for (start, way, low, high) in [(x1, dx, s.0, s.2), (y1, dy, s.1, s.3)] {
            if way == 0.0 {
                continue;
            }
            let (a, b) = ((low - start) as f32 / way, (high - start) as f32 / way);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
        // The longer the way through, the less comes out, so that its edges throw a soft shadow.
        let inside = (to - from).max(0.0) * dx.abs().max(dy.abs());
        (1.0 - inside / FACE).max(0.0)
    }
}

/// Everything that stands in the way and can move.
#[derive(Default)]
pub struct Blocks(pub Vec<Block>);

impl Blocks {
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.0.iter().any(|b| b.covers(x, y))
    }

    /// How much of the light of a lamp at the first place reaches the second.
    pub fn lets_through(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> f32 {
        self.0.iter().map(|b| b.lets_through(x1, y1, x2, y2)).product()
    }

    /// Whether any of them can throw a shadow in the reach of this lamp.
    pub fn near(&self, x: i32, y: i32, rx: i32, ry: i32) -> bool {
        self.0.iter().filter_map(|b| b.shade).any(|s| s.0 <= x + rx && s.2 >= x - rx && s.1 <= y + ry && s.3 >= y - ry)
    }
}

/// Everything that stops what flies around.
#[derive(Clone, Copy)]
pub struct Space<'a> {
    pub walls: &'a Walls,
    pub blocks: &'a Blocks,
}

impl Space<'_> {
    #[inline]
    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.walls.solid(x, y) || self.blocks.covers(x, y)
    }

    /// Whether nothing solid is between two places.
    pub fn clear(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let steps = dx.abs().max(dy.abs()).max(1);
        (0..=steps).step_by(2).all(|i| !self.solid(from.0 + dx * i / steps, from.1 + dy * i / steps))
    }

    /// The way out of the surface next to this place, or zero if there is none.
    pub fn normal(&self, x: i32, y: i32) -> (f32, f32) {
        const NEAR: i32 = 5;
        let (mut nx, mut ny) = (0, 0);
        for dy in -NEAR..=NEAR {
            for dx in -NEAR..=NEAR {
                if dx * dx + dy * dy <= NEAR * NEAR && self.solid(x + dx, y + dy) {
                    (nx, ny) = (nx - dx, ny - dy);
                }
            }
        }
        let length = ((nx * nx + ny * ny) as f32).sqrt();
        if length == 0.0 { (0.0, 0.0) } else { (nx as f32 / length, ny as f32 / length) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(points: &[(u8, u8)]) -> Mask {
        let mut mask: Mask = Box::new([0; AREA]);
        fill(&Boundary { points: points.to_vec(), inside: Vec::new() }, &mut mask);
        mask
    }

    #[test]
    fn a_full_tile_is_solid_everywhere() {
        let m = mask(&[(0, 0), (29, 0), (29, 14), (0, 14), (0, 0)]);
        assert!(m.iter().all(|&m| m == SOLID));
    }

    #[test]
    fn a_ramp_is_solid_below() {
        let m = mask(&[(0, 14), (29, 0), (29, 14), (0, 14)]);
        assert_eq!(m[0], 0);
        assert_eq!(m[AREA - 1], SOLID);
        let solid = m.iter().filter(|&&m| m == SOLID).count();
        assert!((AREA * 2 / 5..AREA * 3 / 5).contains(&solid), "{solid}");
    }

    #[test]
    fn doors_throw_shadows() {
        let sprite = Arc::new(Sprite::default());
        let door = Block { left: 0, top: 0, sprite, shade: Some((100, 0, 130, 100)) };
        assert_eq!(door.lets_through(0, 50, 90, 50), 1.0);
        assert_eq!(door.lets_through(0, 50, 200, 50), 0.0);
        assert_eq!(door.lets_through(0, 150, 200, 150), 1.0);
        // The face of the door is bright.
        assert!(door.lets_through(0, 50, 102, 50) > 0.9);
        assert!(door.lets_through(0, 50, 112, 50) < 0.6);
    }
}
