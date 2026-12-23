//! What lies over the level: the status bar in its metal case, the gun sight, messages and the
//! picture that fails when the player is dead. Follows `Hud.cs` and the end of `FactoryView.cs` of
//! Disabuse. The bar shows as many weapons as the player has, at their own places.

use super::art::Sprite;
use super::lighting::Lighting;
use super::paint::{mix, shine, Tone};
use super::text;
use crate::canvas::{Canvas, Colors};
use crate::engine::Engine;
use crate::hud::Hud;
use crate::image::Image;
use crate::player::{FAST_POWER, SPECIAL_POWER, USED_SPECIAL_POWER};

const MARGIN: i32 = 6;
const HEIGHT: i32 = 54;
/// Where the first weapon starts, the distance to the next one, and the metal at the right end.
const FIRST: i32 = 70;
const PITCH: i32 = 55;
const EDGE: i32 = 6;

/// Times in ticks: the bar comes up, a weapon lights up, a part of the health changes, and flashes.
const INTRO: i64 = 45;
const WEAPON_FADE: i64 = 12;
const HEALTH_FADE: i64 = 15;
const PULSE: i64 = 9;
/// How much health each of the four parts of the bar stands for.
const SEGMENT: i32 = 25;

const DARK: u32 = 0x070d17;
const CYAN: u32 = 0x56f5ef;
const ORANGE: u32 = 0xff923e;
const WHITE: u32 = 0xe1f1e9;

/// Rises softly from 0 to 255.
fn fade(ticks: i64, time: i64) -> i32 {
    let t = (ticks as f32 / time as f32).clamp(0.0, 1.0);
    (255.0 * t * t * (3.0 - 2.0 * t)).round() as i32
}

#[derive(Clone, Copy, Default)]
struct Segment {
    start: i32,
    target: i32,
    age: i64,
}

impl Segment {
    fn brightness(&self) -> i32 {
        if self.age >= HEALTH_FADE {
            self.target
        } else {
            self.start + (self.target - self.start) * fade(self.age, HEALTH_FADE) / 255
        }
    }
}

#[derive(Default)]
pub struct Panel {
    health: Vec<Sprite>,
    ammo: Vec<Sprite>,
    chosen_ammo: Vec<Sprite>,
    icons: Vec<Sprite>,
    chosen_icons: Vec<Sprite>,
    /// How far each weapon has lit up.
    lit: Vec<i64>,
    segments: [Segment; 4],
    boost: i64,
    /// How wide the bar is. It grows with a new weapon.
    width: i32,
    tick: i64,
    fresh: bool,
}

/// A picture that shines by itself.
fn backlit(sprite: &Sprite, gain: f32, digit: bool) -> Sprite {
    sprite.recolored(|p| {
        // The digits also have the parts that do not shine right now.
        let off = digit && (p >> 8 & 255) < 72;
        shine(p, Tone::gray(if off { gain * 0.55 } else { gain }), 0.0)
    })
}

/// Cuts the weapons out of their plates: what most of the plates have in common is not part of them.
fn weapons(plates: &[std::rc::Rc<Image>], colors: &Colors) -> Vec<Sprite> {
    const BOX: (i32, i32, i32, i32) = (9, 8, 23, 10);
    let (left, top, w, h) = BOX;
    let cut = |plate: &Image| {
        let mut im = Image::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let color = plate.get(left + x, top + y);
                let same = plates.iter().filter(|p| p.get(left + x, top + y) == color).count();
                if same < 5 {
                    im.set(x, y, color);
                }
            }
        }
        Sprite::doubled(&im, colors)
    };
    plates.iter().map(|p| cut(p)).collect()
}

impl Panel {
    pub fn new(hud: &Hud, colors: &Colors) -> Panel {
        let digits = |set: usize, gain: f32| -> Vec<Sprite> {
            let set = &hud.digits[set * 10..][..10];
            set.iter().map(|im| backlit(&Sprite::doubled(im, colors), gain, true)).collect()
        };
        let icons = weapons(&hud.bright, colors);
        let icon = |gain: f32| icons.iter().map(|s| backlit(s, gain, false)).collect();
        Panel {
            health: digits(0, 1.69),
            ammo: digits(1, 2.1),
            chosen_ammo: digits(2, 2.7),
            icons: icon(1.23),
            chosen_icons: icon(1.45),
            lit: vec![0; hud.bright.len()],
            fresh: true,
            ..Panel::default()
        }
    }

