//! The things that live in a level, and the types they can have.
//! Follows `extend.cpp`, `objects.h` and `chars.cpp`.

use std::ops::{Index, IndexMut};
use std::rc::Rc;

use crate::assets::AssetId;
use crate::lisp::SymId;

/// Refers to an object. It stays safe to use after the object is gone: the slot's generation no
/// longer matches, where the original is left with a pointer into freed memory.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ObjId {
    index: u32,
    generation: u32,
}

impl ObjId {
    pub const NONE: ObjId = ObjId { index: u32::MAX, generation: 0 };

    /// Tells the objects of a moment apart.
    pub fn number(self) -> u32 {
        self.index
    }
}

impl Default for ObjId {
    fn default() -> Self {
        Self::NONE
    }
}

pub type LightId = u32;

// States that the engine itself knows. The scripts add more from `MAX_STATE` on.
pub const DEAD: u16 = 0;
pub const DIEING: u16 = 1;
pub const STOPPED: u16 = 2;
pub const START_RUN_JUMP: u16 = 3;
pub const RUN_JUMP: u16 = 4;
pub const RUN_JUMP_FALL: u16 = 5;
pub const END_RUN_JUMP: u16 = 6;
pub const FLINCH_UP: u16 = 7;
pub const FLINCH_DOWN: u16 = 8;
pub const RUNNING: u16 = 10;
pub const MAX_STATE: usize = 11;

pub const STATE_NAMES: [&str; MAX_STATE] = [
    "dead",
    "dieing",
    "stopped",
    "start_run_jump",
    "run_jump",
    "run_jump_fall",
    "end_run_jump",
    "flinch_up",
    "flinch_down",
    "morph_pose",
    "running",
];

// Why a move stopped.
pub const BLOCKED_LEFT: i32 = 1;
pub const BLOCKED_RIGHT: i32 = 2;
pub const BLOCKED_UP: i32 = 4;
pub const BLOCKED_DOWN: i32 = 8;

pub const FLAG_JUST_HIT: u8 = 1;
pub const FLAG_JUST_BLOCKED: u8 = 2;
pub const FLAG_FLOATING: u8 = 4;
pub const FLAG_KNOWN: u8 = 8;

/// The name and the size in bits of each variable that every object has, in the original's order.
pub const OBJECT_VARS: [(&str, u8); 28] = [
    ("fade_dir", 8),
    ("frame_dir", 8),
    ("direction", 8),
    ("gravity_on", 8),
    ("fade_count", 8),
    ("fade_max", 8),
    ("active", 8),
    ("flags", 8),
    ("aitype", 8),
    ("xvel", 32),
    ("fxvel", 8),
    ("yvel", 32),
    ("fyvel", 8),
    ("xacel", 32),
    ("fxacel", 8),
    ("yacel", 32),
    ("fyacel", 8),
    ("x", 32),
    ("fx", 8),
    ("y", 32),
    ("fy", 8),
    ("hp", 16),
    ("mp", 16),
    ("fmp", 16),
    ("cur_frame", 16),
    ("aistate", 16),
    ("aistate_time", 16),
    ("targetable", 8),
];

#[derive(Clone)]
pub struct Object {
    pub otype: u16,
    pub state: u16,
    pub frame: i16,
    pub x: i32,
    pub y: i32,
    pub last_x: i32,
    pub last_y: i32,
    pub direction: i8,
    pub active: i8,
    pub fade_dir: i8,
    pub fade_count: u8,
    pub fade_max: u8,
    pub flags: u8,
    pub gravity: u8,
    pub targetable: u8,
    pub xvel: i32,
    pub yvel: i32,
    pub xacel: i32,
    pub yacel: i32,
    pub fx: u8,
    pub fy: u8,
    pub fxvel: u8,
    pub fyvel: u8,
    pub fxacel: u8,
    pub fyacel: u8,
    pub aitype: u8,
    pub aistate: u16,
    pub aistate_time: u16,
    pub hp: u16,
    pub mp: u16,
    pub fmp: u16,
    pub frame_dir: i8,
    pub tint: i32,
    pub team: i32,
    pub objs: Vec<ObjId>,
    pub lights: Vec<LightId>,
    /// The player who steers this object.
    pub controller: Option<usize>,
    /// The variables that its type adds.
    pub lvars: Vec<i32>,
    pub next: Option<ObjId>,
    pub next_active: Option<ObjId>,
}

