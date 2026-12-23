//! What each type of object is to the renderer, and which of them shine. The places and colours of
//! the lights follow `LevelLighting.cs` of Disabuse, which knows the types of the first two levels.

use super::lamps::{exposed, Bakery, Bulb, Fall, Lamp};
use super::paint::Tone;
use super::walls::{Walls, TILE};
use crate::engine::Engine;
use crate::object::{Object, CFLAG_CAN_BLOCK, CFLAG_HURTABLE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// The player's legs, or the arms with the gun.
    Player,
    /// Somebody who walks on the floor.
    Walker,
    /// Something that flies, falls or rolls.
    Flyer,
    /// Stands or hangs in front of the wall and gets its light.
    Fixture,
    /// A fixture that light does not get through.
    Door,
    /// A piece of the wall that can be shot out of it.
    HiddenWall,
    /// A part of the picture on the wall that moves.
    Mural,
    /// Shines by itself and waits for the player.
    Pickup,
    Shot,
    Blast,
    Cloud,
    /// Light that stands in the air.
    Beam,
}

/// What the scripts call a type. Each gets its own look.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Other,
    Station,
    Switch,
    Door,
    Portal,
    Teleporter,
    Lava,
    Field,
    Exit,
    /// The machine above the way out.
    ExitTop,
    Health,
    Speed,
    Fly,
    Sneak,
    Compass,
    Ammo,
    Laser,
    Grenade,
    Rocket,
    Fire,
    Disc,
    Plasma,
    Saber,
    ExplosionLight,
    Ant,
    Remains,
    PlayerRemains,
    Boulder,
    Crack,
    Mine,
    Bomb,
    /// A robot that flies.
    Machine,
    Juggernaut,
    Cleaner,
    /// A gun on the wall.
    Turret,
    /// A platform that appears when somebody turns a switch.
    Step,
    Lightning,
    BigFire,
    BigWhite,
    SmallFire,
    SmallWhite,
    /// The small explosions. Those where a shot ends have their own kinds.
    Pop,
    Impact,
    Wound,
    Smoke,
    DarkSmoke,
    LightSmoke,
}

impl Kind {
    /// Made of metal, and shoots or hits.
    pub fn is_machine(self) -> bool {
        matches!(self, Kind::Machine | Kind::Turret) || self.is_robot()
    }

    /// Walks on the floor in plates of armour.
    pub fn is_robot(self) -> bool {
        matches!(self, Kind::Juggernaut | Kind::Cleaner)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub role: Role,
    pub kind: Kind,
}

pub fn look_up(name: &str, cflags: u16) -> Thing {
    let (can_block, hurtable) = (cflags >> CFLAG_CAN_BLOCK & 1 != 0, cflags >> CFLAG_HURTABLE & 1 != 0);
    let (role, kind) = match name {
        "DARNEL" => (Role::Player, Kind::Other),
        "NEXT_LEVEL_TOP" => (Role::Fixture, Kind::ExitTop),
        n if n.ends_with("_TOP") => (Role::Player, Kind::Other),
        "ANT_ROOF" | "BOSS_ANT" => (Role::Walker, Kind::Ant),
        "JUGGER" => (Role::Walker, Kind::Juggernaut),
        "ROB1" => (Role::Walker, Kind::Cleaner),
        "WALK_ROB" => (Role::Walker, Kind::Machine),
        "WHO" | "FLYER" | "GREEN_FLYER" => (Role::Flyer, Kind::Machine),
        "ANT_CRACK" => (Role::Fixture, Kind::Crack),
        "BOLDER" | "SMALL_BOLDER" => (Role::Flyer, Kind::Boulder),
        n if n.starts_with("AD_") => (Role::Flyer, Kind::Remains),
        n if n.starts_with("CP_") => (Role::Flyer, Kind::PlayerRemains),
        "GRENADE" => (Role::Flyer, Kind::Grenade),
        "ROCKET" | "STRAIT_ROCKET" => (Role::Flyer, Kind::Rocket),
        "DFRIS_BULLET" => (Role::Flyer, Kind::Disc),
        "FIREBOMB" => (Role::Shot, Kind::Fire),
        "SHOTGUN_BULLET" => (Role::Shot, Kind::Laser),
        "PLASMAGUN_BULLET" => (Role::Shot, Kind::Plasma),
        "LSABER_BULLET" => (Role::Shot, Kind::Saber),
        "EXPLODE1" => (Role::Blast, Kind::BigFire),
        "EXPLODE8" => (Role::Blast, Kind::BigWhite),
        "EXPLODE6" | "EG_EXPLO" => (Role::Blast, Kind::SmallFire),
        "EXPLODE7" => (Role::Blast, Kind::SmallWhite),
        "EXPLODE3" => (Role::Blast, Kind::Wound),
        "EXPLODE5" => (Role::Blast, Kind::Impact),
        n if n.starts_with("EXPLODE") => (Role::Blast, Kind::Pop),
        "EXP_LIGHT" => (Role::Blast, Kind::ExplosionLight),
        "CLOUD" => (Role::Cloud, Kind::Smoke),
        "SMALL_DARK_CLOUD" => (Role::Cloud, Kind::DarkSmoke),
        "SMALL_LIGHT_CLOUD" => (Role::Cloud, Kind::LightSmoke),
        "TELE_BEAM" => (Role::Beam, Kind::Exit),
        "FORCE_FIELD" => (Role::Beam, Kind::Field),
        "LIGHTIN" => (Role::Beam, Kind::Lightning),
        "RESTART_POSITION" => (Role::Fixture, Kind::Station),
        "SWITCH" | "SWITCH_ONCE" | "SWITCH_DELAY" => (Role::Fixture, Kind::Switch),
        "SWITCH_DOOR" => (Role::Door, Kind::Door),
        "TP_DOOR" => (Role::Fixture, Kind::Portal),
        "TELE2" => (Role::Fixture, Kind::Teleporter),
        "NEXT_LEVEL" => (Role::Fixture, Kind::Exit),
        "LAVA" => (Role::Fixture, Kind::Lava),
        "CONC" | "CONC_AIR" => (Role::Fixture, Kind::Mine),
        "BOMB" | "BIG_BOMB" => (Role::Fixture, Kind::Bomb),
        "SPRAY_GUN" | "TRACK_GUN" => (Role::Fixture, Kind::Turret),
        "STEP" => (Role::Fixture, Kind::Step),
        "BLOCK" | "TRAP_DOOR2" | "TRAP_DOOR3" => (Role::Door, Kind::Other),
        n if n.starts_with("SMART_PLAT") => (Role::Door, Kind::Other),
        n if n.starts_with("HIDDEN_") => (Role::HiddenWall, Kind::Other),
        "END_GAME" => (Role::Mural, Kind::Other),
        "HEALTH" | "POWER_HEALTH" => (Role::Pickup, Kind::Health),
        "POWER_FAST" => (Role::Pickup, Kind::Speed),
        "POWER_FLY" => (Role::Pickup, Kind::Fly),
        "POWER_SNEAKY" => (Role::Pickup, Kind::Sneak),
        "COMPASS" => (Role::Pickup, Kind::Compass),
        n if n.contains("_ICON") => (Role::Pickup, Kind::Ammo),
        _ if hurtable && !can_block => (Role::Walker, Kind::Machine),
        _ => (Role::Fixture, Kind::Other),
    };
    Thing { role, kind }
}

/// All types that the scripts have made.
#[derive(Default)]
pub struct Things(Vec<Thing>);

impl Things {
    /// Looks at the types which are new since the last time.
    pub fn update(&mut self, e: &Engine) {
        for i in self.0.len()..e.type_names.len() {
            self.0.push(look_up(&e.type_names[i], e.types[i].cflags));
        }
    }

