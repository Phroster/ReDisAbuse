//! On the easiest difficulty, a wall that can be shot out glints now and then. Follows
//! `BreakableTerrain.cs` of Disabuse.

use super::paint::noise;
use super::{Frame, Item};
use crate::canvas::Canvas;
use crate::engine::Engine;

/// From one glint to the next, in ticks.
const PERIOD: i64 = 150;
/// When it comes, and how long it lasts.
const START: i64 = 60;
const LIFE: i64 = 22;

/// The place that glints, picked once for each period.
#[derive(Default)]
pub struct Hint {
    period: i64,
    place: Option<(i32, i32)>,
}

/// Whether only a shot opens this. Walls that wait for a switch or the player's step say nothing.
fn waits_for_a_shot(e: &Engine, i: &Item) -> bool {
    let o = &e.objs[i.owner];
    e.type_names[o.otype as usize].starts_with("HIDDEN_WALL") && o.objs.is_empty()
}

/// One bright spot on the nearest of these walls.
fn pick(items: &[Item], frame: &Frame, e: &Engine, tick: i64) -> Option<(i32, i32)> {
    let me = &e.objs[e.focus()?];
    let (x, y) = (me.x * 2, me.y * 2 - 30);
    let middle = |i: &Item| (i.left + i.sprite.w / 2, i.top + i.sprite.h / 2);
    let shows = |(u, v): (i32, i32)| frame.sees((u, v, u, v));
    let wall = items
        .iter()
        .filter(|i| waits_for_a_shot(e, i) && shows(middle(i)))
        .min_by_key(|i| (middle(i).0 - x).abs() + (middle(i).1 - y).abs())?;
    let s = &wall.sprite;
    let mut best = (0, None);
    for v in (4..s.h - 4).step_by(2) {
        for u in (4..s.w - 4).step_by(2) {
            let color = s.pixel(u, v);
            let score = (color >> 8 & 255) as i32 + (60.0 * noise(tick + (v * s.w + u) as i64)) as i32;
            if color != 0 && score > best.0 {
                best = (score, Some((wall.left + u, wall.top + v)));
            }
        }
    }
    best.1
}

impl Hint {
    pub fn draw(&mut self, e: &Engine, items: &[Item], on: &mut Canvas, frame: &Frame, tick: i64) {
        let age = tick % PERIOD - START;
        if !(0..LIFE).contains(&age) || !e.is_easy() {
            return;
        }
        if self.period != tick / PERIOD + 1 {
            *self = Hint { period: tick / PERIOD + 1, place: pick(items, frame, e, tick) };
        }
        let Some((x, y)) = self.place else { return };
        let pulse = if age < 6 { age as f32 / 6.0 } else { (LIFE - age) as f32 / 16.0 };
        let pulse = pulse * pulse;
        let (u, v) = (x - frame.x, y - frame.y);
        on.glow(u, v, 12, 8, 0x9bcfff, 54.0 * pulse);
        on.glow(u, v, 2 + (8.0 * pulse) as i32, 2, 0xc6edff, 154.0 * pulse);
        on.glow(u, v, 2, 2 + (4.0 * pulse) as i32, 0xf4ffff, 125.0 * pulse);
    }
}
