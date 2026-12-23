//! Small movements that the original's pictures leave out: boots and claws that stay where they were
//! put down, ants that breathe while they wait, and pods that swing under the ceiling. Follows
//! `FootPlant.cs`, `AntIdle.cs` and `CocoonMotion.cs` of Disabuse.

use std::f32::consts::TAU;

use super::art::{Sprite, OPAQUE};
use super::paint::{mix, noise};
use super::walls::Space;

/// Makes a picture out of another one, with room around it: at both sides, above and below. `pixel`
/// gets places in the old picture, which can be outside of it.
fn redrawn(s: &Sprite, side: i32, above: i32, below: i32, pixel: impl Fn(i32, i32) -> u32) -> Sprite {
    let mut pixels = Vec::with_capacity(((s.w + 2 * side) * (s.h + above + below)) as usize);
    for y in -above..s.h + below {
        pixels.extend((-side..s.w + side).map(|x| pixel(x, y)));
    }
    Sprite::new(s.w + 2 * side, s.h + above + below, pixels)
}

// ---- feet --------------------------------------------------------------------------------------

/// Moves the feet of a picture to the side and lets the legs follow, up to `depth` rows above them.
/// The new picture starts as much further left as the feet have moved.
pub fn planted(s: &Sprite, offset: i32, depth: i32, ceiling: bool) -> Sprite {
    redrawn(s, offset.abs(), 0, 0, |x, y| {
        let distance = if ceiling { y } else { s.h - 1 - y };
        let share = ((depth - distance) as f32 / (depth - 6) as f32).clamp(0.0, 1.0);
        s.pixel(x - (offset as f32 * share).round() as i32, y)
    })
}

// ---- ants that wait ----------------------------------------------------------------------------

const BREATH: [i32; 8] = [0, 1, 2, 3, 3, 2, 1, 0];
const TWITCH: [i32; 9] = [1, 2, 3, 2, 1, 0, -1, -2, -1];
/// The only picture of an ant that stands still, in pixels of the canvas.
const IDLE: (i32, i32) = (96, 58);
/// How much wider the picture gets at each side.
pub const IDLE_MARGIN: i32 = 6;

/// An ant that stands still lifts its chest, nods, and flicks its tail now and then. Each has its
/// own rhythm. Gives nothing for other pictures.
pub fn breathing(s: &Sprite, mirrored: bool, id: i64, tick: i64) -> Option<Sprite> {
    if (s.w, s.h) != IDLE {
        return None;
    }
    let phase = BREATH[((tick + id * 37) / (8 + id % 4) % 8) as usize];
    let flick = (tick + id * 71) % (128 + id * 13 % 89) / 3;
    let tail = 2 * TWITCH.get(flick as usize).copied().unwrap_or(0);
    let turn = |x: i32| if mirrored { s.w - 1 - x } else { x };
    Some(redrawn(s, IDLE_MARGIN, 0, 0, |x, y| {
        let x = turn(x);
        // The chest ends at row 32. The movement tapers off through the hips, above the claws.
        let weight = ((42 - y) as f32 / 10.0).clamp(0.0, 1.0);
        let dip = if phase == 3 { ((x - 48) as f32 / 12.0).clamp(0.0, 1.0) } else { 0.0 };
        let row = y - (weight * (phase.min(2) as f32 + dip)).round() as i32;
        // The tail stands clear of the body above row 24.
        let bent = x < 24 && row < 24;
        let shift = if bent { (tail as f32 * (24 - row) as f32 / 24.0).round() as i32 } else { 0 };
        s.pixel(turn(x - shift), row)
    }))
}

// ---- pods --------------------------------------------------------------------------------------

/// The shell hangs on a neck. Its picture goes on for 20 empty rows below.
const NECK: i32 = 60;
const BODY: i32 = 40;
/// How long an ant takes to unfold when the pod opens, in ticks.
const UNFOLD: i64 = 8;

/// A pod with an ant in it: a short pendulum that comes to rest again.
pub struct Pod {
    x: i32,
    y: i32,
    phase: f32,
    rate: f32,
    angle: f32,
    speed: f32,
    /// When it opened.
    pub opened: Option<i64>,
}

impl Pod {
    /// (x, y) is the place of the object.
    pub fn new(x: i32, y: i32) -> Pod {
        let y = y - BODY;
        // Two ants can share one pod. They must draw it in the same way.
        let seed = x as i64 + y as i64 * 8192;
        let (phase, rate) = (noise(seed) * TAU, 0.86 + 0.28 * noise(seed + 1));
        Pod { x, y, phase, rate, angle: 0.0, speed: 0.0, opened: None }
    }

    /// Whether this is the pod of an ant at (x, y).
    pub fn belongs(&self, x: i32, y: i32) -> bool {
        (self.x - x).abs() < 60 && (self.y + BODY - y).abs() < 60
    }

    /// The player stirs the air. `speed` is how fast they run, 1 for the usual.
    pub fn update(&mut self, space: &Space, me: (i32, i32), speed: f32) {
        let (dx, dy) = ((me.0 - self.x) as f32 / 52.0, (me.1 - 30 - self.y) as f32 / 245.0);
        if speed > 0.0 && dx.abs() < 1.0 && dy > 0.0 && dy < 1.0 && space.clear((me.0, me.1 - 30), (self.x, self.y)) {
            let wake = (1.0 - dx * dx) * (1.0 - dy * dy);
            self.speed += 0.0023 * speed * wake * wake;
        }
        if self.speed.abs() < 0.0001 && self.angle.abs() < 0.001 {
            (self.angle, self.speed) = (0.0, 0.0);
            return;
        }
        self.speed = (self.speed - self.angle * 0.011 * self.rate) * 0.953;
        self.angle = (self.angle + self.speed).clamp(-0.32, 0.32);
    }