    pub fn of(&self, o: &Object) -> Thing {
        self.0.get(o.otype as usize).copied().unwrap_or(Thing { role: Role::Fixture, kind: Kind::Other })
    }
}

// ---- lamps that belong to the art --------------------------------------------------------------

pub fn lamp(x: i32, y: i32, kind: u8, outer: i32, tone: Tone, bulb: Bulb) -> Lamp {
    let fall = Fall::Lamp { kind, xshift: 0, yshift: 0, inner: 2, outer };
    Lamp::new(x, y, outer, outer, tone).with(bulb).shaped(fall)
}

/// The lamps that the artists painted into the walls.
pub fn lamps_in_walls(e: &Engine, walls: &Walls) -> Vec<Lamp> {
    let mut all = Vec::new();
    for j in 0..e.level.fg_h {
        for i in 0..e.level.fg_w {
            let (x, y) = (i * TILE.0, j * TILE.1);
            let red = |dx: i32| lamp(x + dx, y + 21, 0, 72, Tone(0.96, 0.17, 0.09), Bulb::Lens);
            match walls.tile(i, j) {
                // Nine green pixels at the foot of a panel.
                235 => all.push(lamp(x + 31, y + 27, 1, 106, Tone(0.34, 0.84, 0.27), Bulb::Strip(0.0))),
                208 => all.push(red(50)),
                209 => all.push(red(13)),
                _ => {}
            }
        }
    }
    for l in &mut all {
        (l.reach.x, l.reach.y) = super::lamps::exposed(walls, l.reach.x, l.reach.y);
    }
    all
}

/// A pool of light that goes on top of everything.
#[derive(Clone, Copy, Debug)]
pub struct Glow {
    pub x: i32,
    pub y: i32,
    pub rx: i32,
    pub ry: i32,
    pub color: u32,
    pub strength: f32,
}

/// How far a door is open, from 0 to 5.
pub fn door_open(o: &Object) -> i32 {
    match o.aistate {
        0 => 0,
        1 => (o.frame as i32).clamp(0, 5),
        2 => 5,
        _ => 5 - (o.frame as i32).clamp(0, 5),
    }
}

/// What a pickup looks like from afar: its light and the colour around it.
pub fn pickup_light(kind: Kind) -> (Tone, u32) {
    match kind {
        Kind::Health => (Tone(0.78, 0.07, 0.05), 0xff241e),
        Kind::Speed => (Tone(0.24, 0.54, 0.72), 0x8cdfff),
        Kind::Fly => (Tone(0.20, 0.62, 0.40), 0x7dffb0),
        Kind::Sneak => (Tone(0.44, 0.24, 0.72), 0xb58cff),
        Kind::Compass => (Tone(0.60, 0.56, 0.40), 0xfff0b0),
        _ => (Tone(0.67, 0.31, 0.06), 0xff9827),
    }
}

/// How bright a pickup is right now. It beats slowly.
pub fn pulse(tick: i64) -> f32 {
    0.67 + 0.33 * (std::f32::consts::TAU * (tick % 84) as f32 / 84.0).cos()
}

/// The light around an object at (x, y) on the canvas' scale. `h` is the height of its picture.
#[allow(clippy::too_many_arguments)]
pub fn light_up(
    thing: Thing,
    o: &Object,
    on: bool,
    (x, y): (i32, i32),
    h: i32,
    tick: i64,
    bakery: &mut Bakery,
    walls: &Walls,
    lamps: &mut Vec<Lamp>,
    glows: &mut Vec<Glow>,
) {
    let side = if o.direction < 0 { -1 } else { 1 };
    let mut glow = |x, y, rx, ry, color, strength| glows.push(Glow { x, y, rx, ry, color, strength });
    match thing.kind {
        Kind::Station => {
            let screen = lamp(x, y - 58, 0, 144, Tone(0.26, 0.81, 1.02), Bulb::Screen);
            let button = lamp(x + 29 * side, y - 24, 0, 34, Tone(0.72, 0.045, 0.02), Bulb::Button);
            for mut l in [screen, button] {
                (l.reach.x, l.reach.y) = super::lamps::exposed(walls, l.reach.x, l.reach.y);
                lamps.push(l.baked(bakery, walls).at_tick(tick));
            }
        }
        Kind::Switch => {
            let (tone, up) = if on { (Tone(0.13, 0.65, 0.24), 16) } else { (Tone(0.72, 0.09, 0.05), 6) };
            lamps.push(Lamp::new(x, y - up, 54, 54, tone).baked(bakery, walls));
        }
        Kind::Door => {
            let open = door_open(o) as f32 / 5.0;
            if open > 0.0 {
                let tone = Tone(1.32, 0.92, 0.25);
                lamps.push(Lamp::new(x, y - 27, 212, 154, tone).baked(bakery, walls).dimmed(open));
                // The near end of the sill follows the side to which the door faces.
                glow(x + 14 * side, y - 17, 70, 40, 0xffb526, 60.0 * open);
                glow(x + 14 * side, y - 17, 26, 10, 0xffdf73, 75.0 * open);
            }
        }
        Kind::Teleporter => {
            let power = if on { 1.5 } else { 1.0 };
            let tone = Tone(0.12, 1.08, 0.98);
            lamps.push(Lamp::new(x, y - 28, 122, 98, tone).baked(bakery, walls).dimmed(power));
            glow(x, y - 28, 79, 68, 0x56f5ef, 64.0 * power);
        }
        Kind::Lava => {
            let power = 1.0 + 0.1 * (0.13 * tick as f32 + x as f32).sin();
            // Some pools lie in the solid floor, which would keep the light in.
            let (x, y) = exposed(walls, x, y - 16);
            lamps.push(Lamp::new(x, y, 102, 98, Tone(0.88, 0.22, 0.04)).baked(bakery, walls).dimmed(power));
        }
        Kind::Health | Kind::Speed | Kind::Fly | Kind::Sneak | Kind::Compass | Kind::Ammo => {
            let (tone, color) = pickup_light(thing.kind);
            let beat = pulse(tick);
            lamps.push(Lamp::new(x, y - h / 2, 64, 58, tone).dimmed(beat));
            glow(x, y - h / 2, 39, 34, color, 78.0 * beat);
        }
        Kind::Lightning => {
            if on {
                let flicker = 0.75 + 0.25 * super::paint::noise(tick / 2 + x as i64);
                lamps.push(Lamp::new(x, y - h / 2, 150, 150, Tone(0.37, 0.62, 1.2)).dimmed(flicker));
                glow(x, y - h / 2, 60, h * 2 / 3, 0x6ba8ff, 70.0 * flicker);
            }
        }
        Kind::Rocket => lamps.push(Lamp::new(x, y - h / 2, 106, 85, Tone(1.35, 0.62, 0.14)).with(Bulb::Shot(0xff8a2c))),
        Kind::Grenade => lamps.push(Lamp::new(x, y - h / 2, 44, 34, Tone(0.7, 0.18, 0.05)).with(Bulb::Shot(0xff8a2c))),
        Kind::Disc => lamps.push(Lamp::new(x, y - h / 2, 92, 84, Tone(0.40, 0.80, 1.45)).with(Bulb::Shot(0x78b4ff))),
        Kind::Exit if thing.role == Role::Beam => {
            lamps.push(Lamp::new(x, y - h / 2, 110, 130, Tone(0.20, 0.62, 0.95)));
            glow(x, y - h / 2, 50, 80, 0x49b8ff, 46.0);
        }
        _ => {}
    }
}
