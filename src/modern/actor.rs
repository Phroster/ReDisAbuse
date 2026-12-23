//! Light and shadow on everybody who moves. Follows `ActorLighting.cs` of Disabuse.
//!
//! Each figure has one outline for the light on its edges and for its shadow. All lamps shine on it.
//! The two strongest ones throw its shadow on the wall. Lamps that are set into a wall throw short
//! shadows towards the viewer instead.

use std::sync::Arc;

use rayon::prelude::*;

use super::art::{Sprite, OPAQUE};
use super::lamps::{Bulb, Lamp};
use super::occlusion::Occlusion;
use super::paint::{add_light, mix, shine, Tone};
use super::walls::{Blocks, Walls};
use super::Frame;
use crate::canvas::Canvas;

/// Room around the outline for finding its edges.
const MARGIN: i32 = 8;
/// How far a shadow of somebody of the usual size gets.
const NEAR: i32 = 160;
const FAR: i32 = 360;
/// The shadow leaves the floor when the feet are this high above it.
const RELEASE: i32 = 24;

/// How somebody stands.
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    /// Where the feet are, in the level.
    pub x: i32,
    pub y: i32,
    /// How deep the feet stand in the top of the floor.
    pub inset: i32,
    pub grounded: bool,
    /// From 0 for invisible to 255. Nothing that can be seen through throws a shadow.
    pub alpha: i32,
    /// The radius of something round, whose whole face catches the light, or zero.
    pub round: i32,
    /// Hangs on the wall and stays close to it.
    pub mounted: bool,
    /// Dark plates that take on the colour of the room.
    pub armored: bool,
    /// Stands on a dark spot of its own.
    pub heavy: bool,
    /// A small piece of something, without a shadow on the wall.
    pub loose: bool,
}

impl Default for Stance {
    fn default() -> Stance {
        Stance {
            x: 0,
            y: 0,
            inset: 0,
            grounded: false,
            alpha: 255,
            round: 0,
            mounted: false,
            armored: false,
            heavy: false,
            loose: false,
        }
    }
}

/// What a lamp does to somebody.
#[derive(Clone, Copy)]
struct Source {
    way: (f32, f32),
    tone: Tone,
    middle: f32,
    gradient: (f32, f32),
}

#[derive(Clone, Copy)]
struct Caster {
    lamp: usize,
    way: (f32, f32),
    weight: f32,
}

const NOBODY: Caster = Caster { lamp: usize::MAX, way: (0.0, 0.0), weight: 0.0 };

/// The outline on the wall behind the figure, away from one of the lamps.
#[derive(Default)]
struct Shadow {
    opacity: f32,
    mask: Vec<u8>,
}

pub struct Actor {
    pub stance: Stance,
    /// How high the middle is above the feet.
    middle: i32,
    /// The outline, and which of its pixels is at the feet.
    pub w: i32,
    pub h: i32,
    pub centre: i32,
    pub feet: i32,
    pub pixels: Vec<u32>,
    /// The same in the light of all lamps.
    lit: Vec<u32>,
    sources: Vec<Source>,
    /// Lamps behind the figure: where they are and how strong.
    behind: Vec<(i32, i32, f32)>,
    casters: [Caster; 3],
    origin: i32,
    /// One for each of the two strongest lamps.
    shadows: [Shadow; 2],
    floor: Vec<i32>,
}

impl Default for Actor {
    fn default() -> Actor {
        Actor {
            stance: Stance::default(),
            middle: 0,
            w: 0,
            h: 0,
            centre: 0,
            feet: 0,
            pixels: Vec::new(),
            lit: Vec::new(),
            sources: Vec::new(),
            behind: Vec::new(),
            casters: [NOBODY; 3],
            origin: NEAR,
            shadows: Default::default(),
            floor: Vec::new(),
        }
    }
}

/// Something stops a foot here.
fn firm(walls: &Walls, blocks: &Blocks, x: i32, y: i32) -> bool {
    walls.solid(x, y) || blocks.covers(x, y)
}

