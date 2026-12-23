//! Everything around the engine that the player sees, hears and touches.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gilrs::{Axis, Button, EventType, Gilrs};

use crate::audio::Audio;
use crate::canvas::Canvas;
use crate::engine::{Cue, Engine};
use crate::files::Files;
use crate::keys;
use crate::settings::Settings;
use crate::window::{Frames, Input, Order};

/// How much of a level fits on the screen. The game keeps everything awake that is this close.
pub const WIDE: (i32, i32) = (427, 240);
pub const NARROW: (i32, i32) = (320, 240);
/// Each pixel of the original's art takes up this many on the canvas, to each side.
pub const SCALE: i32 = 2;

/// A second press within this time makes the player sprint.
const DOUBLE_TAP: Duration = Duration::from_millis(280);
/// How far a stick has to go before it counts.
const DEAD_ZONE: f32 = 0.35;

/// What the player holds down, and where they point.
pub struct Controls {
    held: [bool; keys::COUNT],
    /// Went down since the last step of the game, even if it is up again.
    hit: [bool; keys::COUNT],
    /// Keys in the order in which they went down.
    presses: VecDeque<i32>,
    /// The mouse on the canvas.
    pub pointer: (f32, f32),
    pub stick: (f32, f32),
    /// Where the other stick points.
    pub aim: (f32, f32),
    /// The player last touched the gamepad, not the mouse.
    pub uses_pad: bool,
    /// The last press to the left or right, and whether it was the second in a row.
    last_tap: Option<(i32, Instant)>,
    sprint: Option<i32>,
    pub wheel: f32,
}

/// Which way a key goes, if it is one for moving sideways.
fn side(key: i32) -> i32 {
    const A: i32 = 'a' as i32;
    const D: i32 = 'd' as i32;
    match key {
        keys::LEFT | keys::PAD_LEFT | A => -1,
        keys::RIGHT | keys::PAD_RIGHT | D => 1,
        _ => 0,
    }
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            held: [false; keys::COUNT],
            hit: [false; keys::COUNT],
            presses: VecDeque::new(),
            pointer: (0.0, 0.0),
            stick: (0.0, 0.0),
            aim: (0.0, 0.0),
            uses_pad: false,
            last_tap: None,
            sprint: None,
            wheel: 0.0,
        }
    }

    fn key(&mut self, code: i32, down: bool) {
        let Some(held) = self.held.get_mut(code as usize) else { return };
        if down && !*held {
            self.hit[code as usize] = true;
            self.presses.push_back(code);
            let way = side(code);
            if way != 0 {
                let again = self.last_tap.is_some_and(|(w, at)| w == way && at.elapsed() < DOUBLE_TAP);
                self.sprint = again.then_some(code);
                self.last_tap = Some((way, Instant::now()));
            }
        } else if !down && self.sprint == Some(code) {
            self.sprint = None;
        }
        *held = down;
    }

    /// Whether a key is down, or was for a moment since the last step.
    pub fn down(&self, code: i32) -> bool {
        self.held[code as usize] || self.hit[code as usize]
    }

    pub fn any_down(&self, codes: &[i32]) -> bool {
        codes.iter().any(|&c| self.down(c))
    }

    /// The second press to one side is still held.
    pub fn sprints(&self) -> bool {
        self.sprint.is_some()
    }

    pub fn next_press(&mut self) -> Option<i32> {
        self.presses.pop_front()
    }

    /// Call this after each step that has used the controls.
    pub fn stepped(&mut self) {
        self.hit.fill(false);
    }

    /// Lets go of everything.
    pub fn release(&mut self) {
        self.held.fill(false);
        self.hit.fill(false);
        self.presses.clear();
        self.stick = (0.0, 0.0);
        self.aim = (0.0, 0.0);
        self.sprint = None;
        self.wheel = 0.0;
    }
}

pub struct Stage {
    pub canvas: Canvas,
    /// How much of the level the canvas shows.
    pub view: (i32, i32),
    pub controls: Controls,
    pub settings: Settings,
    /// The player wants to leave the program.
    pub closed: bool,
    /// The window is in front.
    pub focused: bool,
    /// A disc that was dropped onto the window.
    pub dropped: Option<PathBuf>,
    frames: Arc<Frames>,
    window: Box<dyn Fn(Order)>,
    inputs: Receiver<Input>,
    pads: Option<Gilrs>,
    audio: Option<Audio>,
    next_audio: Instant,
    /// What plays, or would if there were speakers.
    song: Option<(String, Rc<[u8]>)>,
    pub mute: bool,
}

