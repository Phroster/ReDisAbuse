//! Everything that flies, burns, bleeds and smokes around the game. The game knows nothing of it:
//! after each of its steps, this looks at what has changed, such as a wall that is gone, and starts
//! the effects for it. When they start and how strong they are follows `Factory.cs`, `Ant.cs`,
//! `AntRemains.cs` and `PlayerDeath.cs` of Disabuse.

use std::collections::BTreeMap;
use std::sync::Arc;

use rayon::prelude::*;

use super::actor::Actor;
use super::arrival;
use super::art::Sprite;
use super::beams::{Crossing, Pose, Rebirth, Transfer};
use super::blood::{Pool, WallBlood};
use super::debris::Debris;
use super::fan::Fan;
use super::fire::{Fire, Torch};
use super::gait::Pod;
use super::guts::{self, Strand};
use super::lamps::{Bulb, Lamp};
use super::lighting::Lighting;
use super::occlusion::Occlusion;
use super::paint::{noise, Dice, Tone};
use super::parts::{self, Parts, Wreck};
use super::shots::{self, Bolt, Flash, Hue};
use super::smoke::{Dust, Layer, Puff};
use super::sparks::{Burst, Sort};
use super::steam::{Vent, Wake};
use super::things::{pickup_light, Kind, Role, Thing, Things};
use super::walls::{Space, Walls};
use super::water::{Patch, Tracks};
use super::{fan, steam, water, Frame, Item, INSET, TICKS};
use crate::canvas::Canvas;
use crate::engine::Engine;
use crate::object::{LightId, ObjId, Object, DIEING, RUNNING};
use crate::stage::SCALE;

/// Nobody runs this far in one step.
const JUMP: i32 = 200;
/// How long the glow around the player lasts after a hit.
const HIT: i64 = 30;
/// How long what is left of somebody stays on the floor, in ticks.
const REST: i64 = 600;
/// Shots reach their target in the last moment between two steps.
const ARRIVAL: i64 = TICKS - 1;
/// How far the player usually runs in one tick.
const RUN: f32 = 4.5;
/// More fires than this never burn at the same time.
const FIRES: usize = 10;

/// What an object looked like when it was last drawn, and where the corner of the picture was.
#[derive(Clone)]
struct Look {
    sprite: Arc<Sprite>,
    left: i32,
    top: i32,
}

impl Look {
    fn centre(&self) -> (i32, i32) {
        (self.left + self.sprite.w / 2, self.top + self.sprite.h / 2)
    }

    fn near(&self, x: i32, y: i32, margin: i32) -> bool {
        x >= self.left - margin
            && x < self.left + self.sprite.w + margin
            && y >= self.top - margin
            && y < self.top + self.sprite.h + margin
    }
}

/// An object as it was after the last step. Places are in pixels of the canvas.
struct Seen {
    thing: Thing,
    x: i32,
    y: i32,
    hp: u16,
    state: u16,
    aistate: u16,
    frame: i16,
    side: i32,
    yvel: i32,
    part: u8,
    look: Option<Look>,
}

/// Something that moves during this step.
#[derive(Clone, Copy)]
struct Mover {
    id: ObjId,
    thing: Thing,
    from: (f32, f32),
    to: (f32, f32),
    /// From its place to the middle of its picture.
    middle: (f32, f32),
}

impl Mover {
    fn at(&self, t: f32) -> (f32, f32) {
        let between = |a: f32, b: f32| a + (b - a) * t;
        let (x, y) = (between(self.from.0, self.to.0), between(self.from.1, self.to.1));
        (x + self.middle.0, y + self.middle.1)
    }

    /// Pixels in one tick.
    fn speed(&self) -> (f32, f32) {
        ((self.to.0 - self.from.0) / TICKS as f32, (self.to.1 - self.from.1) / TICKS as f32)
    }

    fn close_to(&self, x: i32, y: i32, far: f32) -> bool {
        (self.to.0 - x as f32).abs() < far && (self.to.1 - y as f32).abs() < far
    }
}

/// Light for a moment.
struct Glare {
    x: i32,
    y: i32,
    reach: (i32, i32),
    tone: Tone,
    tick: i64,
    life: i64,
}

/// A part of a body that has come to rest.
pub struct Rest {
    pub sprite: Arc<Sprite>,
    pub left: i32,
    pub top: i32,
    pub x: i32,
    pub y: i32,
    start: i64,
    fall: f32,
    /// Smoke still comes out of it.
    burnt: bool,
}

impl Rest {
    pub fn alpha(&self, tick: i64) -> i32 {
        ((REST - (tick - self.start)) * 3).clamp(0, 255) as i32
    }
}

/// What killed somebody. The scripts have different pictures for each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum End {
    Vanished,
    Burnt,
    Shocked,
    Shot,
}

impl End {
    /// The parts of bodies come in threes for each of the four.
    fn of(part: u8) -> End {
        match part.saturating_sub(1) / 3 {
            0 => End::Vanished,
            1 => End::Burnt,
            2 => End::Shocked,
            _ => End::Shot,
        }
    }
}

/// The player, as far as the effects need to know.
#[derive(Clone, Copy, Default)]
struct Me {
    id: ObjId,
    x: i32,
    y: i32,
    side: i32,
    hp: i32,
    most: i32,
    alive: bool,
    moving: bool,
    runs: bool,
}

type Act = Box<dyn FnOnce(&mut Effects, &Space, i64)>;

#[derive(Default)]
pub struct Effects {
    /// All moments up to this one are over.
    tick: i64,
    later: Vec<(i64, Act)>,
    seen: BTreeMap<ObjId, Seen>,
    movers: Vec<Mover>,
    me: Me,
    pose: Option<Pose>,

    bursts: Vec<Burst>,
    puffs: Vec<Puff>,
    dust: Vec<Dust>,
    debris: Vec<Debris>,
    pub parts: Parts,
    wrecks: Vec<Wreck>,
    /// How much robots can take before the first hit.
    most: BTreeMap<ObjId, i32>,
    /// When steps have appeared.
    steps: BTreeMap<ObjId, i64>,
    /// Force fields that are on: the column, the top and the bottom.
    fields: Vec<(i32, i32, i32)>,
    fires: Vec<Fire>,
    torches: BTreeMap<ObjId, Torch>,
    glares: Vec<Glare>,
    flashes: Vec<Flash>,
    blood: WallBlood,
    pools: Vec<Pool>,
    strands: Vec<Strand>,
    pub rests: Vec<Rest>,
    transfers: Vec<Transfer>,
    crossings: Vec<Crossing>,
    rebirth: Option<Rebirth>,
    pods: BTreeMap<ObjId, Pod>,
    vents: Vec<Vent>,
    /// The lamps below the vents shine up through their grilles.
    pub vent_lamps: BTreeMap<LightId, (i32, i32)>,
    patches: Vec<Patch>,
    fans: Vec<Fan>,
    tracks: Tracks,
    smoke: Layer,
    hit: Option<i64>,
    jolt: Option<(i64, f32)>,
    /// When the player died.
    died: Option<i64>,
    next_spark: i64,
}

