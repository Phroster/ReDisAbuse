//! What hangs from the walls after an ant has burst: a tiny net of strands that swings. Follows
//! `GutStrand.cs` of Disabuse.

use rayon::prelude::*;

use super::paint::{mix, Dice};
use super::walls::Space;
use super::Frame;
use crate::canvas::Canvas;

const LINKS: usize = 8;
/// More sets than this fade away, the oldest first.
const CAPACITY: usize = 24;
const FADE: i32 = 2 * 60;
/// How long a strand takes to shoot out.
const SHOOT: f32 = 16.0;

type Point = (f32, f32);

fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

fn times(a: Point, k: f32) -> Point {
    (a.0 * k, a.1 * k)
}

fn length(a: Point) -> f32 {
    a.0.hypot(a.1)
}

fn distance(a: Point, b: Point) -> f32 {
    length(sub(a, b))
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    add(a, times(sub(b, a), t))
}

fn unit(a: Point) -> Point {
    times(a, 1.0 / length(a).max(0.001))
}

fn solid(space: &Space, p: Point) -> bool {
    space.solid(p.0 as i32, p.1 as i32)
}

/// Where a strand can stick to the wall at the back.
fn back(space: &Space, p: Point) -> bool {
    !space.walls.glass(p.0 as i32, p.1 as i32)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Anchor {
    at: Point,
    rear: bool,
}

fn centre(anchors: &[Anchor]) -> Point {
    let sum = anchors.iter().fold((0.0, 0.0), |sum, a| add(sum, a.at));
    times(sum, 1.0 / anchors.len() as f32)
}

pub struct Strand {
    origin: Point,
    points: Vec<Point>,
    previous: Vec<Point>,
    lengths: Vec<f32>,
    attached: Vec<bool>,
    rear: Vec<bool>,
    /// The particle from which the fourth arm branches off.
    root: usize,
    phase: f32,
    age: i32,
    fade: i32,
    /// Hangs in front of the figures.
    pub front: bool,
}

impl Strand {
    fn new(origin: Point, anchors: &[Anchor], root: usize, front: bool, kick: f32) -> Strand {
        // Balance the tension around the shared middle. A little slack lets it sag.
        let middle = centre(&anchors[..anchors.len().min(3)]);
        let axis = unit(sub(anchors[0].at, middle));
        let impulse = times((-axis.1, axis.0), kick);
        let mut s = Strand {
            origin,
            points: vec![middle; 1 + LINKS * anchors.len()],
            previous: vec![sub(middle, impulse); 1 + LINKS * anchors.len()],
            lengths: Vec::new(),
            attached: vec![true; anchors.len()],
            rear: anchors.iter().map(|a| a.rear).collect(),
            root,
            phase: anchors[0].at.0 + anchors[0].at.1,
            age: 0,
            fade: 0,
            front,
        };
        for (arm, a) in anchors.iter().enumerate() {
            let root = if arm == 3 { root } else { 0 };
            let (from, before) = (s.points[root], s.previous[root]);
            s.lengths.push(distance(from, a.at) * (1.03 + 0.012 * arm as f32) / LINKS as f32);
            for j in 1..=LINKS {
                let t = j as f32 / LINKS as f32;
                s.points[arm * LINKS + j] = lerp(from, a.at, t);
                s.previous[arm * LINKS + j] = lerp(before, a.at, t);
            }
        }
        s
    }

    /// Throws strands from here to the walls around, if there are any in reach.
    pub fn burst(space: &Space, x: i32, y: i32, tick: i64) -> Option<Strand> {
        let origin = (x as f32, y as f32);
        if solid(space, origin) {
            return None;
        }
        let mut dice = Dice(tick * 397 + x as i64 * 31 + y as i64);
        let fork = dice.roll() < 0.85;
        let front = dice.roll() < 0.25;
        let reach = 110 + (dice.roll() * 88.0) as i32;
        let span = (140 + (dice.roll() * 104.0) as i32) as f32;
        let rear = dice.roll() < 0.65;
        let turn = dice.roll() * std::f32::consts::TAU;
        let mut hits: Vec<Anchor> = Vec::new();
        const RAYS: i32 = 18;
        for ray in 0..RAYS {
            let angle = turn + (ray as f32 + dice.roll() * 0.5) * std::f32::consts::TAU / RAYS as f32;
            let step = (angle.cos(), angle.sin());
            let depth = 34 + (dice.roll() * (reach - 36) as f32) as i32;
            let short = rear && step.1 < 0.0 && dice.roll() < 0.65;
            for d in 1..=reach {
                let at = add(origin, times(step, d as f32));
                if solid(space, at) {
                    if d >= 6 {
                        hits.push(Anchor { at, rear: false });
                    }
                    break;
                }
                if rear && d == if short { depth } else { reach } && back(space, at) {
                    hits.push(Anchor { at, rear: true });
                    break;
                }
            }
        }

        // Prefer broad triangles with an end on something solid. In narrow passages, where a fork
        // would fold onto itself, use a single span.
        let mut anchors: Vec<Anchor> = Vec::new();
        let mut best = 0.0;
        for i in 0..hits.len() {
            for j in i + 1..hits.len() {
                let (a, b) = (hits[i].at, hits[j].at);
                let ab = distance(a, b);
                if ab < 38.0 || ab > span {
                    continue;
                }
                let both = hits[i].rear && hits[j].rear;
                // A long span from floor to floor sinks into the tiles, so one end should be high.
                let score = ab + if a.1.min(b.1) < origin.1 { span } else { 0.0 };
                if anchors.len() < 3 && !both && score > best {
                    anchors = vec![hits[i], hits[j]];
                    best = score;
                }
                if !fork {
                    continue;
                }
                for k in j + 1..hits.len() {
                    let c = hits[k].at;
                    if both && hits[k].rear {
                        continue;
                    }
                    let (ac, bc) = (distance(a, c), distance(b, c));
                    if ac < 38.0 || bc < 38.0 || ac > span || bc > span {
                        continue;
                    }
                    let area = ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs();
                    if area < ab.max(ac).max(bc) * 34.0 {
                        continue;
                    }
                    let score = area * (0.5 + dice.roll());
                    if score > best {
                        best = score;
                        anchors = vec![hits[i], hits[j], hits[k]];
                    }
                }
            }
        }
        if anchors.is_empty() {
            return None;
        }
        // In tall rooms the ceiling can be out of reach. Catch a low span on the wall at the back.
        if anchors.len() == 2 && anchors.iter().all(|a| a.at.1 >= origin.1) {
            let far = |a: &Anchor| distance(origin, a.at);
            if anchors[0].rear || !anchors[1].rear && far(&anchors[1]) < far(&anchors[0]) {
                anchors.swap(0, 1);
            }
            let step = unit((dice.roll() - 0.5, -1.0));
            let mut raised = None;
            for d in 1..=reach {
                let at = add(origin, times(step, d as f32));
                let hit = solid(space, at);
                if d >= 38 && distance(at, anchors[0].at) <= span && (hit || back(space, at)) {
                    raised = Some(Anchor { at, rear: !hit });
                }
                if hit {
                    break;
                }
            }
            if let Some(raised) = raised {
                anchors[1] = raised;
            }
        }
        let mut root = 0;
        if anchors.len() == 3 && dice.roll() < 0.28 {
            // Find an end across one of the long arms. It starts from the middle of that arm.
            let middle = centre(&anchors);
            let mut best = 0.0;
            let mut fourth = None;
            for hit in &hits {
                let spaced = anchors.iter().all(|a| (38.0..=span).contains(&distance(a.at, hit.at)));
                if !spaced {
                    continue;
                }
                for (arm, a) in anchors.iter().enumerate() {
                    let axis = sub(a.at, middle);
                    let joint = add(middle, times(axis, 0.5));
                    let branch = sub(hit.at, joint);
                    if length(axis) < 54.0 || length(branch) < 36.0 || length(branch) > reach as f32 {
                        continue;
                    }
                    let (p, q) = (unit(axis), unit(branch));
                    let alignment = (p.0 * q.0 + p.1 * q.1).abs();
                    let score = length(axis) * (1.0 - alignment);
                    if alignment > 0.68 || score <= best {
                        continue;
                    }
                    let place = |p: Point| (p.0 as i32, p.1 as i32);
                    if space.clear(place(hit.at), place(joint)) {
                        best = score;
                        root = arm * LINKS + LINKS / 2;
                        fourth = Some(*hit);
                    }
                }
            }
            anchors.extend(fourth);
        }
        let kick = if dice.roll() < 0.5 { -4.0 } else { 4.0 };
        Some(Strand::new(origin, &anchors, root, front, kick))
    }

    fn pinned(&self, i: usize) -> bool {
        i > 0 && i % LINKS == 0 && self.attached[i / LINKS - 1]
    }

    /// Something has moved through here. `push` is its speed.
    pub fn stir(&mut self, x: f32, y: f32, push: Point, shot: bool) {
        let radius: f32 = if shot { 23.0 } else { 54.0 };
        let push = times(push, if shot { 0.045 } else { 0.14 });
        for i in 0..self.points.len() {
            let p = sub(self.points[i], (x, y));
            let weight = 1.0 - (p.0 * p.0 + p.1 * p.1) / (radius * radius);
            if weight > 0.0 && !self.pinned(i) {
                self.previous[i] = sub(self.previous[i], times(push, weight * weight));
            }
        }
    }

    fn parent(&self, i: usize) -> usize {
        if i == 3 * LINKS + 1 {
            self.root
        } else if (i - 1) % LINKS == 0 {
            0
        } else {
            i - 1
        }
    }

    fn near(&self, frame: &Frame) -> bool {
        let (w, h) = (frame.w as f32 / 2.0, frame.h as f32 / 2.0);
        (self.origin.0 - frame.x as f32 - w).abs() <= w + 270.0
            && (self.origin.1 - frame.y as f32 - h).abs() <= h + 270.0
    }

    /// A door can open, or a piece of the wall can go. What hung there stays on its other ends.
    fn supported(&mut self, space: &Space) -> bool {
        for arm in 0..self.attached.len() {
            self.attached[arm] &= self.rear[arm] || solid(space, self.points[(arm + 1) * LINKS]);
        }
        self.attached.iter().any(|&a| a)
    }

    fn simulate(&mut self, space: &Space) {
        let n = self.points.len();
        for i in 0..n {
            if self.pinned(i) {
                continue;
            }
            let p = self.points[i];
            let speed = times(sub(p, self.previous[i]), 0.96);
            self.previous[i] = p;
            let drift = (self.phase + self.age as f32 * 0.085 + i as f32 * 0.25).sin() * 0.018;
            self.points[i] = add(add(p, speed), (drift, 0.11));
        }
        for _ in 0..5 {
            for i in 1..n {
                let parent = self.parent(i);
                let delta = sub(self.points[i], self.points[parent]);
                let far = length(delta);
                let wanted = self.lengths[(i - 1) / LINKS];
                if far <= wanted {
                    continue;
                }
                let fix = times(delta, 1.0 - wanted / far);
                if self.pinned(i) {
                    self.points[parent] = add(self.points[parent], fix);
                } else {
                    self.points[parent] = add(self.points[parent], times(fix, 0.5));
                    self.points[i] = sub(self.points[i], times(fix, 0.5));
                }
            }
        }
        for i in 0..n {
            if !self.pinned(i) && solid(space, self.points[i]) {
                self.points[i] = self.previous[i];
            }
        }
    }

    pub fn draw(&self, on: &mut Canvas, frame: &Frame, space: &Space) {
        if !self.near(frame) {
            return;
        }
        let reach = ((self.age + 1) as f32 / SHOOT).min(1.0);
        let branch = (reach * 2.0 - 1.0).clamp(0.0, 1.0);
        let joint = lerp(self.origin, self.points[self.root], reach);
        let fade = 255 * (FADE - self.fade) / FADE;
        let place = |i: usize| {
            let p = if i > 3 * LINKS {
                lerp(joint, self.points[i], branch)
            } else {
                lerp(self.origin, self.points[i], reach)
            };
            sub(p, (frame.x as f32, frame.y as f32))
        };
        for i in 1..self.points.len() {
            let arm = (i - 1) / LINKS;
            if arm == 3 && branch == 0.0 {
                break;
            }
            let attached = self.attached[arm] && reach == 1.0;
            let (a, b) = (place(self.parent(i)), place(i));
            let steps = distance(a, b).ceil().clamp(1.0, 400.0) as i32;
            for j in 0..=steps {
                let t = j as f32 / steps as f32;
                let p = lerp(a, b, t);
                let u = ((i - 1) % LINKS) as f32 + t;
                // The folds move with the strand.
                let phase = self.phase + (i as f32 - 1.0 + t) * 2.7;
                let swell = phase.sin().max(0.0);
                let radius = 1.65 + swell * swell * 1.15 + (1.0 - u).max(0.0) * 1.7;
                let contact = if attached { ((u - LINKS as f32 + 1.6) / 1.3).clamp(0.0, 1.0) } else { 0.0 };
                stamp(on, frame, space, (p.0 as i32, p.1 as i32), radius, (phase * 3.2).sin(), contact, fade);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stamp(
    on: &mut Canvas,
    frame: &Frame,
    space: &Space,
    (x, y): (i32, i32),
    radius: f32,
    fold: f32,
    contact: f32,
    fade: i32,
) {
    let (r, rr) = (radius as i32, radius * radius);
    for v in -r..=r {
        for u in -r..=r {
            let d = (u * u + v * v) as f32;
            if d > rr || x + u < 0 || x + u >= on.w || y + v < 0 || y + v >= on.h {
                continue;
            }
            // Even the near ones go behind the edge of something solid.
            let (wx, wy) = (frame.x + x + u, frame.y + y + v);
            if space.walls.solid(wx, wy) || contact > 0.0 && space.blocks.covers(wx, wy) {
                continue;
            }
            let light = 1.0 - d / rr - (u + v) as f32 * 0.18;
            let color = match light {
                l if l < 0.18 => 0x210712,
                l if l < 0.52 => 0x440a17,
                l if l > 0.94 && fold > 0.68 => 0xb84a48,
                _ if fold < -0.45 => 0x600d19,
                _ => 0x811724,
            };
            on.touch(x + u, y + v, mix(color, 0x17050c, (contact * 240.0) as i32), fade);
        }
    }
}

/// Moves all of them by one tick.
pub fn update(all: &mut Vec<Strand>, space: &Space, frame: &Frame) {
    // Count from the newest one. What has started to fade goes on with it.
    let mut kept = 0;
    let mut i = all.len();
    while i > 0 {
        i -= 1;
        let s = &mut all[i];
        if !s.supported(space) {
            all.remove(i);
            continue;
        }
        if s.fade > 0 || kept >= CAPACITY {
            s.fade += 1;
            if s.fade >= FADE {
                all.remove(i);
                continue;
            }
        } else {
            kept += 1;
        }
        s.age += 1;
    }
    all.par_iter_mut().filter(|s| s.near(frame)).for_each(|s| s.simulate(space));
}
