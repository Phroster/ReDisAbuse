//! Steam that rises from grilles in the floor and rolls around everything that moves through it.
//! Follows `SteamVent.cs` and `SteamFlow.cs` of Disabuse.

use super::lighting::Lighting;
use super::paint::{mix, noise};
use super::walls::{Space, Walls, TILE};
use super::{Frame, INSET};
use crate::canvas::Canvas;
use crate::engine::Engine;
use crate::light::Light;
use crate::stage::SCALE;

const W: usize = 49;
const H: usize = 32;
const CELL: i32 = 4;
const MID: usize = W / 2;

/// Speed to the right and up, and how much steam there is.
type Gas = [f32; 3];

fn lerp(a: Gas, b: Gas, t: f32) -> Gas {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// What somebody or something does to the air.
#[derive(Clone, Copy, Debug)]
pub struct Wake {
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub shot: bool,
}

pub struct Vent {
    /// The middle of the grille, in pixels of the canvas.
    pub x: i32,
    pub y: i32,
    field: Vec<Gas>,
    next: Vec<Gas>,
    work: Vec<f32>,
    pressure: Vec<f32>,
    phase: f32,
    active: bool,
    gust_tick: i64,
    gust: f32,
}

/// Finds the place for a grille below a lamp that shines up out of a flat floor.
pub fn locate(e: &Engine, walls: &Walls, l: &Light) -> Option<(i32, i32)> {
    let (lx, ly) = (l.x * SCALE, l.y * SCALE);
    if l.kind != 1 || l.outer <= l.inner || !walls.solid(lx, ly) {
        return None;
    }
    let left = lx.div_euclid(TILE.0) * TILE.0;
    let x = lx.clamp(left + 18, left + TILE.0 - 18);
    let mut floor = ly;
    while floor > ly - TILE.1 && walls.solid(x, floor - 1) {
        floor -= 1;
    }
    let flat = (-16..=16).step_by(8).all(|d| walls.solid(x + d, floor) && !walls.solid(x + d, floor - 1));
    if !flat {
        return None;
    }
    // These already have a machine of their own, or something that moves over them.
    let taken = e.all_objects().into_iter().any(|id| {
        let o = &e.objs[id];
        let (dx, dy) = ((o.x * SCALE - x).abs(), (o.y * SCALE - floor).abs());
        match &*e.type_names[o.otype as usize] {
            "TELE2" | "NEXT_LEVEL" | "FORCE_FIELD" | "LAVA" | "SPRING" | "PUSHER" | "CONC" => dx < 48 && dy < 48,
            n if n.starts_with("TRAP_DOOR") || n == "BLOCK" => dx < 72 && dy < 48,
            // A platform goes to and fro between two places.
            n if n.starts_with("SMART_PLAT") => {
                dx < 80 || o.objs.iter().any(|&t| (e.objs[t].x * SCALE - x).abs() < 80)
            }
            _ => false,
        }
    });
    (!taken).then_some((x, floor + INSET))
}

impl Vent {
    pub fn new(x: i32, y: i32) -> Vent {
        Vent {
            x,
            y,
            field: vec![[0.0; 3]; W * H],
            next: vec![[0.0; 3]; W * H],
            work: vec![0.0; W * H],
            pressure: vec![0.0; W * H],
            phase: noise((x + 8192 * y) as i64) * std::f32::consts::TAU,
            active: false,
            gust_tick: i64::MIN / 2,
            gust: 0.0,
        }
    }

    /// A door opens, or somebody arrives out of nowhere. The air moves away from there.
    pub fn blow(&mut self, x: i32, y: i32, tick: i64) {
        let dx = self.x - x;
        if dx.abs() < 320 && (y - self.y).abs() <= 88 {
            self.gust_tick = tick + dx.abs() as i64 / 14;
            self.gust = dx.signum() as f32 * (1.0 - dx.abs() as f32 / 420.0);
        }
    }

    /// Moves the steam by one tick. `fan` is how much a ventilator pulls it to the side.
    pub fn update(&mut self, frame: &Frame, tick: i64, wakes: &[Wake], fan: f32) {
        let (u, v) = (self.x - frame.x, self.y - frame.y);
        if u < -144 || u > frame.w + 144 || v < -48 || v > frame.h + 180 {
            self.active = false;
            return;
        }
        if !self.active {
            // Somebody has just come here. The column is already there.
            self.active = true;
            self.gust = 0.0;
            self.pressure.fill(0.0);
            self.field.fill([0.0; 3]);
            self.next.fill([0.0; 3]);
            for j in 0..H - 1 {
                for i in 1..W - 1 {
                    let h = j as f32;
                    let sway = (h * 0.19 + self.phase).sin() * h * 0.05;
                    let dx = (i as f32 - MID as f32 - sway) / (2.0 + h * 0.14);
                    self.field[j * W + i] = [0.0, 0.38, (-dx * dx - h * 0.07).exp()];
                }
            }
        }

        let age = (tick - self.gust_tick) as f32 / 20.0;
        let gust = if (0.0..1.0).contains(&age) { (age * std::f32::consts::PI).sin() * self.gust } else { 0.0 };
        // A float has no room for a game that has been running for days.
        let time = (tick % 360_000) as f32 / 60.0;
        let phase = self.phase;
        let drift = 0.04 * (time * 1.53 + phase).sin() + 0.03 * (time * 2.73 + 3.0 * phase).sin();
        let vertical: [f32; W] = std::array::from_fn(|i| 0.05 * (i as f32 * 0.42 - time * 2.2 + phase).sin());
        for j in 1..H - 1 {
            let h = j as f32;
            let curl = 0.024 * (h * 0.48 - time * 4.0 + phase).sin();
            let draft = gust * (1.0 - (h - 9.0).abs() * 0.06).max(0.0);
            // Fresh steam goes straight up before a fan catches it.
            let wind = fan * ((h - 2.0) / 16.0).clamp(0.0, 1.0);
            for i in 1..W - 1 {
                let k = j * W + i;
                let before = self.field[k];
                let mut gas = self.sample(i as f32 - before[0], h - before[1]);
                gas[0] = 0.87 * gas[0] + 0.13 * drift + curl + 0.36 * draft + wind;
                gas[1] = 0.88 * gas[1] + 0.043 + 0.028 * gas[2] + vertical[i] + 0.09 * draft.abs();
                gas[2] *= 0.979;
                self.next[k] = gas;
            }
        }
        for w in wakes {
            // Half way along its path, so that fast shots leave a closed line behind them.
            let k = if w.shot { 0.65 } else { 0.5 };
            self.stir(w.x - w.dx * 0.5, w.y - w.dy * 0.5, w.dx * k, w.dy * k, w.shot);
        }

        // New steam comes through the slots.
        let feed = 0.87 + 0.12 * (6.0 * time + phase).sin();
        for i in 0..5 {
            let d = i as f32 - 2.0;
            self.next[MID + i - 2] = [0.0, 0.58, feed * (1.0 - 0.14 * d * d)];
        }
        self.project();
        std::mem::swap(&mut self.field, &mut self.next);
    }

    /// A shot pushes a narrow line of air. A body pushes a tall column.
    fn stir(&mut self, x: f32, y: f32, vx: f32, vy: f32, shot: bool) {
        let (rx, ry) = if shot { (4.0, 4.0) } else { (7.0, 10.0) };
        let cx = MID as f32 + (x - self.x as f32) / CELL as f32;
        let cy = (self.y as f32 - y) / CELL as f32;
        if cx <= -rx || cx >= W as f32 + rx || cy <= -ry || cy >= H as f32 + ry {
            return;
        }
        for j in ((cy - ry) as i32).max(1)..=((cy + ry) as i32).min(H as i32 - 2) {
            for i in ((cx - rx) as i32).max(1)..=((cx + rx) as i32).min(W as i32 - 2) {
                let (dx, dy) = (i as f32 - cx, j as f32 - cy);
                let weight = 1.0 - dx * dx / (rx * rx) - dy * dy / (ry * ry);
                if weight > 0.0 {
                    let gas = &mut self.next[j as usize * W + i as usize];
                    gas[0] += 0.12 * vx * weight;
                    gas[1] -= (0.12 * vy + 0.016 * vx * dx) * weight;
                }
            }
        }
    }

    fn sample(&self, x: f32, y: f32) -> Gas {
        let (x, y) = (x.clamp(0.0, W as f32 - 1.01), y.clamp(0.0, H as f32 - 1.01));
        let k = y as usize * W + x as usize;
        let f = &self.field;
        lerp(lerp(f[k], f[k + 1], x.fract()), lerp(f[k + W], f[k + W + 1], x.fract()), y.fract())
    }

    fn project(&mut self) {
        let (next, p, work) = (&mut self.next, &mut self.pressure, &mut self.work);
        for j in 1..H - 1 {
            for k in j * W + 1..(j + 1) * W - 1 {
                work[k] = 0.5 * (next[k + 1][0] - next[k - 1][0] + next[k + W][1] - next[k - W][1]);
            }
        }
        for _ in 0..4 {
            for j in 1..H - 1 {
                for k in j * W + 1..(j + 1) * W - 1 {
                    p[k] = 0.25 * (p[k - 1] + p[k + 1] + p[k - W] + p[k + W] - work[k]);
                }
            }
        }
        for j in 1..H - 1 {
            for k in j * W + 1..(j + 1) * W - 1 {
                next[k][0] -= 0.5 * (p[k + 1] - p[k - 1]);
                next[k][1] -= 0.5 * (p[k + W] - p[k - W]);
            }
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, light: &Lighting, space: &Space) {
        let (x, y) = (self.x - frame.x, self.y - frame.y);
        if x < -100 || x > on.w + 100 || y < -8 || y > on.h + 126 {
            return;
        }
        // A steel frame, dark bars across it, and pale light from below.
        on.rect(x - 14, y - 4, 28, 4, 0x101920);
        on.rect(x - 15, y, 30, 4, 0x101920);
        on.rect(x - 13, y + 4, 26, 2, 0x546573);
        on.rect(x - 12, y - 2, 24, 2, 0x274359);
        on.rect(x - 13, y, 26, 2, 0x274359);
        for i in (-10..=10).step_by(4) {
            on.rect(x + i - 1, y - 2, 2, 4, 0x8abecc);
            on.rect(x + i - 1, y - 2, 2, 2, 0xc5f4ff);
        }
        on.glow(x, y, 32, 13, 0x81d9ff, 41.0);
        if !self.active {
            return;
        }

        let (left, bottom) = (x - MID as i32 * CELL, y - 1);
        for j in 0..H - 1 {
            for i in 0..W - 1 {
                let k = j * W + i;
                let [a, b, c, d] = [k, k + 1, k + W, k + W + 1].map(|k| self.field[k][2]);
                if a + b + c + d < 0.018 {
                    continue;
                }
                let (cx, cy) = (left + i as i32 * CELL, bottom - j as i32 * CELL);
                if cx >= on.w || cx <= -CELL || cy < 0 || cy - CELL >= on.h {
                    continue;
                }
                let lit = light.on_smoke(frame.x + cx, frame.y + cy, 0xb6c9d6);
                for row in 0..CELL {
                    let t = row as f32 / CELL as f32;
                    let (from, to) = (a + (c - a) * t, b + (d - b) * t);
                    for col in 0..CELL {
                        let (px, py) = (cx + col, cy - row);
                        let alpha = (137.0 * (from + (to - from) * col as f32 / CELL as f32)) as i32;
                        if alpha == 0 || j >= 2 && space.walls.solid(frame.x + px, frame.y + py) {
                            continue;
                        }
                        if let Some(p) = on.at(px, py) {
                            *p = mix(*p, lit, alpha);
                        }
                    }
                }
            }
        }
    }
}