/// The name of a part of a body ends with its number, as in `AD_10`.
fn part_number(name: &str) -> u8 {
    name.rsplit('_').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn place(o: &Object) -> (i32, i32) {
    (o.x * SCALE + 1, (o.y + 1) * SCALE)
}

/// Where the plates of a robot are.
fn plates(kind: Kind) -> &'static [(i32, i32)] {
    if kind == Kind::Cleaner { &parts::CLEANER } else { &parts::JUGGERNAUT }
}

fn looks(items: &[Item]) -> BTreeMap<ObjId, Look> {
    let mut all = BTreeMap::new();
    for i in items {
        all.entry(i.owner).or_insert_with(|| Look { sprite: i.sprite.clone(), left: i.left, top: i.top });
    }
    all
}

fn see(e: &Engine, o: &Object, thing: Thing, look: Option<Look>) -> Seen {
    let (x, y) = place(o);
    let part = match thing.kind {
        Kind::Remains | Kind::PlayerRemains => part_number(&e.type_names[o.otype as usize]),
        _ => 0,
    };
    let (state, aistate, frame) = (o.state, o.aistate, o.frame);
    let side = if o.direction < 0 { -1 } else { 1 };
    Seen { thing, x, y, hp: o.hp, state, aistate, frame, side, yvel: o.yvel, part, look }
}

impl Effects {
    /// Starts anew in a level.
    pub fn enter(&mut self, e: &Engine, things: &Things, items: &[Item], walls: &Walls, pose: Option<Pose>) {
        *self = Effects { smoke: std::mem::take(&mut self.smoke), ..Effects::default() };
        let mut looks = looks(items);
        for id in e.all_objects() {
            let o = &e.objs[id];
            self.seen.insert(id, see(e, o, things.of(o), looks.remove(&id)));
        }
        self.look_at_pods(e, 0);
        let first = e.level.name.to_lowercase().contains("level01");
        for l in &e.lights {
            let Some((x, y)) = steam::locate(e, walls, l) else { continue };
            self.vent_lamps.insert(l.id, (x, y));
            if !self.vents.iter().any(|v| (v.x - x).abs() < 40 && (v.y - y).abs() < 12) {
                self.vents.push(Vent::new(x, y));
            }
        }
        self.patches = water::place(walls, &self.vents, first);
        self.fans = fan::place(walls, first);
        for (&id, s) in self.seen.iter().filter(|(_, s)| s.thing.kind.is_robot()) {
            self.most.insert(id, s.hp as i32);
        }
        self.look_at_me(e);
        self.pose = pose;
        self.come_back();
    }

    /// A gun that is already gone in a saved game leaves its wreck. The corner of its picture is at
    /// (left, top).
    pub fn restore_wreck(&mut self, walls: &Walls, gun: &Sprite, left: i32, top: i32) {
        self.wrecks.push(Wreck::new(walls, gun, left, top, None).0);
    }

    /// What a robot in a saved game could take before the first hit.
    pub fn restore_robot(&mut self, id: ObjId, hp: i32) {
        let most = self.most.entry(id).or_default();
        *most = hp.max(*most);
    }

    /// Finds the pods, and those that have just opened.
    fn look_at_pods(&mut self, e: &Engine, tick: i64) {
        let hanging = e.s.hanging as u16;
        let seen = &self.seen;
        self.pods.retain(|id, pod| {
            let moved = |s: &&Seen| s.state == hanging && !pod.belongs(s.x, s.y);
            // A switch can move an ant and its pod to another place.
            if let Some(s) = seen.get(id).filter(moved) {
                *pod = Pod::new(s.x, s.y);
            }
            seen.contains_key(id)
        });
        for (&id, s) in seen.iter().filter(|(_, s)| s.thing.kind == Kind::Ant) {
            if s.state == hanging {
                self.pods.entry(id).or_insert_with(|| Pod::new(s.x, s.y));
            } else if let Some(pod) = self.pods.get_mut(&id) {
                pod.opened.get_or_insert(tick);
            }
        }
    }

    /// If the player stands at a station, its scanner puts them together.
    fn come_back(&mut self) {
        let me = self.me;
        let Some(pose) = self.pose.clone() else { return };
        let station = self.seen.values().find(|s| {
            s.thing.kind == Kind::Station && (s.x - me.x).abs() < 80 && (s.y - me.y).abs() < 40
        });
        if let Some(s) = station {
            self.rebirth = Some(Rebirth::new(me.x, (s.x - 18, s.y - 14), pose));
        }
    }

    fn look_at_me(&mut self, e: &Engine) {
        let before = self.me;
        let Some((id, o)) = e.focus().and_then(|id| Some((id, e.objs.get(id)?))) else {
            self.me = Me::default();
            return;
        };
        let (x, y) = place(o);
        self.me = Me {
            id,
            x,
            y,
            side: if o.direction < 0 { -1 } else { 1 },
            hp: o.hp as i32,
            most: (o.hp as i32).max(100),
            alive: o.hp > 0,
            moving: (before.x, before.y) != (x, y),
            runs: o.state == RUNNING,
        };
    }

    fn after(&mut self, tick: i64, act: impl FnOnce(&mut Effects, &Space, i64) + 'static) {
        self.later.push((tick, Box::new(act)));
    }

    // ---- what has happened ---------------------------------------------------------------------

    /// Compares the game with how it was one step before. `base` is the first moment after that.
    pub fn notice(&mut self, e: &Engine, things: &Things, items: &[Item], pose: Option<Pose>, base: i64) {
        let mut looks = looks(items);
        let before = std::mem::take(&mut self.seen);
        let mut now = BTreeMap::new();
        let old_me = self.me;
        self.look_at_me(e);
        let all = e.all_objects();
        self.follow(e, things, &all, &before);
        let mut ends: Vec<(i32, i32, End, bool)> = Vec::new();

        for id in all {
            let o = &e.objs[id];
            let thing = things.of(o);
            let old = before.get(&id);
            let look = looks.remove(&id).or_else(|| old.and_then(|s| s.look.clone()));
            let seen = see(e, o, thing, look);
            match old {
                Some(old) if Some(id) == e.focus() => self.changed_me(&seen, old, base),
                Some(old) => self.changed(e, id, &seen, old, base),
                None if matches!(thing.kind, Kind::Remains | Kind::PlayerRemains) => {
                    // All parts of one body start at the same place.
                    let (x, y, end) = (seen.x, seen.y, End::of(seen.part));
                    let player = thing.kind == Kind::PlayerRemains;
                    let known = ends.iter().any(|&(u, v, other, p)| {
                        (other, p) == (end, player) && (u - x).abs() < 48 && (v - y).abs() < 64
                    });
                    if !known {
                        ends.push((x, y, end, player));
                    }
                }
                None => self.appeared(e, o, &seen, &before, base),
            }
            if seen.thing.kind.is_robot() {
                let most = self.most.entry(id).or_default();
                *most = seen.hp.max(*most as u16) as i32;
            }
            now.insert(id, seen);
        }
        for (id, old) in &before {
            if !now.contains_key(id) {
                if old.thing.kind.is_robot() && old.hp > 0 {
                    self.hit_robot(*id, old, 0, base);
                }
                self.vanished(old, base);
            }
        }
        for (x, y, end, player) in ends {
            self.after(base, move |fx, space, tick| {
                if player { fx.player_ends(x, y, end, tick) } else { fx.ant_ends(space, x, y, end, tick) }
            });
        }
        self.torches.retain(|id, _| now.contains_key(id));
        self.seen = now;
        self.look_at_pods(e, base);
        self.died = if self.me.alive { None } else { self.died.or(Some(base)) };
        self.watch_me(old_me, pose, base);
    }