    /// Call this after loading a level.
    pub fn enter(&mut self) {
        self.fresh = true;
        self.tick = 0;
    }

    fn health_of(e: &Engine) -> i32 {
        e.focus().and_then(|id| e.objs.get(id)).map_or(0, |o| o.hp as i32)
    }

    /// Lets time go on up to this moment.
    pub fn run(&mut self, e: &Engine, tick: i64) {
        let Some(v) = e.players.first() else { return };
        let total = self.lit.len().min(e.weapon_types.len());
        let last = (0..total as i32).rev().find(|&i| v.has_weapon(i)).map_or(0, |i| i + 1);
        let width = FIRST + last * PITCH + EDGE;
        let health = Self::health_of(e);
        let fast = e.focus().is_some_and(|f| {
            e.lvar(f, SPECIAL_POWER) == FAST_POWER && e.lvar(f, USED_SPECIAL_POWER) != 0
        });
        let target = |i: i32| (health - i * SEGMENT).clamp(0, SEGMENT) * 255 / SEGMENT;
        if self.fresh {
            self.fresh = false;
            self.width = width;
            self.boost = 0;
            for (i, lit) in self.lit.iter_mut().enumerate() {
                *lit = if v.current_weapon == i as i32 { WEAPON_FADE } else { 0 };
            }
            for (i, s) in self.segments.iter_mut().enumerate() {
                *s = Segment { start: target(i as i32), target: target(i as i32), age: HEALTH_FADE + PULSE };
            }
            self.tick = tick;
            return;
        }
        for _ in 0..(tick - self.tick).min(60) {
            let towards = |v: i64, to: i64| v + (to - v).signum();
            self.width += (width - self.width).clamp(-5, 5);
            self.boost = towards(self.boost, if fast { PULSE } else { 0 });
            for (i, lit) in self.lit.iter_mut().enumerate() {
                *lit = towards(*lit, if v.current_weapon == i as i32 { WEAPON_FADE } else { 0 });
            }
            for (i, s) in self.segments.iter_mut().enumerate() {
                let target = target(i as i32);
                if target != s.target {
                    *s = Segment { start: s.brightness(), target, age: 1 };
                } else if s.age < HEALTH_FADE + PULSE {
                    s.age += 1;
                }
            }
        }
        self.tick = self.tick.max(tick);
    }

    /// Draws the status bar.
    pub fn draw(&self, e: &Engine, on: &mut Canvas, lighting: &Lighting) {
        let resting = on.h - HEIGHT - MARGIN;
        if self.tick >= INTRO {
            self.draw_at(e, on, lighting, resting);
            return;
        }
        // It comes up from below the screen. All of it fades at once, so that the plates, the numbers
        // and the glow stay as bright as each other.
        let rest = 1.0 - self.tick as f32 / INTRO as f32;
        let top = resting + ((on.h - resting) as f32 * rest * rest).round() as i32;
        let w = on.w as usize;
        let before = on.pixels[top as usize * w..].to_vec();
        self.draw_at(e, on, lighting, top);
        let alpha = fade(self.tick, INTRO);
        for (p, b) in on.pixels[top as usize * w..].iter_mut().zip(before) {
            *p = mix(b, *p, alpha);
        }
    }

