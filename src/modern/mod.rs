//! The look of Disabuse for the whole game: the original's art in twice its size and in full
//! colour, with light, shadows and effects on top. Deanthecoder drew and wrote all of this first,
//! in C#, for <https://github.com/deanthecoder/Disabuse>. Each file here says which of his it follows.
//!
//! Nothing in here changes the game. It only looks at it, 60 times in a second, while the game
//! takes 15 steps.

mod actor;
mod alarm;
mod arrival;
mod art;
mod beams;
mod blood;
mod bloom;
mod debris;
mod effects;
mod fan;
mod fire;
mod gait;
mod guts;
mod hint;
mod lamps;
mod lighting;
mod melt;
mod occlusion;
mod paint;
mod panel;
mod parts;
mod report;
mod shots;
mod smoke;
mod sparks;
mod steam;
mod text;
mod things;
mod walls;
mod water;

use std::collections::BTreeMap;
use std::sync::Arc;

use actor::{Actors, Stance};
use alarm::Alarm;
use arrival::Arrival;
use art::{Art, Dye, Sprite};
use beams::Pose;
use bloom::Bloom;
use effects::Effects;
use gait::Pod;
use hint::Hint;
use lamps::{reach_of, tone_of, Bakery, Lamp};
use lighting::Lighting;
use occlusion::Occlusion;
use paint::{mix, noise, Tone};
use panel::Panel;
use shots::{Bolt, Hue, Spark};
use things::{Glow, Kind, Role, Thing, Things};
use walls::{Block, Blocks, Space, Walls, TILE};

use crate::assets::AssetId;
use crate::canvas::{blend, Canvas, Colors};
use crate::draw::{Paint, Shape};
use crate::engine::Engine;
use crate::eye::{Eye, Motion};
use crate::hud::Hud;
use crate::level::{FG_RAISED, FG_SEEN, FG_VALUE};
use crate::object::{ObjId, RUNNING, STOPPED};
use crate::spe::CHARACTER2;
use crate::stage::SCALE;

pub use melt::Melt;
pub use report::Report;

/// The part of the level that is on the canvas, in pixels of the canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Frame {
    fn new(eye: &Eye) -> Frame {
        let place = |v: f32| (v * SCALE as f32).round() as i32;
        Frame { x: place(eye.x), y: place(eye.y), w: eye.w * SCALE, h: eye.h * SCALE }
    }

    /// Whether a box shows: left, top, right and bottom.
    pub fn sees(&self, (x1, y1, x2, y2): (i32, i32, i32, i32)) -> bool {
        x2 >= self.x && x1 < self.x + self.w && y2 >= self.y && y1 < self.y + self.h
    }
}

/// How many pictures the effects count on for each step of the game.
pub const TICKS: i64 = 4;
/// How far the feet stand in the top of the floor, which is drawn from slightly above.
const INSET: i32 = 6;

/// A picture of an object, ready to be drawn.
struct Item {
    owner: ObjId,
    thing: Thing,
    sprite: Arc<Sprite>,
    dye: Dye,
    mirrored: bool,
    /// The corner of the picture and the place of the object, in pixels of the canvas.
    left: i32,
    top: i32,
    x: i32,
    y: i32,
    alpha: i32,
    predator: bool,
}

/// What the scripts draw with lines and dots.
#[derive(Default)]
struct Strokes {
    bolts: Vec<Bolt>,
    sparks: Vec<Spark>,
    /// Force fields: the column, the top and the bottom.
    fields: Vec<(i32, i32, i32)>,
    /// Everything else: two points and a colour.
    lines: Vec<(i32, i32, i32, i32, u32)>,
}

pub struct Modern {
    art: Art,
    things: Things,
    walls: Walls,
    bakery: Bakery,
    wall_lamps: Vec<Lamp>,
    occlusion: Occlusion,
    lighting: Lighting,
    blocks: Blocks,
    actors: Actors,
    bloom: Bloom,
    effects: Effects,
    alarm: Option<Alarm>,
    hint: Hint,
    panel: Panel,
    items: Vec<Item>,
    strokes: Strokes,
    /// What appears right now.
    arrivals: Vec<Arrival>,
    glows: Vec<Glow>,
    /// The tiles in front of the figures, and their pixels.
    raised: Vec<(Arc<Sprite>, i32, i32)>,
    front: Vec<(usize, u32)>,
    /// How an ant unfolds when its pod opens. The original has these pictures but never shows them.
    unfolding: Vec<AssetId>,
    /// How many steps the game has taken.
    steps: i64,
}

/// A line of light goes down the hand on a station where the game can be saved. (x, y) is the corner
/// of its glass.
fn scan_hand(on: &mut Canvas, x: i32, y: i32, age: i64) {
    if age >= 54 {
        return;
    }
    let centre = age as f32 / 3.0 - 3.0;
    for row in (-y).max(0)..12.min(on.h - y) {
        let strength = 1.0 - (row as f32 + 0.5 - centre).abs() / 3.0;
        if strength <= 0.0 {
            continue;
        }
        for column in x.max(0)..(x + 16).min(on.w) {
            let p = &mut on.pixels[((y + row) * on.w + column) as usize];
            // The pale hand catches more of it than the dark glass.
            let alpha = if *p & 255 > 48 { 94.0 } else { 15.0 };
            *p = mix(*p, 0x94fff4, (alpha * strength * strength) as i32);
        }
    }
}

