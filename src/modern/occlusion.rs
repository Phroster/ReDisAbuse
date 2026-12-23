//! Corners and the surroundings of everything that stands in front of a wall get less of the light
//! that comes from nowhere in particular. Follows `AmbientOcclusion.cs` of Disabuse.

use super::art::Sprite;
use super::lamps::STEP;
use super::walls::Walls;
use super::Frame;

/// How far around the screen things still count, in steps of the light.
const BORDER: i32 = 4;
/// What the darkest corner loses.
const LIMIT: f32 = 0.40;

#[derive(Default)]
pub struct Occlusion {
    /// For the whole level: how much the walls near each point take away.
    walls: Vec<u8>,
    wall_columns: i32,
    /// What stands in front of the walls, on the screen and a little around it.
    things: Vec<u8>,
    blurred: Vec<u8>,
    work: Vec<u8>,
    any: bool,
    amount: Vec<f32>,
    pub columns: i32,
    pub rows: i32,
    pub left: i32,
    pub top: i32,
}

/// Averages each row and turns the picture on its side.
fn blur_rows(from: &[u8], to: &mut [u8], w: usize, h: usize, radius: usize) {
    let size = 2 * radius as u32 + 1;
    for j in 0..h {
        let row = &from[j * w..(j + 1) * w];
        let mut sum: u32 = row.iter().take(radius).map(|&v| v as u32).sum();
        for i in 0..w {
            if i + radius < w {
                sum += row[i + radius] as u32;
            }
            if i > radius {
                sum -= row[i - radius - 1] as u32;
            }
            to[i * h + j] = ((sum + radius as u32) / size) as u8;
        }
    }
}

/// Two soft passes in both directions.
fn blur(from: &[u8], to: &mut [u8], work: &mut [u8], w: usize, radius: usize) {
    let h = from.len() / w;
    blur_rows(from, work, w, h, radius);
    blur_rows(work, to, h, w, radius);
    blur_rows(to, work, w, h, radius);
    blur_rows(work, to, h, w, radius);
}

impl Occlusion {
    /// Looks at the walls of a level.
    pub fn enter(&mut self, walls: &Walls) {
        let (w, h) = (walls.w / STEP + 2, walls.h / STEP + 2);
        self.wall_columns = w;
        let places = || (0..h).flat_map(|j| (0..w).map(move |i| (i * STEP, j * STEP)));
        let solid: Vec<u8> = places().map(|(x, y)| if walls.solid(x, y) { 255 } else { 0 }).collect();
        self.walls = vec![0; solid.len()];
        blur(&solid, &mut self.walls, &mut vec![0; solid.len()], w as usize, 3);
        // Only the wall at the back gets this shadow, never the far background.
        for ((n, s), (x, y)) in self.walls.iter_mut().zip(&solid).zip(places()) {
            if *s != 0 || *n != 0 && walls.glass(x, y) {
                *n = 0;
            }
        }
    }

    fn pitch(&self) -> i32 {
        self.columns + 2 * BORDER
    }

    pub fn begin(&mut self, frame: &Frame) {
        (self.left, self.top) = (frame.x.div_euclid(STEP) * STEP, frame.y.div_euclid(STEP) * STEP);
        (self.columns, self.rows) = ((frame.w + STEP - 1) / STEP + 2, (frame.h + STEP - 1) / STEP + 2);
        let size = (self.pitch() * (self.rows + 2 * BORDER)) as usize;
        self.things.clear();
        self.things.resize(size, 0);
        self.blurred.resize(size, 0);
        self.work.resize(size, 0);
        self.amount.resize((self.columns * self.rows) as usize, 0.0);
        self.any = false;
    }

    /// Something hangs or stands in front of the wall here.
    pub fn add(&mut self, sprite: &Sprite, left: i32, top: i32) {
        let (pitch, rows) = (self.pitch(), self.rows + 2 * BORDER);
        let (x, y) = (left - self.left + BORDER * STEP, top - self.top + BORDER * STEP);
        let up = |v: i32| (v + STEP - 1).div_euclid(STEP).max(0);
        for j in up(y)..up(y + sprite.h).min(rows) {
            for i in up(x)..up(x + sprite.w).min(pitch) {
                if sprite.opaque(i * STEP - x, j * STEP - y) {
                    self.things[(j * pitch + i) as usize] = 255;
                    self.any = true;
                }
            }
        }
    }