impl Default for Object {
    fn default() -> Self {
        Object {
            otype: 0,
            state: STOPPED,
            frame: 0,
            x: 0,
            y: 0,
            last_x: 0,
            last_y: 0,
            direction: 1,
            active: 0,
            fade_dir: 0,
            fade_count: 0,
            fade_max: 16,
            flags: 0,
            gravity: 1,
            targetable: 1,
            xvel: 0,
            yvel: 0,
            xacel: 0,
            yacel: 0,
            fx: 0,
            fy: 0,
            fxvel: 0,
            fyvel: 0,
            fxacel: 0,
            fyacel: 0,
            aitype: 0,
            aistate: 0,
            aistate_time: 0,
            hp: 0,
            mp: 0,
            fmp: 0,
            frame_dir: 1,
            tint: -1,
            team: -1,
            objs: Vec::new(),
            lights: Vec::new(),
            controller: None,
            lvars: Vec::new(),
            next: None,
            next_active: None,
        }
    }
}

/// A fraction with the sign of the whole part. The original returns these as unsigned bytes, so a
/// negative fraction wraps around, and the physics depend on it.
#[inline]
fn signed(whole: i32, fraction: u8) -> i32 {
    (if whole >= 0 { fraction } else { fraction.wrapping_neg() }) as i32
}

impl Object {
    pub fn floating(&self) -> bool {
        self.flags & FLAG_FLOATING != 0
    }

    pub fn sfxvel(&self) -> i32 {
        signed(self.xvel, self.fxvel)
    }

    pub fn sfyvel(&self) -> i32 {
        signed(self.yvel, self.fyvel)
    }

    pub fn sfxacel(&self) -> i32 {
        signed(self.xacel, self.fxacel)
    }

    pub fn sfyacel(&self) -> i32 {
        signed(self.yacel, self.fyacel)
    }

    pub fn stop_x(&mut self) {
        self.xvel = 0;
        self.fxvel = 0;
        self.xacel = 0;
        self.fxacel = 0;
    }

    pub fn stop(&mut self) {
        self.stop_x();
        self.yvel = 0;
        self.fyvel = 0;
        self.yacel = 0;
        self.fyacel = 0;
    }

    pub fn alive(&self) -> bool {
        self.state != DEAD && self.hp > 0
    }

    pub fn var(&self, i: usize) -> i32 {
        match i {
            0 => self.fade_dir as i32,
            1 => self.frame_dir as i32,
            2 => self.direction as i32,
            3 => self.gravity as i32,
            4 => self.fade_count as i32,
            5 => self.fade_max as i32,
            6 => self.active as i32,
            7 => self.flags as i32,
            8 => self.aitype as i32,
            9 => self.xvel,
            10 => self.fxvel as i32,
            11 => self.yvel,
            12 => self.fyvel as i32,
            13 => self.xacel,
            14 => self.fxacel as i32,
            15 => self.yacel,
            16 => self.fyacel as i32,
            17 => self.x,
            18 => self.fx as i32,
            19 => self.y,
            20 => self.fy as i32,
            21 => self.hp as i32,
            22 => self.mp as i32,
            23 => self.fmp as i32,
            24 => self.frame as i32,
            25 => self.aistate as i32,
            26 => self.aistate_time as i32,
            27 => self.targetable as i32,
            _ => 0,
        }
    }

    pub fn set_var(&mut self, i: usize, v: i32) {
        match i {
            0 => self.fade_dir = v as i8,
            1 => self.frame_dir = v as i8,
            2 => self.direction = v as i8,
            3 => self.gravity = v as u8,
            4 => self.fade_count = v as u8,
            5 => self.fade_max = v as u8,
            6 => self.active = v as i8,
            7 => self.flags = v as u8,
            8 => self.aitype = v as u8,
            9 => self.xvel = v,
            10 => self.fxvel = v as u8,
            11 => self.yvel = v,
            12 => self.fyvel = v as u8,
            13 => self.xacel = v,
            14 => self.fxacel = v as u8,
            15 => self.yacel = v,
            16 => self.fyacel = v as u8,
            17 => self.x = v,
            18 => self.fx = v as u8,
            19 => self.y = v,
            20 => self.fy = v as u8,
            21 => self.hp = v as u16,
            22 => self.mp = v as u16,
            23 => self.fmp = v as u16,
            24 => self.frame = v as i16,
            25 => self.aistate = v as u16,
            26 => self.aistate_time = v as u16,
            27 => self.targetable = v as u8,
            _ => {}
        }
    }
}

#[derive(Default)]
struct Slot {
    generation: u32,
    object: Option<Box<Object>>,
}

/// Owns every object.
#[derive(Default)]
pub struct Objects {
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// What an outdated [`ObjId`] refers to, so that a script's mistake cannot stop the game.
    spare: Object,
}

impl Objects {
    pub fn insert(&mut self, object: Object) -> ObjId {
        let index = self.free.pop().unwrap_or_else(|| {
            self.slots.push(Slot::default());
            self.slots.len() as u32 - 1
        });
        let slot = &mut self.slots[index as usize];
        slot.object = Some(Box::new(object));
        ObjId { index, generation: slot.generation }
    }