/// Two fainter copies follow the player during super speed. Leaves only the player, and returns
/// whether there were any copies.
fn drop_copies(parts: &mut Vec<&Item>) -> bool {
    let (most, n) = (parts.iter().map(|i| i.alpha).max(), parts.len());
    parts.retain(|i| Some(i.alpha) == most);
    parts.len() < n
}

/// The picture of somebody with the small movements that the original leaves out, and where its
/// corner is. `legs` are those of the player. `way` is how far the whole body goes in this step.
#[allow(clippy::too_many_arguments)]
fn posed(
    e: &Engine,
    i: &Item,
    legs: bool,
    way: i32,
    tick: i64,
    pod: Option<&Pod>,
    holes: &[(i32, i32)],
    art: &mut Art,
    unfolding: &[AssetId],
    space: &Space,
) -> (Arc<Sprite>, i32, i32) {
    let o = &e.objs[i.owner];
    let (x, ant) = (i.x - 1, i.thing.kind == Kind::Ant);
    if let Some((pod, opening)) = pod.and_then(|p| Some((p, p.opening(tick)?))) {
        let (mut sprite, mut left, mut top) = (i.sprite.clone(), i.left, i.top);
        if pod.opened.is_some() && !unfolding.is_empty() {
            let id = unfolding[((opening * unfolding.len() as f32) as usize).min(unfolding.len() - 1)];
            let f = e.assets.figure(&e.files, id);
            let centre = if i.mirrored { f.forward.w - f.x_center - 1 } else { f.x_center };
            sprite = art.sprite(e, id, i.mirrored, i.dye);
            (left, top) = (x - centre * SCALE, i.y - sprite.h);
        }
        let (picture, dx, dy) = pod.picture(&sprite, i.x - left, space, tick);
        return (Arc::new(picture), left + dx, top + dy);
    }
    if ant && o.state == STOPPED {
        if let Some(s) = gait::breathing(&i.sprite, i.mirrored, i.owner.number() as i64, tick) {
            return (Arc::new(s), i.left - gait::IDLE_MARGIN, i.top);
        }
    }
    // Both boots are in the air in one of five pictures.
    let ceiling = ant && o.state as i32 == e.s.top_walk;
    let steps = if ant { o.state == RUNNING || ceiling } else { legs && o.state == RUNNING && o.frame % 5 != 4 };
    if steps && way != 0 {
        // They stand where the body is in the middle of this step.
        let offset = (o.x * SCALE - way - x).clamp(-12, 12);
        let s = gait::planted(&i.sprite, offset, if ant { 18 } else { 30 }, ceiling);
        return (Arc::new(s), i.left - offset.abs(), i.top);
    }
    if !holes.is_empty() {
        let side = if i.mirrored { -1 } else { 1 };
        return (Arc::new(parts::holed(&i.sprite, x - i.left, side, holes)), i.left, i.top);
    }
    (i.sprite.clone(), i.left, i.top)
}

impl Modern {
    pub fn new(e: &mut Engine, hud: &Hud) -> Modern {
        let art = Art::new(e);
        let mut find = |name| e.assets.register(&e.files, "art/ant.spe", name, CHARACTER2).ok();
        Modern {
            unfolding: ["hang0004.pcx", "hang0001.pcx", "hang0002.pcx"].iter().filter_map(|n| find(n)).collect(),
            panel: Panel::new(hud, &art.lifted),
            art,
            things: Things::default(),
            walls: Walls::default(),
            bakery: Bakery::default(),
            wall_lamps: Vec::new(),
            occlusion: Occlusion::default(),
            lighting: Lighting::default(),
            blocks: Blocks::default(),
            actors: Actors::default(),
            bloom: Bloom::default(),
            effects: Effects::default(),
            alarm: None,
            hint: Hint::default(),
            items: Vec::new(),
            strokes: Strokes::default(),
            arrivals: Vec::new(),
            glows: Vec::new(),
            raised: Vec::new(),
            front: Vec::new(),
            steps: 0,
        }
    }

    /// Call this after loading a level.
    pub fn enter(&mut self, e: &Engine, motion: &Motion) {
        self.steps = 0;
        self.panel.enter();
        self.things.update(e);
        self.look_at_walls(e);
        self.collect(e, 1.0, motion);
        let pose = self.player_pose(e);
        self.effects.enter(e, &self.things, &self.items, &self.walls, pose);
        self.restore(e);
        self.alarm = Some(Alarm::enter(e, &self.things));
        self.hint = Hint::default();
    }