    fn draw_at(&self, e: &Engine, on: &mut Canvas, lighting: &Lighting, top: i32) {
        let Some(v) = e.players.first() else { return };
        let left = MARGIN;
        bezel(on, lighting, left, top, self.width);
        plate(on, left + 6, top + 6, 62, 42, 10, 0x273232);
        plate(on, left + 8, top + 8, 58, 38, 8, 0x0d1416);
        on.letters(left + 22, top + 11, "HEALTH", 1, 0x97aaa5, 255);
        number(on, left + 22, top + 20, Self::health_of(e), &self.health, 255);
        self.bolt(e, on, left + 11, top + 20);
        for (i, s) in self.segments.iter().enumerate() {
            let x = left + 14 + 12 * i as i32;
            let alpha = s.brightness();
            on.rect(x, top + 38, 10, 4, mix(0x293623, 0x83c341, alpha));
            on.rect(x, top + 38, 10, 1, mix(0x293623, 0xb6fc6b, alpha));
            let pulse = PULSE - (s.age - HEALTH_FADE).abs();
            if s.target > s.start && pulse > 0 {
                on.glow(x + 5, top + 40, 10, 6, 0x96ff86, fade(pulse, PULSE) as f32 * 0.62);
            }
        }
        on.glow(left + 35, top + 29, 34, 24, 0x7eff3c, 32.0);

        for (i, &lit) in self.lit.iter().enumerate() {
            let x = FIRST + i as i32 * PITCH;
            if x + PITCH - 1 > self.width - EDGE + 1 {
                break;
            }
            let x = left + x;
            let alpha = fade(lit, WEAPON_FADE);
            let owned = v.has_weapon(i as i32);
            plate(on, x, top + 6, 54, 42, 8, if owned { mix(0x41474c, 0x98de63, alpha) } else { 0x2b3035 });
            plate(on, x + 2, top + 8, 50, 38, 6, mix(0x141b23, 0x203021, alpha));
            if !owned {
                continue;
            }
            plate(on, x + 2, top + 8, 50, 22, 6, mix(0x525965, 0x6a815a, alpha));
            let ammo = v.weapon_total(i as i32);
            self.icons[i].draw(on, x + 4, top + 10);
            number(on, x + 12, top + 33, ammo, &self.ammo, 255);
            if alpha > 0 {
                self.chosen_icons[i].draw_faded(on, x + 4, top + 10, alpha);
                number(on, x + 12, top + 33, ammo, &self.chosen_ammo, alpha);
                on.glow(x + 26, top + 38, 32, 16, 0x9dfb42, 40.0 * alpha as f32 / 255.0);
            }
        }
    }

    /// The sign for the power to run fast.
    fn bolt(&self, e: &Engine, on: &mut Canvas, x: i32, y: i32) {
        const ROWS: [(i32, i32); 14] = [
            (4, 4), (4, 3), (3, 4), (3, 3), (2, 3), (1, 4), (1, 7),
            (0, 8), (4, 3), (4, 2), (3, 3), (3, 2), (2, 2), (2, 1),
        ];
        let strength = fade(self.boost, PULSE);
        let has = e.focus().is_some_and(|f| e.lvar(f, SPECIAL_POWER) == FAST_POWER);
        let color = if has { mix(0x86be4c, 0xfff68a, strength) } else { 0x293e23 };
        for (row, (start, width)) in ROWS.into_iter().enumerate() {
            on.rect(x + start, y + row as i32, width, 1, color);
        }
        on.glow(x + 4, y + 7, 9, 13, 0xffd637, (strength / 3) as f32);
    }
}

fn number(on: &mut Canvas, x: i32, y: i32, number: i32, digits: &[Sprite], alpha: i32) {
    let number = number.clamp(0, 999) as usize;
    for (i, digit) in [number / 100, number / 10 % 10, number % 10].into_iter().enumerate() {
        digits[digit].draw_faded(on, x + i as i32 * 10, y, alpha);
    }
}

/// Two opposite corners of every plate are cut off. The cut goes through the middle of one pixel in
/// each row.
fn half(on: &mut Canvas, x: i32, y: i32, color: u32) {
    on.touch(x, y, color, 128);
}

fn plate(on: &mut Canvas, x: i32, y: i32, w: i32, h: i32, cut: i32, color: u32) {
    for row in 0..h {
        let left = (cut - row - 1).max(0);
        let right = (cut - h + row).max(0);
        on.rect(x + left, y + row, w - left - right, 1, color);
        if left > 0 {
            half(on, x + left - 1, y + row, color);
        }
        if right > 0 {
            half(on, x + w - right, y + row, color);
        }
    }
}