impl Stage {
    pub fn new(frames: Arc<Frames>, window: Box<dyn Fn(Order)>, inputs: Receiver<Input>, settings: Settings) -> Stage {
        let view = if settings.narrow { NARROW } else { WIDE };
        let (w, h) = (view.0 * SCALE, view.1 * SCALE);
        Stage {
            canvas: Canvas::new(w, h),
            view,
            controls: Controls::new(),
            settings,
            closed: false,
            focused: true,
            dropped: None,
            frames,
            window,
            inputs,
            pads: Gilrs::new().ok(),
            audio: None,
            next_audio: Instant::now(),
            song: None,
            mute: false,
        }
    }

    /// Finds out what the player has done since the last time.
    pub fn listen(&mut self) {
        while let Ok(input) = self.inputs.try_recv() {
            self.take(input);
        }
        self.listen_to_pads();
    }

    fn take(&mut self, input: Input) {
        match input {
            Input::Key { code, down } => {
                let alt = self.controls.held[keys::ALT_L as usize] || self.controls.held[keys::ALT_R as usize];
                if down && (code == keys::F11 || code == keys::ENTER && alt) {
                    self.settings.fullscreen ^= true;
                    (self.window)(Order::Fullscreen(self.settings.fullscreen));
                } else if down && code == keys::F2 {
                    self.settings.tube ^= true;
                    (self.window)(Order::Tube(self.settings.tube));
                } else if down && code == keys::F3 {
                    self.settings.classic ^= true;
                } else if down && code == keys::F4 && alt {
                    self.closed = true;
                } else {
                    self.controls.key(code, down);
                    if code >= keys::MOUSE_LEFT {
                        self.controls.uses_pad = false;
                    }
                }
            }
            Input::Pointer { x, y } => {
                let (x1, y1) = self.controls.pointer;
                if (x - x1).abs() + (y - y1).abs() > 0.5 {
                    self.controls.uses_pad = false;
                }
                self.controls.pointer =
                    (x.clamp(0.0, self.canvas.w as f32 - 1.0), y.clamp(0.0, self.canvas.h as f32 - 1.0));
            }
            Input::Wheel(steps) => self.controls.wheel += steps,
            Input::Focus(on) => {
                self.focused = on;
                if !on {
                    self.controls.release();
                }
            }
            Input::File(path) => self.dropped = Some(path),
            Input::Close => self.closed = true,
        }
    }

    fn listen_to_pads(&mut self) {
        let Some(pads) = &mut self.pads else { return };
        while let Some(event) = pads.next_event() {
            let (button, down) = match event.event {
                EventType::ButtonPressed(b, _) => (b, true),
                EventType::ButtonReleased(b, _) => (b, false),
                EventType::AxisChanged(axis, value, _) => {
                    let c = &mut self.controls;
                    match axis {
                        Axis::LeftStickX => c.stick.0 = value,
                        Axis::LeftStickY => c.stick.1 = -value,
                        Axis::RightStickX => c.aim.0 = value,
                        Axis::RightStickY => c.aim.1 = -value,
                        _ => continue,
                    }
                    if value.abs() > DEAD_ZONE {
                        c.uses_pad = true;
                    }
                    continue;
                }
                EventType::Disconnected => {
                    self.controls.release();
                    continue;
                }
                _ => continue,
            };
            let code = match button {
                Button::South => keys::PAD_SOUTH,
                Button::East => keys::PAD_EAST,
                Button::West => keys::PAD_WEST,
                Button::North => keys::PAD_NORTH,
                Button::LeftTrigger => keys::PAD_LEFT_1,
                Button::RightTrigger => keys::PAD_RIGHT_1,
                Button::LeftTrigger2 => keys::PAD_LEFT_2,
                Button::RightTrigger2 => keys::PAD_RIGHT_2,
                Button::Start => keys::PAD_START,
                Button::Select => keys::PAD_SELECT,
                Button::DPadUp => keys::PAD_UP,
                Button::DPadDown => keys::PAD_DOWN,
                Button::DPadLeft => keys::PAD_LEFT,
                Button::DPadRight => keys::PAD_RIGHT,
                _ => continue,
            };
            self.controls.uses_pad = true;
            self.controls.key(code, down);
        }
    }