    /// A saved game does not tell what was destroyed before. Compares it with the level as it was.
    fn restore(&mut self, e: &Engine) {
        let Some((pieces, first)) = e.level_contents(&e.level.start) else { return };
        if e.level.tick == first {
            return;
        }
        let kind_of = |name: &str| things::look_up(name, 0).kind;
        let all = e.all_objects();
        for p in pieces.iter().filter(|p| kind_of(&p.kind) == Kind::Turret) {
            let Some(otype) = e.type_names.iter().position(|n| **n == *p.kind) else { continue };
            if all.iter().any(|&id| e.objs[id].otype as usize == otype && (e.objs[id].x, e.objs[id].y) == (p.x, p.y)) {
                continue;
            }
            // Its pictures from all sides are the longest row.
            let row = e.types[otype].seq.iter().flatten().max_by_key(|s| s.len());
            let Some(&id) = row.and_then(|s| s.first()) else { continue };
            let dye = Dye::Tint(e.array_number("gun_tints", p.aitype.max(0) as usize) as AssetId);
            let f = e.assets.figure(&e.files, id);
            let sprite = self.art.sprite(e, id, false, dye);
            let (left, top) = ((p.x - f.x_center) * SCALE, (p.y + 1) * SCALE - sprite.h);
            self.effects.restore_wreck(&self.walls, &sprite, left, top);
        }
        for &id in &all {
            let o = &e.objs[id];
            let kind = self.things.of(o).kind;
            let same = pieces.iter().filter(|p| kind.is_robot() && kind_of(&p.kind) == kind);
            if let Some(p) = same.min_by_key(|p| (p.x - o.x).abs() + (p.y - o.y).abs()) {
                self.effects.restore_robot(id, p.hp);
            }
        }
    }

    /// Call this after each step of the game. `eye` is where the window looks.
    pub fn step(&mut self, e: &Engine, eye: &Eye, motion: &Motion) {
        // Finish what still happens in the old surroundings.
        let frame = Frame::new(eye);
        let last = self.steps * TICKS + TICKS - 1;
        self.effects.run(last, &Space { walls: &self.walls, blocks: &self.blocks }, &frame);
        self.steps += 1;
        self.things.update(e);
        self.look_at_walls(e);
        self.collect(e, 1.0, motion);
        let pose = self.player_pose(e);
        self.effects.notice(e, &self.things, &self.items, pose, self.steps * TICKS);
        self.effects.look_at_fields(&self.strokes.fields, self.steps * TICKS);
        if let Some(alarm) = &mut self.alarm {
            alarm.step(e, &self.things, self.steps * TICKS);
        }
    }

    /// Takes over the map and the light of everything that never moves.
    fn look_at_walls(&mut self, e: &Engine) {
        if !self.walls.update(e, &mut self.art) {
            return;
        }
        self.bakery.clear();
        self.occlusion.enter(&self.walls);
        let lamps = things::lamps_in_walls(e, &self.walls);
        let mut all: Vec<_> = lamps.iter().map(|l| l.reach).collect();
        all.extend(e.lights.iter().filter_map(|l| reach_of(&self.walls, l)));
        self.bakery.prepare(&self.walls, all);
        self.wall_lamps = lamps.into_iter().map(|l| l.baked(&mut self.bakery, &self.walls)).collect();
    }

    /// Draws the level as it is at this moment.
    pub fn draw(&mut self, e: &mut Engine, eye: &Eye, motion: &Motion, on: &mut Canvas) {
        self.look_at_walls(e);
        let tick = self.steps * TICKS + ((eye.part * TICKS as f32) as i64).min(TICKS - 1);
        let frame = Frame::new(eye);
        self.collect(e, eye.part, motion);
        self.effects.run(tick, &Space { walls: &self.walls, blocks: &self.blocks }, &frame);

        on.pixels.fill(0x0b111b);
        self.background(e, on, &frame);
        self.tiles(e, on, &frame);
        self.dust(on, &frame, tick);

        self.occlusion.begin(&frame);
        self.effects.on_wall(on, &frame, &self.walls, &mut self.occlusion, tick);
        self.lighting.lamps.clear();
        self.glows.clear();
        self.arrive(tick);
        self.lamps(e, eye, motion, tick);
        self.fixtures(on, &frame, tick);
        self.figures(e, &frame, motion, tick);

        let ambient = e.players.first().map_or(35, |v| v.ambient + e.ambient_ramp);
        let fill = e.focus().map(|id| {
            let o = &e.objs[id];
            let (dx, dy) = motion.lag(id, eye.part);
            let place = |v: i32, d: f32| ((v as f32 + d) * SCALE as f32).round() as i32;
            Lamp::new(place(o.x, dx), place(o.y, dy) - 34, 164, 136, Tone(0.27, 0.33, 0.41))
        });
        self.lighting.apply(
            on,
            &frame,
            &self.walls,
            &self.blocks,
            &mut self.occlusion,
            &mut self.actors,
            lighting::ambient(ambient),
            fill,
        );
        let space = Space { walls: &self.walls, blocks: &self.blocks };
        self.effects.on_floor(on, &frame, &self.lighting, &space, tick);
        for a in self.actors.all_mut() {
            a.draw_forward_shadow(on, &frame, &self.walls, &self.blocks);
        }
        self.lighting.failing_strips(on, &frame);
        self.lighting.bulbs(on, &frame, &self.blocks);
        self.standing_light(e, on, &frame, tick);
        self.hint.draw(e, &self.items, on, &frame, tick);
        for g in &self.glows {
            on.glow(g.x - frame.x, g.y - frame.y, g.rx, g.ry, g.color, g.strength);
        }
        self.effects.behind(on, &frame, &self.lighting, &space, tick);
        Self::remember_raised(&self.raised, &mut self.front, on);
        // Steps are behind the figures. The light on a robot is right in front of it.
        self.arrivals.iter().filter(|a| a.figure.is_none()).for_each(|a| a.draw(on, &frame));
        for (i, a) in self.actors.all().iter().enumerate() {
            a.draw(on, &frame);
            self.arrivals.iter().filter(|a| a.figure == Some(i)).for_each(|a| a.draw(on, &frame));
            self.effects.reflect(on, &frame, a);
        }
        self.effects.in_front(on, &frame, &space, tick);
        self.shining(on, &frame, tick);
        self.effects.on_top(on, &frame, &self.lighting, &self.strokes.bolts, tick);
        for &(at, p) in &self.front {
            on.pixels[at] = p;
        }
        self.bloom.apply(on);
        self.effects.shake(on, tick);
        self.flash(e, on);
        if let Some(age) = self.effects.dead_for(tick) {
            panel::signal_lost(on, age);
        }
        self.panel.run(e, tick);
    }

