//! What there is to see. The scripts draw by calling functions of the engine, once per step of the
//! game; this notes what they draw, so that the renderer can show it as often as the screen allows.

use crate::assets::AssetId;
use crate::engine::Engine;
use crate::lisp::NIL;
use crate::object::{ObjId, FUN_DRAW};

/// How to colour a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Plain,
    /// Lets `count` parts out of `max` of the background through.
    Fade { count: i32, max: i32 },
    Tint(AssetId),
    FadeTint { count: i32, max: i32, tint: AssetId },
    DoubleTint(AssetId, AssetId),
    /// Nearly invisible.
    Predator,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A frame of a character. Its position is that of the feet.
    Sprite { figure: AssetId, x: i32, y: i32, direction: i8, paint: Paint },
    /// The top line of a frame, drawn over and over from `top` down to the picture.
    Above { figure: AssetId, x: i32, y: i32, direction: i8, top: i32 },
    Line { x1: i32, y1: i32, x2: i32, y2: i32, color: u8 },
    /// Dots scattered along a line. `around` is the colour of the four dots next to each.
    Scatter { x1: i32, y1: i32, x2: i32, y2: i32, color: u8, around: Option<u8>, spread: i32, seed: u16 },
    // These are in the coordinates of the original's 320 by 200 screen.
    Picture { image: AssetId, x: i32, y: i32 },
    Bar { x1: i32, y1: i32, x2: i32, y2: i32, color: u8, filled: bool },
    Text { x: i32, y: i32, text: String, color: Option<u8> },
}

/// One thing that an object drew. The two numbers find the same thing again in the next step, so
/// that the renderer can move it smoothly from the one place to the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub owner: ObjId,
    pub part: u16,
    pub shape: Shape,
}

impl Engine {
    pub fn add_shape(&mut self, shape: Shape) {
        let part = match self.draws.last() {
            Some(d) if d.owner == self.drawing => d.part + 1,
            _ => 0,
        };
        self.draws.push(Draw { owner: self.drawing, part, shape });
    }

    fn add_sprite(&mut self, id: ObjId, paint: Paint) {
        let Some(figure) = self.frame_id(id) else { return };
        let o = &self.objs[id];
        self.add_shape(Shape::Sprite { figure, x: o.x, y: o.y, direction: o.direction, paint });
    }

    fn fade(&self, id: ObjId) -> Option<(i32, i32)> {
        let o = &self.objs[id];
        (o.fade_count != 0).then_some((o.fade_count as i32, o.fade_max as i32))
    }

    /// Draws an object the way it looks when its type has no function of its own for that.
    pub fn draw_plain(&mut self, id: ObjId) {
        let paint = match self.fade(id) {
            Some((count, max)) => Paint::Fade { count, max },
            None => Paint::Plain,
        };
        self.add_sprite(id, paint);
    }

    pub fn draw_trans(&mut self, id: ObjId, count: i32, max: i32) {
        self.add_sprite(id, Paint::Fade { count, max });
    }

    pub fn draw_tint(&mut self, id: ObjId, tint: i32) {
        let tint = tint as AssetId;
        let paint = match self.fade(id) {
            Some((count, max)) => Paint::FadeTint { count, max, tint },
            None => Paint::Tint(tint),
        };
        self.add_sprite(id, paint);
    }

    pub fn draw_double_tint(&mut self, id: ObjId, tint: i32, second: i32) {
        let paint = match self.fade(id) {
            Some((count, max)) => Paint::FadeTint { count, max, tint: tint as AssetId },
            None => Paint::DoubleTint(tint as AssetId, second as AssetId),
        };
        self.add_sprite(id, paint);
    }

    pub fn draw_predator(&mut self, id: ObjId) {
        self.add_sprite(id, Paint::Predator);
    }

    /// Draws the chain from which something hangs, up to the ceiling.
    pub fn draw_above(&mut self, id: ObjId) {
        let Some(figure) = self.frame_id(id) else { return };
        let (_, y1, _, _) = self.picture_space(id);
        let (x, y, direction) = (self.objs[id].x, self.objs[id].y, self.objs[id].direction);
        let (mut to, mut top) = (x, (y1 - 400).max(0));
        self.foreground_intersect(x, y1, &mut to, &mut top);
        self.add_shape(Shape::Above { figure, x, y, direction, top });
    }

    /// Shows in the corner of the screen which special power the player has.
    pub fn draw_power_icon(&mut self, id: ObjId, image: i32) {
        if let Some(p) = self.player_of(id).filter(|_| image >= 0) {
            let (x, y) = (self.players[p].cx2 - 20, self.players[p].cy1 + 5);
            self.add_shape(Shape::Picture { image: image as AssetId, x, y });
        }
    }

    /// Shows a message at the top of the screen for a while.
    pub fn show_help(&mut self, text: &str) {
        self.help_text = text.to_string();
        self.help_frames = 0;
    }

    /// Runs the draw functions of everything in reach of the screen. What they do to the random
    /// numbers does not count, because not every screen draws the same.
    pub fn collect_draws(&mut self) {
        self.draws.clear();
        if !self.level.loaded {
            return;
        }
        let old_rand = self.rand_on;
        let old_cur = self.cur;
        self.level.first_active = None;
        if let Some(v) = self.players.first() {
            let (w, h) = (v.cx2 - v.cx1 + 1, v.cy2 - v.cy1 + 1);
            let (x, y) = (v.xoff(), v.yoff());
            let (mx, my) = (w / 4 + self.draw_margin.0, h / 4 + self.draw_margin.1);
            self.add_drawables(x - mx, y - my, x + w + mx, y + h + my);
        }
        for id in self.active_objects() {
            self.drawing = id;
            self.cur = id;
            if self.run_fun(id, FUN_DRAW, NIL).is_none() {
                self.draw_plain(id);
            }
        }
        self.cur = old_cur;
        self.rand_on = old_rand;
        if self.help_frames >= 0 {
            self.help_frames += 1;
            if self.help_frames > 39 {
                self.help_frames = -1;
            }
        }
    }
}