impl Actor {
    /// Puts the figure together from its parts: pictures and where their corners are in the level.
    fn begin(&mut self, stance: Stance, parts: &[(Arc<Sprite>, i32, i32)]) {
        self.stance = stance;
        self.sources.clear();
        self.behind.clear();
        self.casters = [NOBODY; 3];
        let (x, y) = (stance.x, stance.y + stance.inset);
        let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (sprite, u, v) in parts {
            let a = sprite.area;
            if a.0 < a.2 {
                (left, top) = (left.min(u + a.0), top.min(v + a.1));
                (right, bottom) = (right.max(u + a.2), bottom.max(v + a.3));
            }
        }
        if left > right {
            (left, top, right, bottom) = (x, y, x, y);
        }
        self.middle = ((y - top) / 2).max(1);
        (left, top) = (left.min(x) - MARGIN, top.min(y) - MARGIN);
        (right, bottom) = (right.max(x) + MARGIN, bottom.max(y) + MARGIN);
        (self.w, self.h) = (right - left, bottom - top);
        (self.centre, self.feet) = (x - left, y - top);
        self.pixels.clear();
        self.pixels.resize((self.w * self.h) as usize, 0);
        for (sprite, u, v) in parts {
            let (u, v) = (u - left, v - top);
            let a = sprite.area;
            for j in a.1..a.3 {
                let from = (j * sprite.w + a.0) as usize;
                let to = ((v + j) * self.w + u + a.0) as usize;
                let n = (a.2 - a.0) as usize;
                for (p, &s) in self.pixels[to..to + n].iter_mut().zip(&sprite.pixels[from..from + n]) {
                    if s != 0 {
                        *p = s;
                    }
                }
            }
        }
    }

    /// Leaves only the rows of the level between these two.
    pub fn keep_rows(&mut self, from: i32, to: i32) {
        let top = self.stance.y + self.stance.inset - self.feet;
        for (j, row) in self.pixels.chunks_mut(self.w as usize).enumerate() {
            if !(from..to).contains(&(top + j as i32)) {
                row.fill(0);
            }
        }
    }

    /// Hides what is in the ceiling.
    pub fn hide_above(&mut self, walls: &Walls) {
        let (left, top) = (self.stance.x - self.centre, self.stance.y + self.stance.inset - self.feet);
        for j in 0..(self.feet - self.middle).max(0) {
            for i in 0..self.w {
                let p = &mut self.pixels[(j * self.w + i) as usize];
                if *p != 0 && walls.solid(left + i, top + j) {
                    *p = 0;
                }
            }
        }
    }

    /// Gives everybody a soft dark spot where they touch the floor.
    pub fn contact(&self, occlusion: &mut Occlusion, walls: &Walls) {
        let s = &self.stance;
        if s.mounted {
            // This stays behind it even when no lamp shines on it.
            let radius = if s.round > 0 { s.round } else { 19 };
            occlusion.attachment(s.x, s.y - self.middle, radius, self.middle, s.alpha);
            return;
        }
        if !s.grounded || s.alpha < 255 || s.loose {
            return;
        }
        // Follow the local slope of ramps. Moving platforms have none.
        let mut floor = s.y;
        if walls.solid(s.x, s.y) && !walls.solid(s.x, s.y - 1) {
            while floor > s.y - 6 && walls.solid(s.x + 10, floor - 1) {
                floor -= 1;
            }
            while floor < s.y + 6 && !walls.solid(s.x + 10, floor) {
                floor += 1;
            }
        }
        occlusion.contact(s.x, s.y + s.inset, (floor - s.y) as f32 / 10.0);
    }

    /// Works out the light on the figure and its shadows.
    fn prepare(&mut self, lamps: &[Lamp], frame: &Frame, walls: &Walls, blocks: &Blocks, ambient: Tone) {
        self.look_for_lamps(lamps, walls, blocks);
        self.light_up(frame, ambient);
        for slot in 0..self.shadows.len() {
            self.shadows[slot].opacity = 0.0;
            self.project(slot, walls, blocks);
        }
    }