    /// Time runs at half speed for a moment after the player has died.
    pub fn slow(&self) -> bool {
        self.effects.dead_for(self.steps * TICKS).is_some_and(|age| age < 30)
    }

    /// The colours for pictures that the scripts put on the screen.
    pub fn colors(&self) -> &Colors {
        &self.art.lifted
    }

    /// Draws the status bar and messages.
    pub fn overlay(&self, e: &Engine, on: &mut Canvas) {
        self.panel.draw(e, on, &self.lighting);
        panel::message(e, on);
    }

    pub fn sight(&self, on: &mut Canvas, at: (f32, f32)) {
        panel::sight(on, at);
    }

    pub fn pause(&self, on: &mut Canvas) {
        panel::pause(on);
    }

    /// Finds the pictures for everything that the scripts have drawn. `part` is how much of the time
    /// between two steps has passed.
    fn collect(&mut self, e: &Engine, part: f32, motion: &Motion) {
        self.items.clear();
        let strokes = &mut self.strokes;
        strokes.bolts.clear();
        strokes.sparks.clear();
        strokes.fields.clear();
        strokes.lines.clear();
        let scale = SCALE as f32;
        for (n, d) in e.draws.iter().enumerate() {
            let Some(o) = e.objs.get(d.owner) else { continue };
            let thing = self.things.of(o);
            let first = n == 0 || e.draws[n - 1].owner != d.owner;
            let last = e.draws.get(n + 1).is_none_or(|next| next.owner != d.owner);
            match d.shape {
                Shape::Sprite { .. } => {}
                Shape::Line { x1, y1, x2, y2, color: index } => {
                    let color = self.art.lifted[index as usize];
                    let [x1, y1, x2, y2] = [x1, y1, x2, y2].map(|v| v * SCALE);
                    if thing.kind != Kind::Laser {
                        strokes.lines.push((x1, y1, x2, y2, color));
                    } else if last {
                        // The brightest line is the last one. The shot flies along it during this step.
                        let (dx, dy) = ((x2 - x1) as f32, (y2 - y1) as f32);
                        let length = dx.hypot(dy).max(1.0);
                        strokes.bolts.push(Bolt {
                            x: x1 as f32 + dx * part,
                            y: y1 as f32 + dy * part,
                            way: (dx / length, dy / length),
                            hue: Hue::of(self.art.original[index as usize]),
                        });
                    }
                    continue;
                }
                Shape::Scatter { x1, y1, x2, y2, color, spread, .. } if first => {
                    let [x1, y1, x2, y2] = [x1, y1, x2, y2].map(|v| v * SCALE);
                    if thing.kind == Kind::Field {
                        // The marker hangs just below the ceiling. Let the field reach it.
                        let ceiling = (1..=TILE.1).find(|h| self.walls.solid(x1, y1 - h));
                        strokes.fields.push((x1, y1 + 1 - ceiling.unwrap_or(1), y2 + SCALE + INSET));
                    } else {
                        let rgb = self.art.lifted[color as usize];
                        let light = (rgb >> 16 & 255).max(rgb >> 8 & 255).max(rgb & 255);
                        let hue = if thing.kind == Kind::Plasma { Hue::Violet } else { Hue::Blue };
                        strokes.sparks.push(Spark {
                            from: (x1, y1),
                            to: (x2, y2),
                            hue,
                            power: light as f32 / 255.0,
                            spread: 6.0 + (2 << spread.clamp(0, 4)) as f32,
                        });
                    }
                    continue;
                }
                _ => continue,
            }
            let Shape::Sprite { figure, x, y, direction, paint } = d.shape else { continue };
            let f = e.assets.figure(&e.files, figure);
            let im = f.image(direction as i32);
            if im.w == 0 || im.h == 0 {
                continue;
            }
            let dye = match thing.role {
                Role::HiddenWall | Role::Mural => Dye::Steel,
                _ => Dye::of(paint),
            };
            let sprite = self.art.sprite(e, figure, direction < 0, dye);
            let alpha = match paint {
                Paint::Fade { count, max } | Paint::FadeTint { count, max, .. } => 255 - 255 * count / max.max(1),
                _ => 255,
            };
            let left = if direction < 0 { x - (im.w - f.x_center - 1) } else { x - f.x_center };
            let (dx, dy) = motion.lag(d.owner, part);
            let place = |v: i32, d: f32| ((v as f32 + d) * scale).round() as i32;
            self.items.push(Item {
                owner: d.owner,
                thing,
                sprite,
                dye,
                mirrored: direction < 0,
                left: place(left, dx),
                top: place(y - im.h + 1, dy),
                x: place(x, dx) + 1,
                y: place(y + 1, dy),
                alpha: alpha.clamp(0, 255),
                predator: paint == Paint::Predator,
            });
        }

        self.blocks.0.clear();
        for i in self.items.iter().filter(|i| matches!(i.thing.role, Role::Door | Role::HiddenWall)) {
            let a = i.sprite.area;
            let ramp = e.type_names[e.objs[i.owner].otype as usize].contains("RAMP");
            let shade = (!ramp && a.0 < a.2).then_some((i.left + a.0, i.top + a.1, i.left + a.2, i.top + a.3));
            self.blocks.0.push(Block { left: i.left, top: i.top, sprite: i.sprite.clone(), shade });
        }
    }