    /// Takes note of everything that moves during this step.
    fn follow(&mut self, e: &Engine, things: &Things, all: &[ObjId], before: &BTreeMap<ObjId, Seen>) {
        self.movers.clear();
        for &id in all {
            let o = &e.objs[id];
            let thing = things.of(o);
            if !matches!(thing.role, Role::Player | Role::Walker | Role::Flyer | Role::Shot) {
                continue;
            }
            let (x, y) = place(o);
            let old = before.get(&id);
            let start = old.map_or((x, y), |s| (s.x, s.y));
            let jumped = (start.0 - x).abs() > JUMP || (start.1 - y).abs() > JUMP;
            let start = if jumped { (x, y) } else { start };
            let middle = match (old.and_then(|s| s.look.as_ref()), thing.role) {
                (Some(l), Role::Walker | Role::Flyer) => (0, l.centre().1 - old.map_or(y, |s| s.y)),
                (_, Role::Player) => (0, -21),
                _ => (0, 0),
            };
            let float = |p: (i32, i32)| (p.0 as f32, p.1 as f32);
            self.movers.push(Mover { id, thing, from: float(start), to: float((x, y)), middle: float(middle) });
        }
    }

    /// The player can jump from one teleporter to another, or come back to life.
    fn watch_me(&mut self, old: Me, pose: Option<Pose>, base: i64) {
        let me = self.me;
        let was = std::mem::replace(&mut self.pose, pose);
        if !me.alive {
            return;
        }
        if !old.alive {
            self.come_back();
            return;
        }
        if (me.x - old.x).abs() > JUMP || (me.y - old.y).abs() > JUMP {
            if let Some(pose) = was.filter(|_| self.crossings.is_empty()) {
                self.crossings.push(Crossing::new(old.x, old.y - 42, pose, false));
            }
            if let Some(pose) = self.pose.clone() {
                self.crossings.push(Crossing::new(me.x, me.y - 42, pose, true));
            }
            self.vents.iter_mut().for_each(|v| v.blow(me.x, me.y, base));
        }
    }

    /// The player's own body: hits, falls and footsteps.
    fn changed_me(&mut self, seen: &Seen, old: &Seen, base: i64) {
        let (x, y, side) = (seen.x, seen.y, self.me.side);
        if seen.hp < old.hp {
            self.after(base + ARRIVAL, move |fx, _, tick| {
                fx.hit = Some(tick);
                fx.bursts.push(Burst::new(x, y - 32, tick, (0.0, 0.0), Sort::Hot));
            });
        }
        let speed = old.yvel as f32 / 2.0;
        let landed = old.yvel > 2 && seen.yvel == 0 && y >= old.y;
        if landed {
            self.after(base + ARRIVAL, move |fx, space, tick| {
                let wet = fx.patches.iter().any(|p| p.contains(x, y));
                if speed > 3.0 && !wet && space.solid(x, y + 1) {
                    let strength = ((speed - 3.0) / 11.0).min(1.5);
                    fx.dust.push(Dust { x, y: y + INSET, tick, strength });
                }
                if speed > 11.0 {
                    fx.jolt = Some((tick, (speed - 11.0).min(6.0)));
                }
                fx.tread(space.walls, x + side * 6, y, side, tick);
            });
        }
        // One boot comes down in the first and one in the sixth picture of the run.
        if !landed && seen.state == RUNNING && seen.frame != old.frame && matches!(seen.frame, 0 | 5) {
            // It stays where it is while the body goes on. See `gait::planted`.
            let boot = (x + old.x) / 2 + side * if seen.frame == 0 { 12 } else { 6 };
            self.after(base, move |fx, space, tick| fx.tread(space.walls, boot, y, side, tick));
        }
    }

    fn tread(&mut self, walls: &Walls, x: i32, y: i32, side: i32, tick: i64) {
        let pools = &self.pools;
        let in_blood = |x, y| pools.iter().any(|p| p.wets(x, y, tick));
        self.tracks.step(walls, &self.patches, (x, y), side, tick, in_blood);
    }

    /// Something is in the level that was not there before.
    fn appeared(&mut self, e: &Engine, o: &Object, seen: &Seen, before: &BTreeMap<ObjId, Seen>, base: i64) {
        // The pictures of explosions have their middle at the object's place.
        let (x, y) = (o.x * SCALE, o.y * SCALE);
        let when = base + ARRIVAL + o.aitype as i64 * TICKS;
        let mut fire = |radius: f32, cold: bool| {
            self.after(when, move |fx, space, tick| fx.blast(space, x, y, tick, radius, cold));
        };
        let kind = seen.thing.kind;
        match kind {
            Kind::BigFire => fire(8.5, false),
            Kind::BigWhite => fire(8.5, true),
            Kind::SmallFire => fire(5.5, false),
            Kind::SmallWhite => fire(5.0, true),
            Kind::Pop => fire(3.6, false),
            Kind::Impact => {
                let small = !self.shot_by_me(x, y);
                self.after(when, move |fx, space, tick| {
                    shots::impact(space, x, y, tick, small, &mut fx.bursts, &mut fx.puffs);
                });
            }
            Kind::Wound => self.wound(x, y, before, when),
            Kind::Smoke | Kind::DarkSmoke | Kind::LightSmoke => {
                // Rockets and discs have a smoother trail of their own.
                let trail = self.movers.iter().any(|m| {
                    matches!(m.thing.kind, Kind::Rocket | Kind::Disc) && m.close_to(x, y, 90.0)
                });
                if kind != Kind::LightSmoke || !trail {
                    self.after(base, move |fx, _, tick| fx.cloud(x, y, tick, kind));
                }
            }
            Kind::Laser | Kind::Plasma | Kind::Saber | Kind::Rocket | Kind::Grenade | Kind::Fire | Kind::Disc => {
                self.muzzle(e, o, kind, base);
            }
            _ => {}
        }
    }