    /// Finds out which lamps reach the figure and which of them will throw its shadow.
    fn look_for_lamps(&mut self, lamps: &[Lamp], walls: &Walls, blocks: &Blocks) {
        let s = self.stance;
        let (x, y) = (s.x, s.y + s.inset - self.middle);
        // A foot can catch light from the floor even when the head is behind a shutter.
        let (du, dv) = (18.max((self.w - 2 * MARGIN) * 3 / 10), 20.max((self.h - 2 * MARGIN) / 4));
        for (i, lamp) in lamps.iter().enumerate() {
            let r = &lamp.reach;
            if (r.x - x).abs() > r.rx + du + 4 || (r.y - y).abs() > r.ry + dv + 2 {
                continue;
            }
            let sample = |x, y| lamp.anywhere(walls, blocks, x, y);
            let centre = sample(x, y);
            let (left, right) = (sample(x - du, y), sample(x + du, y));
            let (top, bottom) = (sample(x, y - dv), sample(x, y + dv));
            let weight = (centre * 4.0 + left + right + top + bottom) * 0.125;
            if weight <= 0.0 {
                continue;
            }
            let (dx, dy) = ((r.x - x) as f32, (r.y - y) as f32);
            let length = (dx * dx + dy * dy + 144.0).sqrt();
            let way = (dx / length, dy / length);
            let gradient = ((right - left) / (2 * du) as f32, (bottom - top) / (2 * dv) as f32);
            self.sources.push(Source { way, tone: lamp.tone, middle: centre, gradient });
            if lamp.fill || s.loose || s.alpha < 255 && !s.mounted {
                continue;
            }
            if matches!(lamp.bulb, Bulb::Strip(_) | Bulb::Button) {
                if s.inset > 0 && r.y < s.y && bottom > 0.0 {
                    self.behind.push((r.x, r.y, bottom * lamp.power));
                }
                continue;
            }
            let weight = weight * (lamp.tone.0 * 0.3 + lamp.tone.1 * 0.5 + lamp.tone.2 * 0.2);
            if let Some(place) = self.casters.iter().position(|c| weight > c.weight) {
                self.casters[place..].rotate_right(1);
                self.casters[place] = Caster { lamp: i, way, weight };
            }
        }
    }

    /// Throws the shadow from one lamp.
    fn project(&mut self, slot: usize, walls: &Walls, blocks: &Blocks) {
        if self.casters[slot].lamp == NOBODY.lamp {
            return;
        }
        // Fade through a tie with the third one, so that a new direction never pops into view.
        let t = ((self.casters[slot].weight - self.casters[2].weight) / 0.14).clamp(0.0, 1.0);
        let mut opacity = t * t * (3.0 - 2.0 * t);
        if self.stance.mounted {
            opacity *= self.stance.alpha as f32 / 255.0;
        }
        if opacity == 0.0 {
            return;
        }
        let light = self.casters[slot].way;
        let Stance { x: px, y: py, inset, grounded, mounted, .. } = self.stance;
        self.origin = (NEAR + 2 * (self.feet - 120).max(0) + (self.w - 2 * NEAR).max(0) / 2).min(FAR);
        let (origin, span) = (self.origin, 2 * self.origin);
        let mut floor = py;
        if mounted {
            floor += RELEASE;
        } else if !grounded {
            while floor - py < RELEASE && !firm(walls, blocks, px, floor) {
                floor += 1;
            }
        }
        // As the feet lift, release the whole outline from the floor. Feet that stay pinned to it
        // would stretch a jump into a column.
        let lift = (floor - py) as f32 / RELEASE as f32;
        let lift = lift * lift * (3.0 - 2.0 * lift);
        if lift < 1.0 {
            self.trace_floor(floor, walls, blocks);
        } else {
            self.floor.clear();
            self.floor.resize(span as usize, 0);
        }

        let shadow = &mut self.shadows[slot];
        shadow.opacity = opacity;
        shadow.mask.clear();
        shadow.mask.resize((span * span) as usize, 0);
        let across = -light.0 * 1.28;
        let wall_scale = 1.42 + 0.52 * light.1;
        let depth = 0.48 + 0.24 * light.1;
        let hips = (11.0 / depth).max(34.0);
        for j in 0..self.feet {
            let h = (self.feet - 1 - j) as f32;
            // The near edge is the lip of the floor. Beyond the back edge the outline goes on up the
            // wall, longer for low lights.
            let rear = h * depth;
            let mut vertical = if rear < 11.0 {
                inset as f32 * (1.0 - rear / 11.0)
            } else {
                -(rear - 11.0) / depth * wall_scale
            };
            // On the wall, keep the head and shoulders roughly in line above the hips.
            let reach = h - 0.78 * (h - hips).max(0.0);
            let mut offset = (across * (reach + lift * (30.0 - reach))) as i32;
            let radius = if rear < 11.0 && lift < 0.5 { 2 } else { 1 };
            let tread = (1.0 - ((rear - 11.0) / 15.0).clamp(0.0, 1.0)) * (1.0 - lift);
            vertical += lift * (inset as f32 - h * 1.08 - light.1 * 16.0 - vertical);
            if mounted {
                // There is little room between it and the wall.
                offset = (-light.0 * 15.0) as i32;
                vertical = -h - light.1 * 12.0;
            }
            let row = &self.pixels[(j * self.w) as usize..((j + 1) * self.w) as usize];
            for (i, _) in row.iter().enumerate().filter(|(_, p)| **p != 0) {
                let x = origin + i as i32 - self.centre + offset;
                if x < 3 || x >= span - 3 {
                    continue;
                }
                let y = origin + (vertical + self.floor[x as usize] as f32 * tread) as i32;
                if y < 3 || y >= span - 3 {
                    continue;
                }
                for v in y - radius..=y + radius {
                    let at = (v * span + x - radius) as usize;
                    shadow.mask[at..=at + 2 * radius as usize].fill(1);
                }
            }
        }
    }