    /// What the player looks like right now, legs and arms together.
    fn player_pose(&self, e: &Engine) -> Option<Pose> {
        let focus = e.focus()?;
        let mine = |i: &&Item| {
            i.thing.role == Role::Player && (i.owner == focus || e.objs[focus].objs.contains(&i.owner))
        };
        let mut parts: Vec<&Item> = self.items.iter().filter(mine).collect();
        drop_copies(&mut parts);
        let left = parts.iter().map(|i| i.left).min()?;
        let top = parts.iter().map(|i| i.top).min()?;
        let right = parts.iter().map(|i| i.left + i.sprite.w).max()?;
        let bottom = parts.iter().map(|i| i.top + i.sprite.h).max()?;
        let w = right - left;
        let mut pixels = vec![0; (w * (bottom - top)) as usize];
        for i in parts {
            for (k, &p) in i.sprite.pixels.iter().enumerate().filter(|(_, p)| **p != 0) {
                let (x, y) = (k as i32 % i.sprite.w + i.left - left, k as i32 / i.sprite.w + i.top - top);
                pixels[(y * w + x) as usize] = p;
            }
        }
        Some(Pose { w, pixels, left, top: top + INSET })
    }

    /// The far background scrolls at its own speed.
    fn background(&mut self, e: &Engine, on: &mut Canvas, frame: &Frame) {
        let l = &e.level;
        let Some(first) = self.art.back(e, 0) else { return };
        let (w, h) = (first.w.max(1), first.h.max(1));
        let (x, y) = (frame.x * l.bg_xmul / l.bg_xdiv.max(1), frame.y * l.bg_ymul / l.bg_ydiv.max(1));
        for j in y / h..=(y + frame.h - 1) / h {
            for i in x / w..=(x + frame.w - 1) / w {
                if let Some(tile) = self.art.back(e, l.get_bg(i, j)) {
                    tile.draw(on, i * w - x, j * h - y);
                }
            }
        }
    }

    fn tiles(&mut self, e: &mut Engine, on: &mut Canvas, frame: &Frame) {
        self.raised.clear();
        for j in frame.y / TILE.1..=(frame.y + frame.h - 1) / TILE.1 {
            for i in frame.x / TILE.0..=(frame.x + frame.w - 1) / TILE.0 {
                let tile = e.level.fg_at(i, j);
                if tile & FG_VALUE == 0 {
                    continue;
                }
                let sprite = self.art.tile(e, tile & FG_VALUE);
                let (x, y) = (i * TILE.0 - frame.x, j * TILE.1 - frame.y);
                sprite.draw(on, x, y);
                e.level.put_fg(i, j, tile | FG_SEEN);
                if tile & FG_RAISED != 0 {
                    self.raised.push((sprite, x, y));
                }
            }
        }
    }

    /// Some tiles stand in front of the figures. Remembers what these look like in their light.
    fn remember_raised(raised: &[(Arc<Sprite>, i32, i32)], front: &mut Vec<(usize, u32)>, on: &Canvas) {
        front.clear();
        for (sprite, x, y) in raised {
            for v in y.max(&0) - y..sprite.h.min(on.h - y) {
                for u in x.max(&0) - x..sprite.w.min(on.w - x) {
                    if sprite.opaque(u, v) {
                        let at = ((y + v) * on.w + x + u) as usize;
                        front.push((at, on.pixels[at]));
                    }
                }
            }
        }
    }