    /// Somebody has fired a shot.
    fn muzzle(&mut self, e: &Engine, o: &Object, kind: Kind, tick: i64) {
        let (x, y) = (o.x * SCALE, o.y * SCALE);
        let owner = o.objs.first().copied();
        let tip = owner.filter(|&id| Some(id) == e.focus()).and_then(|id| e.gun_tip(id));
        let hue = match kind {
            Kind::Laser if tip.is_some() => Hue::Red,
            Kind::Laser => Hue::Yellow,
            Kind::Plasma => Hue::Violet,
            Kind::Saber | Kind::Disc => Hue::Blue,
            _ => Hue::Fire,
        };
        let (x, y) = match (tip, owner.and_then(|id| e.objs.get(id))) {
            (Some((x, y)), _) => (x * SCALE, y * SCALE),
            // The shot of somebody else has already left the gun.
            (None, Some(gun)) => {
                let (gx, gy) = (gun.x * SCALE, gun.y * SCALE - 24);
                let far = (gx - x).abs() > 90 || (gy - y).abs() > 90;
                if far { (x, y) } else { ((gx + x) / 2, (gy + y) / 2) }
            }
            _ => (x, y),
        };
        self.flashes.push(Flash { x, y, tick, hue });
    }

    /// Something is not the way it was one step before.
    fn changed(&mut self, e: &Engine, id: ObjId, seen: &Seen, old: &Seen, base: i64) {
        let o = &e.objs[id];
        let (x, y) = (seen.x, seen.y);
        match (seen.thing.kind, seen.thing.role) {
            (kind, _) if kind.is_robot() && seen.hp < old.hp => self.hit_robot(id, old, seen.hp as i32, base),
            (Kind::Step, _) if old.state == RUNNING && seen.state != RUNNING => {
                self.steps.insert(id, base);
            }
            (_, Role::HiddenWall | Role::Door) if seen.hp < old.hp => {
                let Some(look) = seen.look.clone() else { return };
                let way = (look.centre().0 - self.me.x).signum();
                let edge = if way > 0 { look.left } else { look.left + look.sprite.w };
                let y = (self.me.y - 34).max(look.top + 6).min(look.top + look.sprite.h - 6);
                self.after(base + ARRIVAL, move |fx, space, tick| {
                    fx.break_off(space, (edge, y), tick, -way, false, &look.sprite, false);
                });
            }
            (Kind::Door, _) if old.aistate != 1 && seen.aistate == 1 => {
                self.vents.iter_mut().for_each(|v| v.blow(x, y, base + 1));
            }
            (Kind::Boulder, _) if old.yvel > 6 && seen.yvel <= 0 => {
                let strength = (old.yvel as f32 / 14.0).min(1.5);
                self.after(base + ARRIVAL, move |fx, space, tick| {
                    fx.dust.push(Dust { x, y: y + INSET, tick, strength });
                    fx.pods.values_mut().for_each(|p| p.blast(space, x, y - 20, 0.9));
                });
            }
            (Kind::Crack, _) if old.frame == 0 && seen.frame == 1 => {
                let Some(look) = seen.look.clone() else { return };
                let side = if o.direction < 0 { -1 } else { 1 };
                self.after(base, move |fx, space, tick| {
                    fx.break_off(space, (x + 8 * side, y - 26), tick, side, false, &look.sprite, false);
                });
            }
            // The last part of the wait in a teleporter.
            (Kind::Teleporter, _) if o.state == RUNNING && old.frame < 9 && seen.frame >= 9 => {
                let mine = o.objs.len() > 1 && o.objs.iter().any(|&id| Some(id) == e.focus());
                if let Some(pose) = self.pose.clone().filter(|_| mine) {
                    self.crossings.push(Crossing::new(x, y - 50, pose, false));
                }
            }
            _ => {}
        }
    }

    /// Something is gone.
    fn vanished(&mut self, old: &Seen, base: i64) {
        let me = self.me;
        let Some(look) = old.look.clone() else { return };
        let (cx, cy) = look.centre();
        match (old.thing.kind, old.thing.role) {
            (kind, Role::Pickup) => {
                if me.alive && (cx - me.x).abs() < 110 && (cy - me.y + 30).abs() < 120 {
                    let (tone, color) = pickup_light(kind);
                    let suit = kind != Kind::Ammo;
                    let t = Transfer::new(&look.sprite, look.left, look.top, suit, me.side, tone, color);
                    self.transfers.push(t);
                }
            }
            (_, Role::HiddenWall) => self.after(base, move |fx, space, tick| {
                let way = (cx - me.x).signum();
                let (bottom, right) = (look.top + look.sprite.h, look.left + look.sprite.w);
                for y in (look.top + 15..bottom).step_by(60) {
                    fx.break_off(space, (cx, y), tick, way, true, &look.sprite, true);
                }
                fx.burn_wall(space, (look.left, look.top, right, bottom));
            }),
            (Kind::Boulder, _) | (Kind::Other, Role::Door) => self.after(base, move |fx, space, tick| {
                let large = look.sprite.w > 40;
                fx.break_off(space, (cx, cy), tick, 0, large, &look.sprite, false);
                fx.bursts.push(Burst::new(cx, cy, tick, (0.0, 0.0), if large { Sort::Hot } else { Sort::Few }));
            }),
            (Kind::Turret, _) => self.after(base, move |fx, space, tick| {
                let (wreck, shell) = Wreck::new(space.walls, &look.sprite, look.left, look.top, Some(tick));
                fx.break_off(space, wreck.open, tick, 0, true, &look.sprite, true);
                fx.parts.burst(space, &shell, (cx, cy), wreck.open, tick);
                fx.bursts.push(Burst::new(cx, cy, tick, (0.0, 0.0), Sort::Hot));
                fx.wrecks.push(wreck);
            }),
            (kind, _) if kind.is_machine() => self.after(base, move |fx, space, tick| {
                fx.break_off(space, (cx, cy), tick, 0, true, &look.sprite, true);
                fx.bursts.push(Burst::new(cx, cy, tick, (0.0, 0.0), Sort::Hot));
            }),
            // What has not reached the floor has faded or left the level.
            (Kind::Remains | Kind::PlayerRemains, _) if old.state == DIEING => {
                let end = End::of(old.part);
                let player = old.thing.kind == Kind::PlayerRemains;
                let body = old.part.saturating_sub(1) % 3 == if player { 2 } else { 0 };
                if end != End::Vanished {
                    let (x, y) = (old.x, old.y);
                    self.after(base, move |fx, space, tick| fx.land(space, x, y, look, end, body, player, tick));
                }
            }
            _ => {}
        }
    }

    /// A part of a body has come to rest.
    #[allow(clippy::too_many_arguments)]
    fn land(&mut self, space: &Space, x: i32, y: i32, look: Look, end: End, body: bool, player: bool, tick: i64) {
        if player {
            self.bursts.push(Burst::new(x, y - 2, tick, (0.0, -1.0), Sort::Blood));
        }
        let dry = !self.pools.iter().any(|p| p.near(x, y));
        if body && dry && end != End::Burnt && space.walls.solid(x, y + 1) {
            if self.pools.len() >= 24 {
                self.pools.remove(0);
            }
            self.pools.push(Pool::new(space, x, y, tick, !player));
        }
        if self.rests.len() >= 60 {
            self.rests.remove(0);
        }
        let Look { sprite, left, top } = look;
        self.rests.push(Rest { sprite, left, top, x, y, start: tick, fall: 0.0, burnt: end == End::Burnt });
    }