    /// The shadow that this lamp throws.
    fn shadow_from(&self, lamp: usize) -> Option<&Shadow> {
        let slot = self.casters[..self.shadows.len()].iter().position(|c| c.lamp == lamp)?;
        Some(&self.shadows[slot]).filter(|s| s.opacity > 0.0)
    }

    /// How high the floor is around the feet.
    fn trace_floor(&mut self, floor: i32, walls: &Walls, blocks: &Blocks) {
        let (origin, span) = (self.origin, 2 * self.origin);
        self.floor.clear();
        self.floor.resize(span as usize, floor - self.stance.y);
        for side in [-1, 1] {
            let mut level = floor;
            let mut i = origin + side;
            while i > 0 && i < span {
                let x = self.stance.x + i - origin;
                if firm(walls, blocks, x, level - 1) {
                    level -= 1;
                } else if !firm(walls, blocks, x, level) {
                    level += 1;
                }
                self.floor[i as usize] = (level - self.stance.y).clamp(-64, 112);
                i += side;
            }
        }
    }

    /// How much light the figure lets through to a place on the wall.
    #[inline]
    fn lets_through(&self, shadow: &Shadow, x: i32, y: i32, strength: f32, wall_shadow: &mut f32) -> f32 {
        let (dx, dy) = (x - self.stance.x, y - self.stance.y);
        let o = self.origin;
        if dx.abs() >= o - 4 || dy.abs() >= o - 4 {
            return 1.0;
        }
        let span = 2 * o as usize;
        let at = (dy + o) as usize * span + (dx + o) as usize;
        let s = &shadow.mask;
        let cover = s[at] * 4 + s[at - 3] + s[at + 3] + s[at - 3 * span] + s[at + 3 * span];
        let blocked = 0.11 * cover as f32 * shadow.opacity;
        // Keep the outline visible where pools of light overlap. This fades out at the floor and
        // towards the edge of the lamp.
        let mounted = self.stance.mounted;
        if blocked > 0.0 && (dy < 0 || mounted) {
            let near = if mounted { 1.0 } else { (-dy as f32 / 10.0).min(1.0) };
            let wall = near * (strength * 12.0).min(1.0);
            *wall_shadow = wall_shadow.max(blocked * wall * 0.56);
        }
        1.0 - blocked
    }