    /// Motes drift through the open air between the wall and the figures.
    fn dust(&self, on: &mut Canvas, frame: &Frame, tick: i64) {
        let (w, h) = (frame.w as f64 + 2.0, frame.h as f64);
        let seconds = tick as f64 / 60.0;
        for i in 0..52 * frame.w as i64 / 640 {
            let seed = 1 + i * 6;
            let n = |k: i64| noise(seed + k) as f64;
            let depth = n(0);
            let pace = 0.62 + 0.32 * depth;
            let y = (h * n(1) + seconds * (4.0 + 10.0 * n(2)) - frame.y as f64 * pace).rem_euclid(h);
            let drift = seconds * (12.0 * n(3) - 4.0);
            let sway = 6.0 * (seconds * (0.5 + depth) + std::f64::consts::TAU * n(4)).sin();
            let x = (w * n(5) + drift + sway - frame.x as f64 * pace).rem_euclid(w) as i32 - 1;
            let alpha = ((42.0 + 76.0 * depth) * (y.min(h - y) / 32.0).min(1.0)) as i32;
            for x in x..=x + (depth > 0.65) as i32 {
                if !self.walls.solid(frame.x + x, frame.y + y as i32) {
                    on.touch(x, y as i32, 0xfff4db, alpha);
                }
            }
        }
    }

    /// Puts together everything that gives light.
    fn lamps(&mut self, e: &Engine, eye: &Eye, motion: &Motion, tick: i64) {
        let scale = SCALE as f32;
        let mut flashes = Vec::new();
        for id in e.active_objects() {
            let o = &e.objs[id];
            if self.things.of(o).kind == Kind::ExplosionLight {
                flashes.extend(o.lights.iter().copied());
                let power = match o.aistate_time {
                    0 | 1 => 1.0,
                    t => (1.0 - (t - 1) as f32 * 0.3).max(0.1),
                };
                let (x, y) = (o.x * SCALE, (o.y - 12) * SCALE);
                let lamp = Lamp::new(x, y, 224, 200, Tone(1.55, 0.74, 0.32)).dimmed(power);
                self.lighting.lamps.push(lamp);
            }
        }
        for l in e.lights.iter().filter(|l| !flashes.contains(&l.id)) {
            let Some(reach) = reach_of(&self.walls, l) else { continue };
            let (dx, dy) = motion.light_lag(l.id, eye.part);
            let mut lamp = Lamp::fill(reach, tone_of(l));
            if let Some(&(x, y)) = self.effects.vent_lamps.get(&l.id) {
                (lamp.reach.x, lamp.reach.y, lamp.tone) = (x, y - 7, Tone(0.43, 0.61, 0.72));
            }
            if (dx, dy) == (0.0, 0.0) {
                lamp = lamp.baked(&mut self.bakery, &self.walls);
            } else {
                lamp.reach.x += (dx * scale).round() as i32;
                lamp.reach.y += (dy * scale).round() as i32;
            }
            self.lighting.lamps.push(lamp);
        }
        let lamps = &mut self.lighting.lamps;
        match &self.alarm {
            Some(alarm) => {
                lamps.extend(self.wall_lamps.iter().map(|l| alarm.strip(l.clone().at_tick(tick), tick)));
                alarm.lamps(lamps, &mut self.bakery, &self.walls, tick);
            }
            None => lamps.extend(self.wall_lamps.iter().map(|l| l.clone().at_tick(tick))),
        }
        for i in &self.items {
            let o = &e.objs[i.owner];
            things::light_up(
                i.thing,
                o,
                o.state == RUNNING,
                (i.x - 1, i.y),
                i.sprite.h,
                tick,
                &mut self.bakery,
                &self.walls,
                lamps,
                &mut self.glows,
            );
        }
        lamps.extend(self.strokes.bolts.iter().map(Bolt::lamp));
        self.strokes.sparks.iter().for_each(|s| s.lamps(lamps));
        for &(x, top, bottom) in &self.strokes.fields {
            lamps.push(Lamp::new(x, (top + bottom) / 2, 94, bottom - top + 18, Tone(0.37, 0.48, 1.05)));
        }
        lamps.extend(self.arrivals.iter().map(Arrival::lamp));
        self.effects.lamps(lamps, tick);
    }

    /// Finds the steps and robots that appear right now.
    fn arrive(&mut self, tick: i64) {
        self.arrivals.clear();
        for i in &self.items {
            let (phase, top) = match i.thing.kind {
                Kind::Step => (self.effects.step_phase(i.owner, tick), i.top),
                // The script fades it in, one step after the other.
                Kind::Cleaner if i.alpha < 255 => {
                    let part = tick.rem_euclid(TICKS) as f32 / arrival::ROBOT as f32;
                    (Some((i.alpha as f32 / 255.0 + part).min(1.0)), i.top + INSET)
                }
                _ => continue,
            };
            let Some(phase) = phase else { continue };
            self.arrivals.push(Arrival { sprite: i.sprite.clone(), left: i.left, top, phase, figure: None });
        }
    }