    /// A shot tears pieces of armour off a robot, and more of them when it dies.
    fn hit_robot(&mut self, id: ObjId, s: &Seen, hp: i32, base: i64) {
        let Some(look) = s.look.clone() else { return };
        let most = self.most.get(&id).copied().unwrap_or(0);
        let shots = self.movers.iter().filter(|m| m.thing.role == Role::Shot || m.thing.kind == Kind::Rocket);
        let shot = shots
            .filter(|m| look.near(m.to.0 as i32, m.to.1 as i32, 18))
            .min_by_key(|m| (m.to.0 as i32 - look.centre().0).abs());
        // Explosions push away from the player.
        let way = shot.map(Mover::speed).filter(|w| *w != (0.0, 0.0));
        let way = way.unwrap_or(((s.x - self.me.x).signum() as f32, 0.0));
        let at = shot.map(|m| (m.to.0 as i32, m.to.1 as i32));
        let at = at.filter(|&(x, y)| look.sprite.opaque(x - look.left, y - look.top));
        let (x, side, bottom, before) = (s.x, s.side, s.y, parts::lost(s.hp as i32, most));
        let new = &plates(s.thing.kind)[before..parts::lost(hp, most).max(before)];
        let dead = hp <= 0;
        self.after(base + ARRIVAL, move |fx, _, tick| {
            let mut dice = Dice(tick * 397 + x as i64);
            let length = way.0.hypot(way.1).max(1.0);
            let power = if dead { 4.0 } else { 2.0 } / length;
            let launch = |fx: &mut Effects, x: i32, y: i32, plate: bool, sideways: f32, up: f32| {
                let speed = (way.0 * power + sideways, way.1 * power - 3.0 - 4.0 * up);
                fx.parts.tear(&look.sprite, (x - look.left, y - look.top), (x, y + INSET), speed, plate);
            };
            let middle = (look.centre().0, bottom - 40);
            let (hx, hy) = at.unwrap_or(middle);
            launch(fx, hx, hy, false, dice.range(-4.0, 4.0), dice.roll());
            for &(dx, dy) in new {
                let (u, v) = (x + dx * side, look.top + dy);
                launch(fx, u, v, true, (dx.signum() * side) as f32 * dice.range(3.0, 6.0), dice.roll());
                fx.bursts.push(Burst::new(u, v + INSET, tick, (0.0, 0.0), Sort::Electric));
            }
            for i in 0..if dead { 8 } else { 0 } {
                let (u, v) = (middle.0 + dice.pick(-20, 20), middle.1 - dice.pick(0, 30));
                launch(fx, u, v, i % 3 == 0, (i * 2 - 7) as f32, dice.roll());
            }
        });
    }

    /// The player's shots leave a stronger mark than those of others.
    fn shot_by_me(&self, x: i32, y: i32) -> bool {
        let shots = self.movers.iter().filter(|m| matches!(m.thing.kind, Kind::Laser | Kind::Plasma | Kind::Saber));
        let distance = |m: &&Mover| ((m.to.0 - x as f32).abs() + (m.to.1 - y as f32).abs()) as i32;
        // Those of others come closer to the player.
        shots.min_by_key(distance).is_none_or(|m| {
            let me = self.me.x as f32;
            (m.from.0 - me).abs() <= (m.to.0 - me).abs()
        })
    }

    /// A shot has reached somebody, who bleeds or is made of metal.
    fn wound(&mut self, x: i32, y: i32, before: &BTreeMap<ObjId, Seen>, when: i64) {
        let hurt = |s: &&Seen| match s.thing.role {
            Role::Player | Role::Walker | Role::HiddenWall | Role::Door => true,
            Role::Flyer => matches!(s.thing.kind, Kind::Machine | Kind::Boulder),
            Role::Fixture => s.thing.kind == Kind::Turret,
            _ => false,
        };
        let near = before.values().filter(hurt).filter(|s| s.look.as_ref().is_some_and(|l| l.near(x, y, 18)));
        let target = near.min_by_key(|s| {
            let alive = matches!(s.thing.role, Role::Player | Role::Walker);
            (!alive, s.look.as_ref().map_or(0, |l| (l.centre().0 - x).abs()))
        });
        let bleeds = target.is_some_and(|s| s.thing.role == Role::Player || s.thing.kind == Kind::Ant);
        let distance = |m: &&Mover| ((m.to.0 - x as f32).abs() + (m.to.1 - y as f32).abs()) as i32;
        let shot = self.movers.iter().filter(|m| m.thing.kind == Kind::Laser).min_by_key(distance);
        let side = match shot {
            Some(m) if m.to.0 != m.from.0 => (m.to.0 - m.from.0).signum(),
            _ if x < self.me.x => -1.0,
            _ => 1.0,
        };
        self.after(when, move |fx, space, tick| {
            if bleeds {
                fx.bursts.push(Burst::new(x, y, tick, (-side, 0.0), Sort::Blood));
                fx.blood.spray(space.walls, x, y, tick, side, false);
            } else {
                shots::impact(space, x, y, tick, false, &mut fx.bursts, &mut fx.puffs);
            }
        });
    }

    // ---- what starts ---------------------------------------------------------------------------

    /// Feeds the fire that burns here, or lights a new one. `radius` is in cells of the fire.
    fn blast(&mut self, space: &Space, x: i32, y: i32, tick: i64, radius: f32, cold: bool) {
        let n = match self.fires.iter().position(|f| f.takes(x, y, cold)) {
            Some(n) => n,
            None => {
                if self.fires.len() >= FIRES {
                    self.fires.remove(0);
                }
                // Burning fuel runs on along the floor. Leave room for its whole way.
                let shot = self.movers.iter().find(|m| m.thing.kind == Kind::Fire && m.close_to(x, y, 90.0));
                let far = x + shot.map_or(0, |m| (m.speed().0.signum() * 250.0) as i32);
                self.fires.push(Fire::new(space, (x.min(far), y), (x.max(far), y), cold));
                self.fires.len() - 1
            }
        };
        self.fires[n].ignite(x, y, radius, 1.0);
        self.pods.values_mut().for_each(|p| p.blast(space, x, y, radius / 10.0));
        if radius < 5.2 {
            return;
        }
        if !self.bursts.iter().any(|b| b.close_to(x, y, tick)) {
            self.bursts.push(Burst::new(x, y, tick, (0.0, 0.0), if cold { Sort::Electric } else { Sort::Hot }));
        }
        let (tone, reach) =
            if cold { (Tone(0.7, 1.1, 1.7), (190, 170)) } else { (Tone(1.5, 0.8, 0.3), (170, 150)) };
        self.glares.push(Glare { x, y, reach, tone, tick, life: 9 });
    }