    /// The shadow that falls towards the viewer, from lamps at the foot of the wall.
    pub fn draw_forward_shadow(&mut self, on: &mut Canvas, frame: &Frame, walls: &Walls, blocks: &Blocks) {
        if self.behind.is_empty() {
            return;
        }
        let Stance { x: px, y: py, inset, grounded, .. } = self.stance;
        let mut floor = py;
        while floor < py + 12 && !firm(walls, blocks, px, floor) {
            floor += 1;
        }
        let lift = floor - py;
        if lift >= 12 {
            return;
        }
        self.origin = self.origin.max(NEAR);
        self.trace_floor(floor, walls, blocks);

        // Only the first few rows fit between the feet and the front edge of the floor.
        const DEPTH: i32 = 7;
        const SPAN: i32 = 96;
        for v in 0..DEPTH {
            let mut row = [0f32; 2 * SPAN as usize];
            let fraction = v as f32 / (11 + v) as f32;
            let contact = v == 0 && grounded;
            for &(lamp_x, lamp_y, power) in &self.behind {
                let h = (floor + inset - lamp_y).max(32) as f32 * fraction - lift as f32;
                if h <= -1.0 || h >= (self.feet - 2) as f32 {
                    continue;
                }
                let source = (self.feet - 1 - h as i32) * self.w;
                let strength = power * (h + 1.0).min(1.0);
                let upper = if contact { strength } else { strength * 0.55 };
                for u in -SPAN..SPAN {
                    let sx = self.centre + u + ((lamp_x - px - u) as f32 * fraction).round() as i32;
                    if sx < 0 || sx >= self.w {
                        continue;
                    }
                    let at = (source + sx) as usize;
                    let above = at.checked_sub(2 * self.w as usize).map_or(0, |at| self.pixels[at]);
                    let shade = if self.pixels[at] != 0 {
                        strength
                    } else if above != 0 {
                        upper
                    } else {
                        0.0
                    };
                    let r = &mut row[(SPAN + u) as usize];
                    *r = r.max(shade);
                }
            }

            // Make the edge wider and weaker towards the viewer.
            let radius = 1 + v / 2;
            let opacity = 120.0 * (1.0 - (v * v) as f32 / (DEPTH * DEPTH) as f32) / (2 * radius + 1) as f32;
            let mut cover = 0.0;
            for i in 0..2 * SPAN {
                cover += row[i as usize];
                if i > radius * 2 {
                    cover -= row[(i - radius * 2 - 1) as usize];
                }
                if cover < 0.01 {
                    continue;
                }
                let dx = i - radius - SPAN;
                let tread = py + self.floor[(self.origin + dx) as usize];
                if !firm(walls, blocks, px + dx, tread) {
                    continue;
                }
                let (x, y) = (px + dx - frame.x, tread + inset + v - frame.y);
                // One sole is a pixel higher than the other when somebody stands.
                for j in (if contact { y - 2 } else { y })..=y {
                    on.touch(x, j, 0, (opacity * cover) as i32);
                }
            }
        }
    }

    fn draw_contact(&self, on: &mut Canvas, x: i32, y: i32) {
        let w = self.w - 2 * MARGIN;
        let radius = match self.stance {
            Stance { loose: true, .. } => w / 2 + 3,
            Stance { heavy: true, .. } => w / 2,
            _ => (w / 3).max(8),
        };
        let depth = (2 + radius / 5).min(6);
        for j in -depth..depth {
            for i in -radius..radius {
                let (dx, dy) = (i as f32 / radius as f32, j as f32 / depth as f32);
                let weight = 1.0 - dx * dx - dy * dy;
                if weight > 0.0 {
                    on.touch(x + i, y + j, 0, (self.stance.alpha as f32 * 0.42 * weight) as i32);
                }
            }
        }
    }

    /// Draws the figure in its light.
    pub fn draw(&self, on: &mut Canvas, frame: &Frame) {
        let s = &self.stance;
        let (px, py) = (s.x - frame.x, s.y + s.inset - frame.y);
        if (s.alpha < 255 || s.heavy || s.loose) && s.grounded {
            self.draw_contact(on, px, py);
        }
        let (left, top) = (px - self.centre, py - self.feet);
        let columns = (-left).max(0)..self.w.min(on.w - left);
        if columns.is_empty() {
            return;
        }
        for j in (-top).max(0)..self.h.min(on.h - top) {
            let from = (j * self.w + columns.start) as usize;
            let to = ((top + j) * on.w + left + columns.start) as usize;
            let line = &self.lit[from..from + columns.len()];
            for (p, &lit) in on.pixels[to..to + columns.len()].iter_mut().zip(line).filter(|(_, l)| **l != 0) {
                *p = if s.alpha < 255 { mix(*p, lit & 0xffffff, s.alpha) } else { lit & 0xffffff };
            }
        }
    }