    /// Draws what hangs on the wall, before the light.
    fn fixtures(&mut self, on: &mut Canvas, frame: &Frame, tick: i64) {
        for i in &self.items {
            let (x, y) = (i.left - frame.x, i.top - frame.y);
            match i.thing.role {
                // Guns stand out from the wall. They are figures.
                Role::Fixture if i.thing.kind == Kind::Turret => continue,
                Role::Fixture | Role::Door | Role::HiddenWall => self.occlusion.add(&i.sprite, i.left, i.top),
                Role::Mural => {}
                _ => continue,
            }
            // The player can stand on a step at once, so it can be seen from the start.
            let phase = self.effects.step_phase(i.owner, tick);
            let alpha = phase.map_or(i.alpha, |p| 110 + (145.0 * p) as i32);
            if alpha < 255 {
                i.sprite.draw_faded(on, x, y, alpha);
            } else {
                i.sprite.draw(on, x, y);
            }
            if i.thing.kind == Kind::Station {
                let mirrored = i.sprite.pixel(14, 50) == 0;
                let left = if mirrored { i.sprite.w - 30 } else { 14 };
                scan_hand(on, x + left, y + 44, (tick + i.x as i64).rem_euclid(300));
            }
        }
    }

    /// Puts together everybody who moves.
    fn figures(&mut self, e: &Engine, frame: &Frame, motion: &Motion, tick: i64) {
        self.actors.clear();
        for i in self.items.iter().filter(|i| i.thing.kind == Kind::Turret) {
            let (y, round) = (i.top + i.sprite.h, i.sprite.h / 2);
            let stance = Stance { x: i.x - 1, y, alpha: i.alpha, round, mounted: true, ..Stance::default() };
            self.actors.add(stance, &[(i.sprite.clone(), i.left, i.top)]);
        }
        self.effects.parts.show(&mut self.actors, frame, false);
        for r in &self.effects.rests {
            let stance = Stance { x: r.x, y: r.y, inset: INSET, grounded: true, alpha: r.alpha(tick), ..Stance::default() };
            self.actors.add(stance, &[(r.sprite.clone(), r.left, r.top + INSET)]);
        }
        let focus = e.focus();
        let mut order: Vec<ObjId> = Vec::new();
        let mut parts: BTreeMap<ObjId, Vec<&Item>> = BTreeMap::new();
        for i in &self.items {
            if !matches!(i.thing.role, Role::Player | Role::Walker | Role::Flyer) || i.predator {
                continue;
            }
            // The arms belong to the legs.
            let owner = match focus {
                Some(f) if i.thing.role == Role::Player && e.objs[f].objs.contains(&i.owner) => f,
                _ => i.owner,
            };
            parts.entry(owner).or_insert_with(|| {
                order.push(owner);
                Vec::new()
            });
            parts.entry(owner).and_modify(|p| p.push(i));
        }
        let space = Space { walls: &self.walls, blocks: &self.blocks };
        let mut armor = true;
        for owner in order {
            let mut items = parts.remove(&owner).unwrap_or_default();
            let mine = Some(owner) == focus;
            if mine && std::mem::take(&mut armor) {
                self.effects.parts.show(&mut self.actors, frame, true);
            }
            let copies = mine && drop_copies(&mut items);
            let body = items.iter().find(|i| i.owner == owner).unwrap_or(&items[0]);
            let (x, y) = (body.x, body.y);
            let grounded = (-3..6).any(|d| space.solid(x, y + d) && !space.solid(x, y + d - 1));
            let hangs = body.thing.kind == Kind::Ant && space.solid(x, body.top - 4) && !space.solid(x, y + 8);
            let inset = if body.thing.role == Role::Flyer || hangs { 0 } else { INSET };
            let way = motion.moved(owner);
            let sprites: Vec<_> = items
                .iter()
                .map(|i| {
                    let legs = mine && i.owner == owner;
                    let pod = self.effects.pod(i.owner);
                    let holes = self.effects.holes(i.owner);
                    let (sprite, left, top) =
                        posed(e, i, legs, way.0, tick, pod, holes, &mut self.art, &self.unfolding, &space);
                    (sprite, left, top + inset)
                })
                .collect();
            // A teleporter takes the player apart, so there is no need to fade.
            let rows = self.effects.visible_rows().filter(|_| mine);
            if copies && rows.is_none() {
                for (back, alpha) in [(2, 80), (1, 160)] {
                    let (dx, dy) = (way.0 * SCALE * back / 2, way.1 * SCALE * back / 2);
                    if (dx, dy) != (0, 0) {
                        let copy: Vec<_> = sprites.iter().map(|(s, u, v)| (s.clone(), u - dx, v - dy)).collect();
                        let stance = Stance { x: x - dx, y: y - dy, inset, alpha, ..Stance::default() };
                        self.actors.add(stance, &copy);
                    }
                }
            }
            let alpha = if rows.is_some() { 255 } else { body.alpha };
            let kind = body.thing.kind;
            let area = body.sprite.area;
            let round = if kind == Kind::Boulder { (area.3 - area.1) / 2 } else { 0 };
            let stance = Stance {
                x,
                y,
                inset,
                grounded,
                alpha,
                round,
                mounted: self.effects.pod(owner).is_some_and(|p| p.opening(tick).is_some()),
                armored: kind == Kind::Juggernaut,
                heavy: kind == Kind::Boulder || kind.is_robot(),
                loose: false,
            };
            self.actors.add(stance, &sprites);
            if kind == Kind::Cleaner {
                // This is the one that appears here, if any does.
                let figure = Some(self.actors.all().len() - 1);
                let arrivals = self.arrivals.iter_mut().filter(|a| a.left == body.left && a.top == body.top + INSET);
                arrivals.for_each(|a| a.figure = figure);
            }
            let Some(a) = self.actors.all_mut().last_mut() else { continue };
            if let Some((from, to)) = rows {
                a.keep_rows(from, to);
            }
            // The tail of an ant that drops from its pod is still behind the ceiling.
            let state = e.objs[owner].state as i32;
            if body.thing.kind == Kind::Ant && (state == e.s.fall_start || state == e.s.falling) {
                a.hide_above(&self.walls);
            }
        }
        if armor {
            self.effects.parts.show(&mut self.actors, frame, true);
        }
    }

