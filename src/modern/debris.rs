//! Chips that fly off walls and boulders. Follows `WallDebris.cs` of Disabuse.

use super::art::Sprite;
use super::lighting::Lighting;
use super::paint::{mix, Dice};
use super::smoke::Puff;
use super::walls::Space;
use super::Frame;
use crate::canvas::Canvas;

const LIFE: i32 = 75;

struct Chip {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    size: i32,
    color: u32,
    /// How long it glows.
    hot: i32,
}

pub struct Debris {
    chips: Vec<Chip>,
    age: i32,
}

impl Debris {
    /// Breaks pieces out of a picture. `direction` is the side to which they fly, or zero for both.
    /// Adds the dust that goes with it.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        space: &Space,
        (x, y): (i32, i32),
        tick: i64,
        direction: i32,
        many: bool,
        from: &Sprite,
        hot: bool,
        smoke: &mut Vec<Puff>,
    ) -> Debris {
        let mut dice = Dice(x as i64 * 7 + 71 * y as i64 + tick * 397);
        let side = direction as f32;
        let mut chips = Vec::new();
        for _ in 0..if many { 18 } else { 7 } {
            let sample = from.pixel(dice.pick(0, from.w.max(1)), dice.pick(0, from.h.max(1))) & 0xffffff;
            let color = mix(sample, 0xc9c2b4, dice.pick(55, 167));
            let mut dx = if direction == 0 { dice.range(-3.0, 3.0) } else { side * dice.range(1.0, 5.0) };
            let mut dy = dice.range(-3.0, 1.0);
            let (mut cx, cy) = ((x + dice.pick(-6, 7)) as f32, (y + dice.pick(-14, 15)) as f32);
            let size = dice.pick(2, 6);
            let mut glow = 0;
            if hot && space.walls.solid(cx as i32, cy as i32) {
                // Start in the open, so that the wall does not hold them back.
                let way = if space.walls.solid(x + 40, y) { -1 } else { 1 };
                if !space.walls.solid(x + way * 40, y) {
                    cx += (way * 40) as f32;
                    dx = way as f32 * dx.abs();
                }
            }
            if hot && size <= 3 {
                glow = 42 + (dice.roll() * 32.0) as i32;
                dx *= 1.65;
                dy = dy * 2.0 - 1.0;
            }
            chips.push(Chip { x: cx, y: cy, dx, dy, size, color, hot: glow });
        }
        for _ in 0..if many { 8 } else { 3 } {
            smoke.push(Puff {
                x: (x + dice.pick(-9, 10)) as f32,
                y: (y + dice.pick(-17, 18)) as f32,
                tick,
                life: dice.pick(35, 68) as i64,
                drift: side * dice.range(24.0, 65.0) + dice.range(-25.0, 25.0),
                scale: 0.9 + dice.roll(),
                opacity: 0.25 + dice.roll() * 0.25,
                soot: dice.roll() * 0.55,
            });
        }
        Debris { chips, age: 0 }
    }

    /// Returns whether there is anything left of it.
    pub fn update(&mut self, space: &Space) -> bool {
        let blocked = |x: f32, y: f32| space.solid(x as i32, y as i32);
        for c in &mut self.chips {
            c.dy = (c.dy + 0.25).min(10.0);
            if blocked(c.x + c.dx, c.y) {
                c.dx *= -0.35;
            }
            c.x += c.dx;
            if c.dy > 0.0 && blocked(c.x, c.y + c.dy) {
                c.dy = if c.dy > 2.0 { -c.dy * 0.33 } else { 0.0 };
                c.dx *= 0.55;
            } else {
                c.y += c.dy;
            }
        }
        self.age += 1;
        self.age < LIFE
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, light: &Lighting) {
        let alpha = ((LIFE - self.age) * 12).min(255);
        for c in &self.chips {
            let (x, y) = (c.x as i32 - frame.x, c.y as i32 - frame.y);
            if x < 0 || y < 0 || x >= on.w || y >= on.h {
                continue;
            }
            let mut color = light.on_smoke(c.x as i32, c.y as i32, c.color);
            if self.age < c.hot {
                let heat = 1.0 - self.age as f32 / c.hot as f32;
                let ember = mix(0xff4105, 0xffec85, (heat * 255.0) as i32);
                color = mix(color, ember, (heat * 945.0) as i32);
                on.glow(x, y, 9, 7, 0xff610d, heat * 133.0);
            }
            for j in 0..if c.size > 3 { 4 } else { 2 } {
                for i in j / 2..c.size - j / 2 {
                    on.touch(x + i, y + j, color, alpha);
                }
            }
        }
    }
}