    /// A piece of the wall burns where it was.
    fn burn_wall(&mut self, space: &Space, (x1, y1, x2, y2): (i32, i32, i32, i32)) {
        if self.fires.len() < FIRES && (x2 - x1) * (y2 - y1) < 120 * 240 {
            let mut fire = Fire::new(space, (x1, y1), (x2, y2), false);
            fire.ignite_box((x1, y1, x2, y2));
            self.fires.push(fire);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn break_off(&mut self, space: &Space, at: (i32, i32), tick: i64, way: i32, many: bool, from: &Sprite, hot: bool) {
        self.debris.push(Debris::new(space, at, tick, way, many, from, hot, &mut self.puffs));
    }

    /// The clouds that the scripts make.
    fn cloud(&mut self, x: i32, y: i32, tick: i64, kind: Kind) {
        let mut dice = Dice(tick * 31 + x as i64 * 7 + y as i64);
        let (n, scale, opacity, soot) = match kind {
            Kind::Smoke => (2, 0.95, 0.42, 0.10),
            Kind::DarkSmoke => (3, 0.85, 0.50, 0.80),
            _ => (1, 0.60, 0.35, 0.25),
        };
        for _ in 0..n {
            self.puffs.push(Puff {
                x: x as f32 + dice.range(-8.0, 8.0),
                y: y as f32 + dice.range(-8.0, 8.0),
                tick,
                life: dice.pick(44, 80) as i64,
                drift: dice.range(-16.0, 16.0),
                scale: scale * dice.range(0.8, 1.25),
                opacity,
                soot: soot * dice.range(0.7, 1.2),
            });
        }
    }

    /// An ant comes apart.
    fn ant_ends(&mut self, space: &Space, x: i32, y: i32, end: End, tick: i64) {
        let y = y - 22;
        if matches!(end, End::Shot | End::Shocked) {
            self.strands.extend(Strand::burst(space, x, y, tick));
            for side in [-1, 1] {
                self.blood.spray(space.walls, x + side * 8, y, tick, side as f32, true);
                let normal = (side as f32 * 0.894, -0.447);
                self.bursts.push(Burst::new(x, y, tick, normal, Sort::Blood));
            }
        }
        let (tone, life) = match end {
            End::Shot => return,
            End::Burnt => (Tone(1.6, 0.7, 0.2), 14),
            End::Shocked => (Tone(0.38, 1.28, 2.5), 12),
            End::Vanished => (Tone(0.35, 1.84, 1.34), 12),
        };
        self.glares.push(Glare { x, y, reach: (140, 120), tone, tick, life });
        if end == End::Burnt {
            self.bursts.push(Burst::new(x, y, tick, (0.0, 0.0), Sort::Hot));
            return;
        }
        for i in 0..4 {
            let burst = Burst::new(x - 12 + 8 * i, y, tick + i as i64, (0.0, 0.0), Sort::Electric);
            self.bursts.push(burst);
        }
    }

    fn player_ends(&mut self, x: i32, y: i32, end: End, tick: i64) {
        let y = y - 32;
        let (sort, tone) = match end {
            End::Shot => (Sort::Blood, Tone(2.62, 1.12, 0.28)),
            End::Burnt => (Sort::Hot, Tone(2.62, 1.12, 0.28)),
            End::Shocked => (Sort::Electric, Tone(0.38, 1.28, 2.5)),
            End::Vanished => (Sort::Electric, Tone(0.35, 1.84, 1.34)),
        };
        self.bursts.push(Burst::new(x, y, tick, (0.0, 0.0), sort));
        self.bursts.push(Burst::new(x, y, tick + 1, (0.0, -1.0), Sort::Hot));
        self.glares.push(Glare { x, y, reach: (172, 154), tone, tick, life: 12 });
        self.jolt = Some((tick, 3.0));
        self.puffs.extend((0..12).map(|i| Puff::wisp(x, y + 12, tick + i, 2.5)));
    }

    // ---- time ----------------------------------------------------------------------------------

    /// Lets time go on up to this moment.
    pub fn run(&mut self, until: i64, space: &Space, frame: &Frame) {
        while self.tick < until {
            self.tick += 1;
            let tick = self.tick;
            let mut i = 0;
            while i < self.later.len() {
                if self.later[i].0 <= tick {
                    let (_, act) = self.later.remove(i);
                    act(self, space, tick);
                } else {
                    i += 1;
                }
            }
            self.advance(space, frame, tick);
        }
    }

    fn advance(&mut self, space: &Space, frame: &Frame, tick: i64) {
        let wakes = self.trails(tick);
        self.broken_armor(tick);
        self.damaged_robots(tick);
        self.live_fields(frame, tick);
        self.wrecks.iter().for_each(|w| w.update(frame, tick, &mut self.bursts, &mut self.puffs));
        self.parts.update(space, tick, &mut self.bursts);
        let fans = &self.fans;
        self.vents.par_iter_mut().with_min_len(4).for_each(|v| {
            let draft = fans.iter().map(|f| f.draft(space, v.x, v.y)).sum();
            v.update(frame, tick, &wakes, draft);
        });
        for s in &mut self.strands {
            wakes.iter().for_each(|w| s.stir(w.x, w.y, (w.dx, w.dy), w.shot));
        }
        let t = (tick.rem_euclid(TICKS) + 1) as f32 / TICKS as f32;
        if let Some(m) = self.movers.iter().find(|m| m.id == self.me.id) {
            let at = m.at(t);
            let me = (at.0 as i32, (at.1 - m.middle.1) as i32);
            let speed = if self.me.runs { m.speed().0.abs() / RUN } else { 0.0 };
            self.pods.values_mut().for_each(|p| p.update(space, me, speed));
        }
        guts::update(&mut self.strands, space, frame);
        self.fires.par_iter_mut().for_each(Fire::update);
        self.fires.retain(Fire::active);
        self.bursts.iter_mut().for_each(|b| b.update(space));
        self.bursts.retain(|b| !b.expired());
        self.debris.retain_mut(|d| d.update(space));
        self.puffs.retain(|p| !p.expired(tick));
        self.dust.retain(|d| !d.expired(tick));
        self.flashes.retain(|f| !f.expired(tick));
        self.glares.retain(|g| tick - g.tick < g.life);
        self.tracks.update(tick);
        let me = self.me;
        self.transfers.retain_mut(|t| me.alive && t.update((me.x, me.y - 27)));
        self.crossings.retain_mut(Crossing::update);
        // The game does not wait for this, so it is twice as fast as in Disabuse.
        if let Some(r) = &mut self.rebirth {
            if !(r.update() && r.update()) || (me.x - r.x).abs() > 10 {
                self.rebirth = None;
            }
        }
        self.settle(space, tick);
    }

    /// Smoke, fire and wind behind everything that moves.
    fn trails(&mut self, tick: i64) -> Vec<Wake> {
        let t = (tick.rem_euclid(TICKS) + 1) as f32 / TICKS as f32;
        let mut wakes = Vec::new();
        for i in 0..self.movers.len() {
            let m = self.movers[i];
            let ((x, y), (dx, dy)) = (m.at(t), m.speed());
            let moves = (dx, dy) != (0.0, 0.0);
            if moves {
                wakes.push(Wake { x, y, dx, dy, shot: m.thing.role == Role::Shot });
            }
            match m.thing.kind {
                Kind::Rocket if moves => self.puffs.push(shots::exhaust(x - dx, y - dy, tick, dx)),
                Kind::Disc if moves => {
                    let puff = shots::exhaust(x - dx, y - dy, tick, dx);
                    self.puffs.push(Puff { scale: puff.scale * 0.6, opacity: puff.opacity * 0.5, soot: 0.05, ..puff });
                }
                Kind::Fire => {
                    self.torches.entry(m.id).or_insert_with(|| Torch::new(tick)).travel(dx, dy);
                    if tick % 2 == 0 {
                        let (life, drift, scale, opacity, soot) = (35, -dx, 0.54, 0.28, 0.56);
                        self.puffs.push(Puff { x, y: y - 8.0, tick, life, drift, scale, opacity, soot });
                    }
                }
                Kind::Remains | Kind::PlayerRemains => {
                    let end = self.seen.get(&m.id).map_or(End::Shot, |s| End::of(s.part));
                    let (x, y) = (x as i32, y as i32);
                    if end == End::Burnt {
                        let seed = tick + x as i64;
                        self.torches.entry(m.id).or_insert_with(|| Torch::new(seed)).flicker(tick);
                        if tick % 4 == 0 {
                            self.puffs.push(Puff::wisp(x, y - 8, tick, 2.0));
                        }
                    } else if end != End::Shot && noise(tick * 13 + x as i64) < 0.05 {
                        self.bursts.push(Burst::new(x, y - 6, tick, (0.0, 0.0), Sort::Electric));
                    }
                }
                _ => {}
            }
        }
        wakes
    }

    /// What lies on a piece of the floor falls when that breaks away.
    fn settle(&mut self, space: &Space, tick: i64) {
        for r in &mut self.rests {
            if space.solid(r.x, r.y + 1) {
                r.fall = 0.0;
            } else {
                r.fall = (r.fall + 0.32).min(12.0);
                let mut left = r.fall as i32;
                while left > 0 && !space.solid(r.x, r.y + 1) {
                    (r.y, r.top, left) = (r.y + 1, r.top + 1, left - 1);
                }
            }
            let age = tick - r.start;
            if r.burnt && age < 180 && (age + r.x as i64) % 9 == 0 {
                let puff = Puff::wisp(r.x, r.y - 8, tick, 2.0);
                self.puffs.push(Puff { opacity: puff.opacity * (1.0 - age as f32 / 180.0).sqrt(), ..puff });
            }
        }
        self.rests.retain(|r| r.alpha(tick) > 0);
    }

    /// Smoke and sparks come out of the armour when the player is hurt.
    fn broken_armor(&mut self, tick: i64) {
        let me = self.me;
        if !me.alive || me.hp >= me.most {
            return;
        }
        let (x, y) = (me.x - me.side * 10, me.y - 38);
        if me.moving || tick % 3 == 0 {
            self.puffs.push(Puff::wisp(x, y, tick, (me.most - me.hp) as f32 / 25.0));
        }
        if me.hp <= 25 && tick >= self.next_spark {
            self.bursts.push(Burst::new(x, y - 1, tick, (0.0, 0.0), Sort::Electric));
            self.next_spark = tick + 32 + (noise(tick) * 68.0) as i64;
        }
    }

    /// Robots leak smoke as soon as they are hurt, and more and more of it. Sparks come out of the holes
    /// in their armour.
    fn damaged_robots(&mut self, tick: i64) {
        let me = self.me;
        for (id, s) in self.seen.iter().filter(|(_, s)| s.thing.kind.is_robot() && s.hp > 0) {
            let (hp, most) = (s.hp as i32, self.most.get(id).copied().unwrap_or(0));
            let Some(look) = s.look.as_ref().filter(|_| hp < most) else { continue };
            if (s.x - me.x).abs() > 640 || (s.y - me.y).abs() > 360 {
                continue;
            }
            let n = id.number() as i64;
            let lost = parts::lost(hp, most);
            if lost > 0 && tick % 36 == n % 36 {
                let (dx, dy) = plates(s.thing.kind)[(tick / 36) as usize % lost];
                let (x, y) = (s.x + dx * s.side, look.top + INSET + dy);
                self.bursts.push(Burst::new(x, y, tick, (0.0, 0.0), Sort::Electric));
            }
            let damage = 1.0 - hp as f32 / most as f32;
            if noise(tick + n * 101) < 0.1 + 0.65 * damage {
                let puff = Puff::wisp(look.centre().0 - s.side * 6, s.y - 76, tick, damage * 4.0);
                self.puffs.push(Puff {
                    life: puff.life + (damage * 60.0) as i64,
                    scale: puff.scale * 1.25,
                    opacity: puff.opacity * 1.5,
                    soot: puff.soot + (1.0 - puff.soot) * damage,
                    ..puff
                });
            }
        }
    }

    /// Takes note of the force fields that are on.
    pub fn look_at_fields(&mut self, fields: &[(i32, i32, i32)], base: i64) {
        for &(x, top, bottom) in fields {
            if !self.fields.iter().any(|f| f.0 == x && f.2 == bottom) {
                self.after(base, move |fx, _, tick| fx.field_spark(x, top, bottom, tick));
            }
        }
        self.fields = fields.to_vec();
    }

    fn field_spark(&mut self, x: i32, top: i32, bottom: i32, tick: i64) {
        let y = top + ((bottom - top) as f32 * (0.08 + 0.84 * noise(x as i64 * 397 + tick + 1))) as i32;
        self.bursts.push(Burst::new(x, y, tick, (0.0, 0.0), Sort::Electric));
    }

    /// Force fields spit sparks now and then.
    fn live_fields(&mut self, frame: &Frame, tick: i64) {
        for i in 0..self.fields.len() {
            let (x, top, bottom) = self.fields[i];
            let seed = x as i64 * 397 + tick;
            if seed % 11 == 0 && noise(seed) <= 0.45 && frame.sees((x - 64, top, x + 64, bottom)) {
                self.field_spark(x, top, bottom, tick);
            }
        }
    }

    // ---- pictures ------------------------------------------------------------------------------

    /// Where something flies, one pixel long.
    pub fn way(&self, id: ObjId) -> Option<(f32, f32)> {
        let (dx, dy) = self.movers.iter().find(|m| m.id == id)?.speed();
        let length = dx.hypot(dy);
        (length > 0.0).then(|| (dx / length, dy / length))
    }

    /// Where a robot has lost plates of its armour.
    pub fn holes(&self, id: ObjId) -> &'static [(i32, i32)] {
        let Some(s) = self.seen.get(&id).filter(|s| s.thing.kind.is_robot() && s.hp > 0) else { return &[] };
        &plates(s.thing.kind)[..parts::lost(s.hp as i32, self.most.get(&id).copied().unwrap_or(0))]
    }

    /// How far a step has appeared, from 0 to 1, while it does.
    pub fn step_phase(&self, id: ObjId, tick: i64) -> Option<f32> {
        let age = tick - self.steps.get(&id)?;
        (0..arrival::STEP).contains(&age).then_some(age as f32 / arrival::STEP as f32)
    }

    /// The pod that an ant is in, or has just left.
    pub fn pod(&self, id: ObjId) -> Option<&Pod> {
        self.pods.get(&id)
    }

    /// How long the player has been dead.
    pub fn dead_for(&self, tick: i64) -> Option<i64> {
        self.died.map(|start| tick - start)
    }

    /// The rows of the player that can be seen while they go apart or come together.
    pub fn visible_rows(&self) -> Option<(i32, i32)> {
        match (self.crossings.last(), &self.rebirth) {
            (Some(c), _) => c.scan().map(|scan| (i32::MIN, scan as i32)),
            (None, Some(r)) if r.rebuilding() => Some((r.scan() as i32, i32::MAX)),
            _ => None,
        }
    }

    /// Everything that shines.
    pub fn lamps(&self, lamps: &mut Vec<Lamp>, tick: i64) {
        self.fires.iter().for_each(|f| f.lamps(lamps));
        lamps.extend(self.bursts.iter().filter_map(|b| b.lamp(tick)));
        lamps.extend(self.flashes.iter().filter_map(|f| f.lamp(tick)));
        lamps.extend(self.transfers.iter().map(Transfer::lamp));
        lamps.extend(self.crossings.iter().map(Crossing::lamp));
        lamps.extend(self.rebirth.iter().map(Rebirth::lamp));
        for g in self.glares.iter().filter(|g| tick >= g.tick) {
            let power = 1.0 - (tick - g.tick) as f32 / g.life as f32;
            let lamp = Lamp::new(g.x, g.y, g.reach.0, g.reach.1, g.tone);
            lamps.push(lamp.with(Bulb::Shot(0xffb060)).dimmed(power.max(0.0)));
        }
        for (x, y) in self.torches.keys().filter_map(|id| self.torch_at(*id, tick)) {
            lamps.push(Lamp::new(x, y, 106, 85, Tone(1.35, 0.62, 0.14)).with(Bulb::Shot(0xff8a2c)));
        }
    }

    /// Where something that burns is right now.
    fn torch_at(&self, id: ObjId, tick: i64) -> Option<(i32, i32)> {
        let t = (tick.rem_euclid(TICKS) + 1) as f32 / TICKS as f32;
        let (x, y) = self.movers.iter().find(|m| m.id == id)?.at(t);
        Some((x as i32, y as i32 - 8))
    }

    /// What is on the wall, before the light.
    pub fn on_wall(&self, on: &mut Canvas, frame: &Frame, walls: &Walls, occlusion: &mut Occlusion, tick: i64) {
        self.blood.draw(on, frame, walls, tick);
        self.fans.iter().for_each(|f| f.draw(on, frame, occlusion, tick));
        self.wrecks.iter().for_each(|w| w.draw(on, frame, occlusion));
    }

    /// The wet floor, right after the light.
    pub fn on_floor(&self, on: &mut Canvas, frame: &Frame, light: &Lighting, space: &Space, tick: i64) {
        self.patches.iter().for_each(|p| p.draw(on, frame, light, space, tick));
    }

    /// What is behind the figures.
    pub fn behind(&self, on: &mut Canvas, frame: &Frame, light: &Lighting, space: &Space, tick: i64) {
        self.fans.iter().for_each(|f| f.draw_light(on, frame, tick));
        for v in self.vents.iter().filter(|v| !space.blocks.covers(v.x, v.y - INSET - 1)) {
            v.draw(on, frame, light, space);
        }
        self.tracks.draw(on, frame, light, tick);
        self.pools.iter().for_each(|p| p.draw(on, frame, light, space, tick));
        self.fires.iter().for_each(|f| f.draw(on, frame, light));
        self.strands.iter().filter(|s| !s.front).for_each(|s| s.draw(on, frame, space));
    }

    /// Mirrors a figure in the puddle at its feet.
    pub fn reflect(&self, on: &mut Canvas, frame: &Frame, actor: &Actor) {
        self.patches.iter().for_each(|p| p.reflect(on, frame, actor));
    }

    /// What hangs or burns right in front of the figures.
    pub fn in_front(&self, on: &mut Canvas, frame: &Frame, space: &Space, tick: i64) {
        self.strands.iter().filter(|s| s.front).for_each(|s| s.draw(on, frame, space));
        for (id, torch) in &self.torches {
            let Some((x, y)) = self.torch_at(*id, tick) else { continue };
            let flying = self.movers.iter().any(|m| m.id == *id && m.thing.kind == Kind::Fire);
            torch.draw(on, x - frame.x, y - frame.y, if flying { 1.0 } else { 0.7 }, flying);
        }
    }

    /// What lies over everything else in the level.
    pub fn on_top(&mut self, on: &mut Canvas, frame: &Frame, light: &Lighting, bolts: &[Bolt], tick: i64) {
        self.transfers.iter().for_each(|t| t.draw(on, frame));
        if let Some(age) = self.hit.map(|h| tick - h).filter(|a| (0..HIT).contains(a)) {
            let strength = (HIT - age) as f32 * 150.0 / HIT as f32;
            on.glow(self.me.x - frame.x, self.me.y - 30 - frame.y, 92, 90, 0xff3917, strength);
        }
        bolts.iter().for_each(|b| b.draw(on, frame));
        self.flashes.iter().for_each(|f| f.draw(on, frame, tick));
        self.smoke.draw(on, frame, light, &self.puffs, &self.dust, tick);
        self.debris.iter().for_each(|d| d.draw(on, frame, light));
        self.bursts.iter().for_each(|b| b.draw(on, frame));
        self.crossings.iter().for_each(|c| c.draw(on, frame));
        self.rebirth.iter().for_each(|r| r.draw(on, frame));
    }

    /// Shakes the finished picture after a hard landing.
    pub fn shake(&self, on: &mut Canvas, tick: i64) {
        let Some((age, strength)) = self.jolt.map(|(start, s)| (tick - start, s)) else { return };
        if !(0..10).contains(&age) {
            return;
        }
        let age = age as f32;
        let shift = (-strength * (1.0 - age / 10.0) * (age * 1.12).cos()).round() as i32;
        let (w, rows, size) = (on.w as usize, shift.unsigned_abs() as usize, on.pixels.len());
        if rows == 0 || rows * w * 2 >= size {
            return;
        }
        if shift < 0 {
            on.pixels.copy_within(rows * w.., 0);
            let edge = size - (rows + 1) * w;
            (1..=rows).for_each(|i| on.pixels.copy_within(edge..edge + w, edge + i * w));
        } else {
            on.pixels.copy_within(..size - rows * w, rows * w);
            (0..rows).for_each(|i| on.pixels.copy_within(rows * w..(rows + 1) * w, i * w));
        }
    }
}
