//! The original's key codes. Letters and digits are their ASCII codes. Follows `keys.cpp`.

pub const BACKSPACE: i32 = 8;
pub const TAB: i32 = 9;
pub const ENTER: i32 = 13;
pub const ESC: i32 = 27;
pub const SPACE: i32 = 32;
pub const UP: i32 = 256;
pub const DOWN: i32 = 257;
pub const LEFT: i32 = 258;
pub const RIGHT: i32 = 259;
pub const CTRL_L: i32 = 260;
pub const CTRL_R: i32 = 261;
pub const ALT_L: i32 = 262;
pub const ALT_R: i32 = 263;
pub const SHIFT_L: i32 = 264;
pub const SHIFT_R: i32 = 265;
pub const CAPS: i32 = 266;
pub const NUM_LOCK: i32 = 267;
pub const HOME: i32 = 268;
pub const END: i32 = 269;
pub const DEL: i32 = 270;
pub const F1: i32 = 271;
pub const F2: i32 = 272;
pub const F3: i32 = 273;
pub const F4: i32 = 274;
pub const INSERT: i32 = 281;
pub const PAGE_UP: i32 = 282;
pub const PAGE_DOWN: i32 = 283;

// The original does not know these.
pub const F11: i32 = 284;
pub const MOUSE_LEFT: i32 = 300;
pub const MOUSE_RIGHT: i32 = 301;
pub const MOUSE_MIDDLE: i32 = 302;
pub const PAD_SOUTH: i32 = 310;
pub const PAD_EAST: i32 = 311;
pub const PAD_WEST: i32 = 312;
pub const PAD_NORTH: i32 = 313;
pub const PAD_LEFT_1: i32 = 314;
pub const PAD_RIGHT_1: i32 = 315;
pub const PAD_LEFT_2: i32 = 316;
pub const PAD_RIGHT_2: i32 = 317;
pub const PAD_START: i32 = 318;
pub const PAD_SELECT: i32 = 319;
pub const PAD_UP: i32 = 320;
pub const PAD_DOWN: i32 = 321;
pub const PAD_LEFT: i32 = 322;
pub const PAD_RIGHT: i32 = 323;

/// One more than the highest key code.
pub const COUNT: usize = 512;

/// The names that the scripts use for `get_key_code`.
const NAMES: [(&str, i32); 23] = [
    ("backspace", BACKSPACE),
    ("tab", TAB),
    ("enter", ENTER),
    ("esc", ESC),
    ("space", SPACE),
    ("up_arrow", UP),
    ("down_arrow", DOWN),
    ("left_arrow", LEFT),
    ("right_arrow", RIGHT),
    ("left_ctrl", CTRL_L),
    ("right_ctrl", CTRL_R),
    ("left_alt", ALT_L),
    ("right_alt", ALT_R),
    ("left_shift", SHIFT_L),
    ("right_shift", SHIFT_R),
    ("caps_lock", CAPS),
    ("num_lock", NUM_LOCK),
    ("home", HOME),
    ("end", END),
    ("del", DEL),
    ("insert", INSERT),
    ("pageup", PAGE_UP),
    ("pagedown", PAGE_DOWN),
];

pub fn code(name: &str) -> i32 {
    let name = name.to_ascii_lowercase();
    if let Some(&(_, code)) = NAMES.iter().find(|n| n.0 == name) {
        return code;
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<i32>().ok()).filter(|n| (1..=10).contains(n)) {
        return F1 + n - 1;
    }
    match name.as_bytes() {
        [c] => *c as i32,
        _ => -1,
    }
}