    /// Call this when everything is there.
    pub fn finish(&mut self) {
        let pitch = self.pitch();
        if self.any {
            blur(&self.things, &mut self.blurred, &mut self.work, pitch as usize, 2);
        }
        for j in 0..self.rows {
            for i in 0..self.columns {
                let (u, v) = (self.left / STEP + i, self.top / STEP + j);
                let mut sum = match u >= 0 && v >= 0 && u < self.wall_columns {
                    true => self.walls.get((v * self.wall_columns + u) as usize).map_or(0, |&n| n as i32),
                    false => 0,
                };
                let thing = ((j + BORDER) * pitch + i + BORDER) as usize;
                if self.any {
                    sum = if self.things[thing] != 0 { 0 } else { sum + self.blurred[thing] as i32 };
                }
                // A straight edge fills a little less than half of the neighbourhood.
                self.amount[(j * self.columns + i) as usize] = LIMIT * (sum as f32 / 108.0).min(1.0);
            }
        }
    }

    /// Darkens the floor under somebody's feet. `slope` is how much the floor falls per step.
    pub fn contact(&mut self, x: i32, y: i32, slope: f32) {
        let (u, v) = ((x - self.left) as f32 / STEP as f32, (y - self.top) as f32 / STEP as f32);
        for i in (u as i32 - 6).max(0)..=(u as i32 + 6).min(self.columns - 1) {
            let floor = v + (i as f32 - u) * slope;
            let dx = (i as f32 - u) / 6.0;
            for j in (floor as i32 - 2).max(0)..=(floor as i32 + 2).min(self.rows - 1) {
                let dy = (j as f32 - floor) / 2.0;
                let weight = (1.0 - dx * dx - dy * dy).max(0.0);
                let amount = &mut self.amount[(j * self.columns + i) as usize];
                *amount = amount.max(LIMIT * weight * weight);
            }
        }
    }

    /// Darkens the wall softly behind something that hangs on it. (x, y) is its middle.
    pub fn attachment(&mut self, x: i32, y: i32, radius: i32, height: i32, alpha: i32) {
        let size = STEP as f32;
        let (u, v) = ((x - self.left) as f32 / size, (y + 4 - self.top) as f32 / size);
        let (rx, ry) = ((radius + 16) as f32 / size, (height + 16) as f32 / size);
        for j in ((v - ry) as i32).max(0)..=((v + ry).floor() as i32).min(self.rows - 1) {
            for i in ((u - rx) as i32).max(0)..=((u + rx).floor() as i32).min(self.columns - 1) {
                let (dx, dy) = ((i as f32 - u) / rx, (j as f32 - v) / ry);
                let weight = (2.0 * (1.0 - dx * dx - dy * dy)).clamp(0.0, 1.0);
                let amount = &mut self.amount[(j * self.columns + i) as usize];
                *amount = amount.max(LIMIT * weight * alpha as f32 / 255.0);
            }
        }
    }

    /// How much of the light gets to this point of the grid.
    #[inline]
    pub fn lets_through(&self, i: usize) -> f32 {
        1.0 - self.amount[i]
    }

    /// Whether the far background shows here, with nothing in front of it. The place is relative to
    /// the corner of the grid.
    #[inline]
    pub fn open(&self, walls: &Walls, x: i32, y: i32) -> bool {
        if self.any && self.things[((y / STEP + BORDER) * self.pitch() + x / STEP + BORDER) as usize] != 0 {
            return false;
        }
        walls.glass(self.left + x, self.top + y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blurring_keeps_an_even_area() {
        let (w, h) = (40, 30);
        let from = vec![200; w * h];
        let (mut to, mut work) = (vec![0; w * h], vec![0; w * h]);
        blur(&from, &mut to, &mut work, w, 3);
        assert_eq!(to[15 * w + 20], 200);
        assert!(to[0] < 200);
    }
}