    /// An explosion pushes it away.
    pub fn blast(&mut self, space: &Space, x: i32, y: i32, strength: f32) {
        let (dx, dy) = (self.x - x, self.y - y);
        let falloff = 1.0 - (dx * dx + dy * dy) as f32 / (240.0 * 240.0);
        if falloff > 0.0 && space.clear((x, y), (self.x, self.y)) {
            let impulse = 0.05 * strength * falloff * if dx < 0 { -1.0 } else { 1.0 };
            self.speed = (self.speed + impulse).clamp(-0.05, 0.05);
        }
    }

    /// How far it has opened, from 0 to 1, until the ant is out.
    pub fn opening(&self, tick: i64) -> Option<f32> {
        match self.opened {
            None => Some(0.0),
            Some(start) => Some((tick - start) as f32 / UNFOLD as f32).filter(|o| (0.0..1.0).contains(o)),
        }
    }

    /// The picture as it hangs right now, and how far its corner is from that of `s`. `x` is the column
    /// of the neck in `s`. What is in the ceiling does not show.
    pub fn picture(&self, s: &Sprite, x: i32, space: &Space, tick: i64) -> (Sprite, i32, i32) {
        let opening = self.opening(tick).unwrap_or(1.0);
        let (sin, cos) = (self.angle * (1.0 - opening)).sin_cos();
        let phase = self.phase + tick as f32 * 0.0225 * self.rate;
        let stir = (phase * 1.7 + self.phase).sin();
        let pulse = 0.5 + 0.5 * (phase * 2.3 + stir).sin();
        let (cx, cy) = (15.0 + 4.0 * (phase + 0.6 * stir).sin(), 26.0 + 5.0 * (phase * 1.3).cos());
        let neck = s.h - NECK;
        let side = (NECK as f32 * sin.abs()).ceil() as i32 + 1;
        let above = (8 - neck).max(0);
        let picture = redrawn(s, side, above, 6, |i, j| {
            let (dx, dy) = ((i - x) as f32, (j - neck) as f32);
            let u = x + (dx * cos - dy * sin).round() as i32;
            let v = neck + (dy * cos + dx * sin).round() as i32;
            let p = s.pixel(u, v);
            if p == 0 || space.solid(self.x + i - x, self.y + BODY + j - s.h) {
                return 0;
            }
            if opening > 0.0 {
                return p;
            }
            // Two dark shapes move under the shell. The neck, the rim and the highlights stay visible.
            let (a, b) = (u as f32 - cx, v as f32 - cy);
            let body = 1.0 - a * a / 84.0 - b * b / (80.0 + pulse * 70.0);
            let (c, d) = (a - stir * 5.0, b + 8.0);
            let limb = 1.0 - c * c / 19.0 - d * d / 65.0;
            let shade = body.max(limb * 0.82).max(0.0);
            mix(p & !OPAQUE, 0x090312, (shade * (48.0 + 120.0 * pulse)) as i32) | OPAQUE
        });
        (picture, -side, -above)
    }
}

#[cfg(test)]
mod tests {
    use super::super::walls::{Blocks, Walls};
    use super::*;

    fn bar(w: i32, h: i32) -> Sprite {
        Sprite::new(w, h, (0..w * h).map(|i| (i as u32 + 1) | OPAQUE).collect())
    }

    #[test]
    fn feet_move_and_hips_stay() {
        let s = bar(10, 40);
        let p = planted(&s, 4, 30, false);
        assert_eq!((p.w, p.h), (18, 40));
        // The hips are where they were, and the feet are four pixels further right.
        assert_eq!(p.pixel(4, 5), s.pixel(0, 5));
        assert_eq!(p.pixel(4 + 4, 39), s.pixel(0, 39));
        let up = planted(&s, -4, 18, true);
        assert_eq!(up.pixel(0, 0), s.pixel(0, 0));
        assert_eq!(up.pixel(4, 39), s.pixel(0, 39));
    }

    #[test]
    fn claws_stay_while_an_ant_breathes() {
        let s = bar(IDLE.0, IDLE.1);
        assert!(breathing(&bar(10, 10), false, 1, 0).is_none());
        for tick in 0..300 {
            for mirrored in [false, true] {
                let p = breathing(&s, mirrored, 5, tick).unwrap();
                for x in 0..s.w {
                    assert_eq!(p.pixel(x + IDLE_MARGIN, 50), s.pixel(x, 50));
                }
            }
        }
    }

    #[test]
    fn a_pod_swings_and_comes_to_rest() {
        let (walls, blocks) = (Walls::open(2000, 2000), Blocks::default());
        let space = Space { walls: &walls, blocks: &blocks };
        let mut pod = Pod::new(1000, 500);
        pod.blast(&space, 900, 460, 1.0);
        pod.update(&space, (0, 0), 0.0);
        assert!(pod.angle > 0.0);
        (0..600).for_each(|_| pod.update(&space, (0, 0), 0.0));
        assert_eq!((pod.angle, pod.speed), (0.0, 0.0));
        // Somebody who runs below moves it too.
        (0..20).for_each(|i| pod.update(&space, (960 + 4 * i, 600), 1.0));
        assert!(pod.angle != 0.0);
    }
}