    /// Which way the player wants to go: -1, 0 or 1 to each axis.
    pub fn direction(&self) -> (i32, i32) {
        let c = &self.controls;
        let letter = |l: char| l as i32;
        let left = c.any_down(&[keys::LEFT, letter('a'), keys::PAD_LEFT]) || c.stick.0 < -DEAD_ZONE;
        let right = c.any_down(&[keys::RIGHT, letter('d'), keys::PAD_RIGHT]) || c.stick.0 > DEAD_ZONE;
        let up = c.any_down(&[keys::UP, letter('w'), keys::SPACE, keys::PAD_UP, keys::PAD_SOUTH])
            || c.stick.1 < -0.6;
        let down = c.any_down(&[keys::DOWN, letter('s'), keys::PAD_DOWN]) || c.stick.1 > 0.6;
        (right as i32 - left as i32, down as i32 - up as i32)
    }

    /// Sends the canvas to the window. It waits for the window to show the one before.
    pub fn show(&mut self) {
        let (w, h) = (self.canvas.w, self.canvas.h);
        self.frames.give(&mut self.canvas);
        // What comes back is an older picture, or the empty one from the start.
        if (self.canvas.w, self.canvas.h) != (w, h) {
            self.canvas = Canvas::new(w, h);
        }
        (self.window)(Order::Picture);
    }

    pub fn tell(&self, order: Order) {
        (self.window)(order);
    }

    // ---- sound ---------------------------------------------------------------------------------

    /// The speakers, if there are any. After a change of headphones it looks for the new ones.
    fn speakers(&mut self) -> Option<&mut Audio> {
        if self.mute {
            return None;
        }
        let lost = self.audio.as_ref().is_none_or(Audio::is_lost);
        if lost && Instant::now() >= self.next_audio {
            self.next_audio = Instant::now() + Duration::from_secs(2);
            self.audio = None;
            self.audio = Audio::open();
            if let Some(audio) = &mut self.audio {
                audio.set_music_volume(self.settings.music_volume);
                if let Some((_, data)) = &self.song {
                    audio.play_song(data);
                }
            }
        }
        self.audio.as_mut()
    }

    /// Plays a song, unless it is the one that plays already.
    pub fn play_song(&mut self, files: &Files, name: &str) {
        if self.song.as_ref().is_some_and(|s| s.0 == name) {
            return;
        }
        let Some(data) = files.read(name) else { return };
        self.speakers();
        if let Some(audio) = &mut self.audio {
            audio.play_song(&data);
        }
        self.song = Some((name.to_string(), data));
    }

    pub fn stop_song(&mut self) {
        self.song = None;
        if let Some(audio) = &mut self.audio {
            audio.stop_song();
        }
    }

    /// Plays one of the original's effects, as loud as it is.
    pub fn play(&mut self, e: &Engine, id: i32, volume: i32) {
        let volume = volume * self.settings.sfx_volume / 127;
        if id >= 0 && volume > 0 {
            if let (Some(sound), Some(audio)) = (e.assets.sound(&e.files, id as u32), self.speakers()) {
                audio.play(&sound, volume);
            }
        }
    }

    /// Plays what the engine and the scripts have asked for.
    pub fn play_cues(&mut self, e: &mut Engine) {
        for cue in std::mem::take(&mut e.cues) {
            match cue {
                Cue::Sound { id, volume } => {
                    if let (Some(sound), Some(audio)) = (e.assets.sound(&e.files, id), self.speakers()) {
                        audio.play(&sound, volume);
                    }
                }
                Cue::Song(name) => self.play_song(&e.files, &name),
                Cue::StopSong => self.stop_song(),
            }
        }
    }

    pub fn set_music_volume(&mut self, volume: i32) {
        self.settings.music_volume = volume.clamp(0, 127);
        if let Some(audio) = &self.audio {
            audio.set_music_volume(self.settings.music_volume);
        }
    }
}