    pub fn remove(&mut self, id: ObjId) -> Option<Box<Object>> {
        let slot = self.slots.get_mut(id.index as usize).filter(|s| s.generation == id.generation)?;
        let object = slot.object.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(id.index);
        Some(object)
    }

    #[inline]
    pub fn get(&self, id: ObjId) -> Option<&Object> {
        let slot = self.slots.get(id.index as usize)?;
        if slot.generation == id.generation {
            slot.object.as_deref()
        } else {
            None
        }
    }

    pub fn exists(&self, id: ObjId) -> bool {
        self.get(id).is_some()
    }
}

impl Index<ObjId> for Objects {
    type Output = Object;

    #[inline]
    fn index(&self, id: ObjId) -> &Object {
        self.get(id).unwrap_or(&self.spare)
    }
}

impl IndexMut<ObjId> for Objects {
    #[inline]
    fn index_mut(&mut self, id: ObjId) -> &mut Object {
        let valid = self.exists(id);
        if valid {
            self.slots[id.index as usize].object.as_deref_mut().unwrap_or(&mut self.spare)
        } else {
            self.spare = Object::default();
            &mut self.spare
        }
    }
}

// ---- types -------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    StartHp,
    StartAccel,
    StopAccel,
    JumpXvel,
    JumpYvel,
    RunTopSpeed,
    JumpTopSpeed,
    // Nothing uses the one between these two, the colour.
    PushXrange = 8,
    WalkTopSpeed,
}

pub const ABILITIES: [(&str, i32); 10] = [
    ("start_hp", 6),
    ("start_accel", 3),
    ("stop_accel", 4),
    ("jump_xvel", 2),
    ("jump_yvel", -16),
    ("run_top_speed", 10),
    ("jump_top_speed", 6),
    ("tint_color", 0),
    ("push_xrange", 0),
    ("walk_top_speed", 6),
];

pub const CFLAG_HURT_ALL: usize = 0;
pub const CFLAG_IS_WEAPON: usize = 1;
pub const CFLAG_STOPPABLE: usize = 2;
pub const CFLAG_CAN_BLOCK: usize = 3;
pub const CFLAG_HURTABLE: usize = 4;
pub const CFLAG_PUSHABLE: usize = 5;
pub const CFLAG_ADD_FRONT: usize = 7;
pub const CFLAG_UNACTIVE_SHIELD: usize = 10;

pub const CFLAG_NAMES: [&str; 11] = [
    "hurt_all",
    "is_weapon",
    "stoppable",
    "can_block",
    "hurtable",
    "pushable",
    "unlistable",
    "add_front",
    "cached_in",
    "need_cache_in",
    "unactive_shield",
];

pub const FUN_AI: usize = 0;
pub const FUN_MOVER: usize = 1;
pub const FUN_DRAW: usize = 2;
pub const FUN_DAMAGE: usize = 4;
pub const FUN_NEXT_STATE: usize = 5;
pub const FUN_USER: usize = 6;
pub const FUN_CONSTRUCTOR: usize = 7;
pub const FUN_RELOAD: usize = 8;
pub const FUN_CHANGE_TYPE: usize = 10;

pub const FUN_NAMES: [&str; 11] = [
    "ai_fun",
    "move_fun",
    "draw_fun",
    "map_draw_fun",
    "damage_fun",
    "next_state_fun",
    "user_fun",
    "constructor",
    "reload_fun",
    "get_cache_list_fun",
    "type_change_fun",
];

/// What `def_char` describes.
#[derive(Default)]
pub struct CharType {
    /// The frames of each state that the type has.
    pub seq: Vec<Option<Rc<Vec<AssetId>>>>,
    pub seq_syms: Vec<Option<SymId>>,
    /// The symbol behind each variable number, for the variables that this type has.
    pub vars: Vec<Option<SymId>>,
    /// Where each variable lives in [`Object::lvars`].
    pub var_index: Vec<usize>,
    pub total_vars: usize,
    pub abil: [i32; 10],
    pub funs: [Option<SymId>; 11],
    pub logo: Option<AssetId>,
    /// How far off the screen an object of this type stays awake.
    pub range: (i32, i32),
    pub draw_range: (i32, i32),
    pub cflags: u16,
    /// The level editor's names for some of the variables.
    pub fields: Vec<(String, String)>,
}

impl CharType {
    pub fn flag(&self, f: usize) -> bool {
        self.cflags & 1 << f != 0
    }

    pub fn has_sequence(&self, state: u16) -> bool {
        matches!(self.seq.get(state as usize), Some(Some(_)))
    }

    /// The frames of a state, or of `stopped` when the type does not have it.
    pub fn sequence(&self, state: u16) -> &[AssetId] {
        let find = |s: u16| self.seq.get(s as usize).and_then(|s| s.as_deref());
        find(state).or_else(|| find(STOPPED)).map_or(&[], |s| s.as_slice())
    }
}