    /// Works out the light on each pixel that is on the screen.
    fn light_up(&mut self, frame: &Frame, ambient: Tone) {
        self.lit.clear();
        self.lit.resize(self.pixels.len(), 0);
        let s = &self.stance;
        let (px, py) = (s.x - frame.x, s.y + s.inset - frame.y);
        let w = self.w;
        let solid = |at: i32| (self.pixels[at as usize] != 0) as i32;
        for j in MARGIN..self.h - MARGIN {
            let y = py + j - self.feet;
            if y < 0 || y >= frame.h {
                continue;
            }
            for i in MARGIN..w - MARGIN {
                let k = j * w + i;
                let mut pixel = self.pixels[k as usize] & 0xffffff;
                let x = px + i - self.centre;
                if solid(k) == 0 || x < 0 || x >= frame.w {
                    continue;
                }
                // Look for edges at three distances, to catch fine and broad shapes.
                let nx = solid(k - 2) - solid(k + 2) + solid(k - 4) - solid(k + 4) + solid(k - 6) - solid(k + 6);
                let ny = solid(k - 2 * w) - solid(k + 2 * w) + solid(k - 4 * w) - solid(k + 4 * w)
                    + solid(k - 6 * w)
                    - solid(k + 6 * w);
                // This points out of the outline.
                let mut normal = (nx as f32 / 3.0, ny as f32 / 3.0);
                let (mut diffuse, mut rim) = (Tone::BLACK, Tone::BLACK);
                let place = ((i - self.centre) as f32, (j - self.feet + self.middle) as f32);
                let round = s.round as f32;
                if s.round > 0 {
                    // Light rolls over the whole face, and its edges and spikes still catch it.
                    let dome = |v: f32| (v / round).clamp(-1.0, 1.0) * 0.85;
                    normal = (normal.0 * 0.55 + dome(place.0), normal.1 * 0.55 + dome(place.1));
                }
                for l in &self.sources {
                    let strength = (l.middle + place.0 * l.gradient.0 + place.1 * l.gradient.1).clamp(0.0, 1.0);
                    let facing = (normal.0 * l.way.0 + normal.1 * l.way.1).clamp(0.0, 1.0);
                    diffuse += l.tone * (strength * (0.19 + 0.8 * facing));
                    rim += l.tone * (strength * facing);
                }
                let mut own = Tone(0.53, 0.59, 0.68);
                if s.armored {
                    // The visor and the gun stay as bright as they are.
                    let gray = ((pixel >> 16 & 255) + 2 * (pixel >> 8 & 255) + (pixel & 255)) as i32 / 4;
                    let highlight = ((gray - 50) as f32 / 85.0).clamp(0.0, 1.0);
                    own = ambient.lerp(own, 0.52 + 0.48 * highlight);
                    let cold = gray.min(200) as u32 * 0x010101 + 0x0a0e10;
                    pixel = mix(pixel, cold, ((86 - gray) * 3).clamp(0, 155));
                }
                let mut gain = own + diffuse.compress();
                if s.round > 0 {
                    let far = (place.0 * place.0 + place.1 * place.1) / (round * round);
                    gain = gain * (1.0 - 0.24 * far.min(1.0));
                }
                let lit = shine(pixel, gain, 0.0);
                let lit = add_light(lit, rim.compress() * 48.0);
                self.lit[k as usize] = lit | OPAQUE;
            }
        }
    }
}

/// Everybody in this picture. Keeps the memory of those who were in the last one.
#[derive(Default)]
pub struct Actors {
    list: Vec<Actor>,
    used: usize,
}

impl Actors {
    pub fn clear(&mut self) {
        self.used = 0;
    }

    pub fn add(&mut self, stance: Stance, parts: &[(Arc<Sprite>, i32, i32)]) {
        if self.used == self.list.len() {
            self.list.push(Actor::default());
        }
        self.list[self.used].begin(stance, parts);
        self.used += 1;
    }

    pub fn all(&self) -> &[Actor] {
        &self.list[..self.used]
    }

    pub fn all_mut(&mut self) -> &mut [Actor] {
        &mut self.list[..self.used]
    }

    /// Works out the light on everybody, and their shadows.
    pub fn prepare(&mut self, lamps: &[Lamp], frame: &Frame, walls: &Walls, blocks: &Blocks, ambient: Tone) {
        self.all_mut().par_iter_mut().for_each(|a| a.prepare(lamps, frame, walls, blocks, ambient));
    }

    /// The shadows that a lamp throws.
    pub fn shadows_from(&self, i: usize, lamp: &Lamp) -> Vec<Cast<'_>> {
        if lamp.fill {
            return Vec::new();
        }
        self.all().iter().filter_map(|a| Some(Cast(a, a.shadow_from(i)?))).collect()
    }
}

/// Somebody between a lamp and the wall.
pub struct Cast<'a>(&'a Actor, &'a Shadow);

impl Cast<'_> {
    #[inline]
    pub fn lets_through(&self, x: i32, y: i32, strength: f32, wall_shadow: &mut f32) -> f32 {
        self.0.lets_through(self.1, x, y, strength, wall_shadow)
    }
}
