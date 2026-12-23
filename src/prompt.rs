//! Asks for the player's own disc. There is no game without it: everything that one sees and hears
//! comes from there.

use std::path::Path;
use std::time::Instant;

use crate::canvas::{blend, Canvas};
use crate::disc::Disc;
use crate::image::Font;
use crate::keys;
use crate::lettering;
use crate::shell::{lines, Area};
use crate::stage::{Stage, SCALE};
use crate::window::Order;

const BACK: u32 = 0x07090d;
const LIGHT: u32 = 0xd8dde6;
const DIM: u32 = 0x7c8696;
const WARM: u32 = 0xff923e;
const RED: u32 = 0xff5040;

fn centered(on: &mut Canvas, font: &Font, y: i32, text: &str, color: u32, scale: i32) {
    let x = (on.w - font.width(text) * scale) / 2;
    on.text(font, x + scale, y + scale, text, 0, scale, 256);
    on.text(font, x, y, text, color, scale, 256);
}

/// A shiny disc, with the light moving over it.
fn draw_disc(on: &mut Canvas, cx: i32, cy: i32, radius: i32, time: f32) {
    for y in -radius..=radius {
        for x in -radius..=radius {
            let d = ((x * x + y * y) as f32).sqrt();
            if d > radius as f32 || d < radius as f32 * 0.14 {
                continue;
            }
            let part = d / radius as f32;
            let angle = (y as f32).atan2(x as f32);
            let shine = ((angle * 2.0 + time * 0.7).cos() * 0.5 + 0.5).powi(6);
            let hub = part < 0.34;
            let base = if hub { 0x2a303a } else { 0x8a94a4 };
            let rainbow = |shift: f32| ((angle * 3.0 + part * 5.0 + shift).sin() * 0.5 + 0.5) * 60.0 * shine;
            let color = [0.0, 2.1, 4.2].map(|s| rainbow(s) as u32).into_iter().fold(0, |c, v| c << 8 | v);
            let lit = blend(base, 0xffffff, (shine * if hub { 60.0 } else { 150.0 }) as u32);
            let add = |shift: u32| ((lit >> shift & 255) + (color >> shift & 255)).min(255) << shift;
            let edge = ((radius as f32 - d) * 256.0).clamp(0.0, 256.0) as u32;
            if let Some(p) = on.at(cx + x, cy + y) {
                *p = blend(*p, add(16) | add(8) | add(0), edge);
            }
        }
    }
}

/// Shows the prompt until the player has given a disc, and copies it into `home`.
/// Returns `None` when the player leaves.
pub fn ask_for_disc(stage: &mut Stage, home: &Path, mut trouble: Option<String>) -> Option<Disc> {
    let font = lettering::font();
    let start = Instant::now();
    stage.controls.release();
    loop {
        stage.listen();
        if stage.closed {
            return None;
        }
        let on = &mut stage.canvas;
        on.clear(BACK);
        let (cx, h) = (on.w / 2, on.h);
        draw_disc(on, cx, h / 4 - 4, h / 7, start.elapsed().as_secs_f32());
        centered(on, &font, h * 46 / 100, "NO DISC, NO GAME", WARM, 5);
        let mut y = h * 60 / 100;
        for line in ["ReDisAbuse plays the original Abuse from 1996.", "Give it your own CD-ROM once, as an ISO file or in the drive."] {
            centered(on, &font, y, line, LIGHT, SCALE);
            y += 12 * SCALE;
        }
        let label = "CHOOSE DISC";
        let (bw, bh) = (font.width(label) * SCALE + 24 * SCALE, 20 * SCALE);
        let button = Area { x: cx - bw / 2, y: h * 73 / 100, w: bw, h: bh };
        let over = button.has(stage.controls.pointer);
        on.bar(button.x, button.y, bw, bh, WARM, if over { 256 } else { 190 });
        on.bar(button.x + SCALE, button.y + SCALE, bw - 2 * SCALE, bh - 2 * SCALE, BACK, if over { 60 } else { 200 });
        centered(on, &font, button.y + (bh - 7 * SCALE) / 2, label, if over { 0xffffff } else { LIGHT }, SCALE);
        let hint = "Press Enter, or drop the file onto this window. Esc leaves.";
        centered(on, &font, h * 84 / 100, hint, DIM, SCALE);
        if let Some(text) = &trouble {
            for (i, line) in lines(text, (on.w / (font.w * SCALE) - 4) as usize).iter().take(3).enumerate() {
                centered(on, &font, h * 89 / 100 + i as i32 * 10 * SCALE, line, RED, SCALE);
            }
        }
        let at = stage.controls.pointer;
        for (dx, dy, w, h) in [(-8, -1, 16, 2), (-1, -8, 2, 16)] {
            on.bar(at.0 as i32 + dx, at.1 as i32 + dy, w, h, 0xffffff, 256);
        }
        stage.show();

        while let Some(key) = stage.controls.next_press() {
            match key {
                keys::ESC => return None,
                keys::ENTER | keys::SPACE | keys::PAD_SOUTH | keys::PAD_START => stage.tell(Order::ChooseDisc),
                keys::MOUSE_LEFT if over => stage.tell(Order::ChooseDisc),
                _ => {}
            }
        }
        if let Some(path) = stage.dropped.take() {
            stage.controls.release();
            let disc = Disc::open(&path).and_then(|d| {
                d.install(&home.join("disc"))?;
                Ok(d)
            });
            match disc {
                Ok(disc) => return Some(disc),
                Err(why) => trouble = Some(why),
            }
        }
    }
}