/// The metal around it catches the light of the level.
fn bezel(on: &mut Canvas, lighting: &Lighting, left: i32, y: i32, width: i32) {
    const STEP: i32 = 8;
    let mut light = vec![Tone::BLACK; (width / STEP + 2) as usize];
    lighting.along_the_bottom(&mut light);
    plate(on, left, y, width, HEIGHT, 14, 0x00050e);
    let one = Tone::gray(1.0);
    for x in 2..width - 2 {
        let i = (x / STEP) as usize;
        let reflected = light[i].lerp(light[i + 1], (x % STEP) as f32 / STEP as f32);
        // Keeps the colour of the light even next to a bright explosion.
        let tint = reflected * 1.6 - Tone::gray(reflected.peak() * 0.6);
        let top = (15 - x).max(2);
        let bottom = HEIGHT - (15 - (width - 1 - x)).max(2);
        let upper = shine(0x89939b, one + tint * 0.88, 0.0);
        let lower = shine(0x475059, one + tint * 0.72, 0.0);
        let u = left + x;
        on.rect(u, y + top, 1, 28 - top, upper);
        on.rect(u, y + 28, 1, bottom - 28, lower);
        if top > 2 {
            half(on, u, y + top - 1, upper);
        }
        if bottom < HEIGHT - 2 {
            half(on, u, y + bottom, lower);
        }
        if x >= 4 && x < width - 4 {
            let inset = shine(0x0b1019, one + reflected * 1.5, 0.0);
            on.rect(u, y + top + 2, 1, bottom - top - 4, inset);
            if top > 2 {
                half(on, u, y + top + 1, inset);
            }
            if bottom < HEIGHT - 2 {
                half(on, u, y + bottom - 2, inset);
            }
        }
    }
}

/// Marks where the player aims.
pub fn sight(on: &mut Canvas, at: (f32, f32)) {
    let (x, y) = (at.0 as i32, at.1 as i32);
    for k in [-1, 1] {
        on.rect(x + 6 * k - 2, y - 1, 5, 3, DARK);
        on.rect(x - 1, y + 6 * k - 2, 3, 5, DARK);
        on.rect(x + 6 * k - 1, y, 3, 1, CYAN);
        on.rect(x, y + 6 * k - 1, 1, 3, CYAN);
    }
}

pub fn pause(on: &mut Canvas) {
    const LABEL: &str = "PAUSED";
    let (x, y) = (on.w / 2, on.h / 2 - 20);
    on.rect(x - 175, y - 20, 350, 60, DARK);
    on.letters(x - text::width(LABEL, 4) / 2, y, LABEL, 4, ORANGE, 255);
}

/// A message from the level, which fades after a while. Its letters are the original's.
pub fn message(e: &Engine, on: &mut Canvas) {
    if e.help_frames < 0 || e.help_text.is_empty() {
        return;
    }
    let alpha = ((40 - e.help_frames) * 12).clamp(0, 255);
    let scale = crate::stage::SCALE;
    let (w, h) = (e.font.width(&e.help_text) * scale + 40, e.font.h * scale + 18);
    let (x, y) = ((on.w - w) / 2, 10);
    let mut tag = |x: i32, y: i32, w: i32, h: i32, cut: i32, color: u32, strength: i32| {
        for row in 0..h {
            let (left, right) = ((cut - row - 1).max(0), (cut - h + row).max(0));
            let opacity = (strength * alpha / 255) as u32;
            on.bar(x + left, y + row, w - left - right, 1, color, opacity);
        }
    };
    tag(x, y, w, h, 10, 0x00050e, 210);
    tag(x + 2, y + 2, w - 4, h - 4, 9, 0x41555c, 220);
    tag(x + 4, y + 4, w - 8, h - 8, 8, 0x0b1419, 235);
    let strength = (alpha + (alpha >> 7)) as u32;
    on.text(&e.font, x + 20, y + 11, &e.help_text, 0x030708, scale, strength);
    on.text(&e.font, x + 20, y + 9, &e.help_text, WHITE, scale, strength);
}

/// The player is dead: the picture loses its colours and then its signal.
pub fn signal_lost(on: &mut Canvas, age: i64) {
    const LABEL: &str = "SIGNAL LOST";
    if age <= 62 {
        return;
    }
    let strength = ((age - 62) * 3).min(200) as i32;
    for p in &mut on.pixels {
        let gray = (54 * (*p >> 16 & 255) + 183 * (*p >> 8 & 255) + 19 * (*p & 255)) >> 9;
        *p = mix(*p, gray * 0x010101 + 0x01040a, strength);
    }
    let alpha = ((age - 90) * 7).clamp(0, 255) as i32;
    let (x, y) = ((on.w - text::width(LABEL, 4)) / 2, on.h / 4);
    on.letters(x, y + 2, LABEL, 4, DARK, alpha);
    on.letters(x, y, LABEL, 4, ORANGE, alpha);
}
