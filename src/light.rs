//! The lights of a level. Follows `light.cpp`; drawing them is the renderer's work.

use crate::engine::Engine;
use crate::object::LightId;

/// A lamp, or a rectangle with its own level of light.
#[derive(Clone, Debug)]
pub struct Light {
    pub id: LightId,
    /// 0 shines all around, 1 to 4 up, down, right and left, 5 to 8 into one corner, 9 is a rectangle.
    pub kind: u8,
    pub x: i32,
    pub y: i32,
    /// Makes the light narrower, or is the width of a rectangle.
    pub xshift: i32,
    pub yshift: i32,
    /// Where the light ends.
    pub outer: i32,
    /// Where it starts to fade, or the light level of a rectangle.
    pub inner: i32,
    /// An object refers to this light.
    pub known: bool,
}

/// The darkest and the brightest light level.
pub const DARK: i32 = 0;
pub const BRIGHT: i32 = 63;

impl Light {
    /// The part of the level that this light can reach: left, top, right and bottom, inclusive.
    pub fn reach(&self) -> (i32, i32, i32, i32) {
        let (x, y) = (self.x, self.y);
        if self.kind == 9 {
            return (x, y, x + self.xshift, y + self.yshift);
        }
        let ox = self.outer >> self.xshift.clamp(0, 31);
        let oy = self.outer >> self.yshift.clamp(0, 31);
        let (left, right) = match self.kind {
            0..=2 => (ox, ox),
            3 | 5 | 8 => (0, ox),
            _ => (ox, 0),
        };
        let (up, down) = match self.kind {
            0 | 3 | 4 => (oy, oy),
            1 | 5 | 6 => (oy, 0),
            _ => (0, oy),
        };
        (x - left, y - up, x + right, y + down)
    }

    /// How fast the light fades, in 1/65536 levels per step of distance.
    pub fn falloff(&self) -> i32 {
        match self.outer - self.inner {
            0 => 0,
            d => ((1 << 16) / d).wrapping_mul(64),
        }
    }
}

impl Engine {
    pub fn light(&self, id: LightId) -> Option<&Light> {
        self.lights.iter().find(|l| l.id == id)
    }

    pub fn light_mut(&mut self, id: LightId) -> Option<&mut Light> {
        self.lights.iter_mut().find(|l| l.id == id)
    }

    /// Makes a light that the scripts can control. It goes to the front of the list.
    #[allow(clippy::too_many_arguments)]
    pub fn add_light(&mut self, kind: i32, x: i32, y: i32, inner: i32, outer: i32, xshift: i32, yshift: i32) -> LightId {
        let light = self.new_light(kind as u8, x, y, inner, outer, xshift, yshift);
        let id = light.id;
        self.lights.insert(0, light);
        id
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_light(&mut self, kind: u8, x: i32, y: i32, inner: i32, outer: i32, xshift: i32, yshift: i32) -> Light {
        self.next_light += 1;
        Light { id: self.next_light, kind, x, y, xshift, yshift, outer, inner, known: false }
    }

    pub fn remove_light(&mut self, id: LightId) {
        let Some(i) = self.lights.iter().position(|l| l.id == id) else { return };
        if self.lights.remove(i).known {
            for o in self.all_objects() {
                self.objs[o].lights.retain(|&l| l != id);
            }
        }
    }
}