    /// Light that stands in the air: force fields, the way out of the level and bubbles in the lava.
    fn standing_light(&self, e: &Engine, on: &mut Canvas, frame: &Frame, tick: i64) {
        for &(x, top, bottom) in &self.strokes.fields {
            beams::force_field(on, frame, x, top, bottom, tick);
        }
        for i in &self.items {
            let (x, y) = (i.x - frame.x, i.y - frame.y);
            match (i.thing.kind, i.thing.role) {
                (Kind::Lava, _) => {
                    let side = if e.objs[i.owner].direction < 0 { -1 } else { 1 };
                    let id = (e.objs[i.owner].x * 7 + e.objs[i.owner].y) as i64;
                    beams::lava_bubbles(on, x, i.top - frame.y, side, id, tick);
                }
                (Kind::Exit, Role::Fixture) => {
                    // The machine that hangs above it.
                    let top = self.items.iter().filter(|t| t.thing.kind == Kind::ExitTop && (t.x - i.x).abs() < 60);
                    let height = top.map(|t| i.y - t.y).filter(|h| *h > 0).min().unwrap_or(110);
                    beams::exit_motes(on, x, y, height.min(260), tick, 0);
                }
                _ => {}
            }
        }
    }

    /// Draws everything that has its own light.
    fn shining(&self, on: &mut Canvas, frame: &Frame, tick: i64) {
        for i in &self.items {
            let (x, y) = (i.left - frame.x, i.top - frame.y);
            if i.predator {
                for v in y.max(0)..(y + i.sprite.h).min(on.h - 4) {
                    for u in x.max(0)..(x + i.sprite.w).min(on.w) {
                        if i.sprite.opaque(u - x, v - y) {
                            let at = (v * on.w + u) as usize;
                            on.pixels[at] = blend(on.pixels[at + 4 * on.w as usize], 0x9fe8ff, 16);
                        }
                    }
                }
                continue;
            }
            match (i.thing.role, i.thing.kind) {
                // The effects have their own fire, smoke and motes.
                (Role::Blast | Role::Cloud, _) | (Role::Beam, Kind::Exit) => {}
                (Role::Beam, _) => beams::beam(on, &i.sprite, x, y, i.alpha as u32),
                (Role::Pickup | Role::Shot, _) => i.sprite.draw_faded(on, x, y, i.alpha),
                (_, Kind::Rocket) => {
                    if let Some(way) = self.effects.way(i.owner) {
                        shots::rocket_flame(on, x + i.sprite.w / 2, y + i.sprite.h / 2, way);
                    }
                }
                (_, Kind::Disc) => {
                    on.glow(x + i.sprite.w / 2, y + i.sprite.h / 2, 26, 20, 0x78b4ff, 120.0);
                }
                _ => {}
            }
        }
        for &(x1, y1, x2, y2, color) in &self.strokes.lines {
            on.streak(x1 - frame.x, y1 - frame.y, x2 - frame.x, y2 - frame.y, color, SCALE);
        }
        self.strokes.sparks.iter().for_each(|s| s.draw(on, frame, tick));
    }

    /// Scripts can fill the whole view with one colour for a moment. This only lets it shine through.
    fn flash(&self, e: &Engine, on: &mut Canvas) {
        let Some(color) = e.players.first().map(|v| v.draw_solid).filter(|c| (0..256).contains(c)) else { return };
        let color = self.art.lifted[color as usize];
        on.pixels.iter_mut().for_each(|p| *p = blend(*p, color, 90));
    }
}
