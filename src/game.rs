//! Plays the levels: fifteen steps in a second, and as many pictures as the screen shows.
//! Follows the main loop of `game.cpp`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::demo::Demo;
use crate::engine::Engine;
use crate::keys;
use crate::menu::{save_name, Choice};
use crate::modern::Melt;
use crate::object::DEAD;
use crate::player::{FAST_POWER, SPECIAL_POWER};
use crate::scene::Scene;
use crate::shell::{SharedShell, Shell};
use crate::stage::Stage;
use crate::view::Input;

/// The time that a step of the game takes.
const STEP: Duration = Duration::from_nanos(1_000_000_000 / 15);
/// How much of a level the original shows.
const VIEW_W: i32 = 316;
const VIEW_H: i32 = 162;
/// How long the last picture runs down the screen when the player starts again.
const DEATH_MELT: f32 = 0.78;
/// How far from the player the gamepad puts the gun sight.
const AIM_DISTANCE: f32 = 90.0;

/// Why the game has stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stop {
    /// The player wants the menu.
    Menu,
    /// The last level is done.
    End,
    Closed,
}

/// Where the player aims, on the canvas.
fn aim(e: &Engine, stage: &Stage, scene: &Scene) -> (f32, f32) {
    let c = &stage.controls;
    let Some(focus) = e.focus().filter(|_| c.uses_pad) else { return c.pointer };
    let o = &e.objs[focus];
    let length = (c.aim.0 * c.aim.0 + c.aim.1 * c.aim.1).sqrt();
    let way = if length > 0.3 { (c.aim.0 / length, c.aim.1 / length) } else { (o.direction as f32, 0.0) };
    scene.to_canvas(o.x as f32 + way.0 * AIM_DISTANCE, o.y as f32 - 17.0 + way.1 * AIM_DISTANCE)
}

/// What the player does in the next step of the game.
fn input(e: &Engine, stage: &Stage, scene: &Scene) -> Input {
    let c = &stage.controls;
    let (x, y) = stage.direction();
    let (pointer_x, pointer_y) = scene.to_level(aim(e, stage, scene));
    let fast = e.focus().is_some_and(|f| e.lvar(f, SPECIAL_POWER) == FAST_POWER);
    let special = [keys::MOUSE_RIGHT, keys::SHIFT_L, keys::SHIFT_R, 'e' as i32, keys::PAD_EAST, keys::PAD_LEFT_2];
    let fire = [keys::MOUSE_LEFT, keys::CTRL_R, keys::PAD_WEST, keys::PAD_RIGHT_2];
    Input {
        x,
        y,
        special: c.any_down(&special) || fast && c.sprints(),
        fire: c.any_down(&fire),
        b3: false,
        b4: false,
        pointer_x,
        pointer_y,
    }
}

/// Changes weapons as the player asks.
fn choose_weapon(e: &mut Engine, key: i32) {
    let v = &mut e.players[0];
    match key {
        keys::HOME | keys::CTRL_L | keys::PAD_LEFT_1 => v.last_weapon(),
        keys::PAGE_UP | keys::INSERT | keys::PAD_RIGHT_1 => v.next_weapon(),
        _ => match u8::try_from(key) {
            Ok(b',') => v.last_weapon(),
            Ok(b'.') => v.next_weapon(),
            Ok(b'1') => v.new_weapon = Some(0),
            Ok(n @ b'2'..=b'8') => v.choose_weapon((n - b'1') as i32),
            _ => {}
        },
    }
}

/// Loads a level and puts on its music.
fn enter_level(e: &mut Engine, shell: &mut Shell, name: &str) -> bool {
    if !e.load_level(name) {
        return false;
    }
    if let Some(song) = e.level_song() {
        shell.stage.play_song(&e.files, &song);
    }
    e.cues.clear();
    e.players[0].keys.fill(false);
    shell.scene.enter(e);
    true
}

/// Draws the game as it is right now and shows it. `sight` is where the player aims.
fn picture(e: &mut Engine, shell: &mut Shell, part: f32, sight: Option<(f32, f32)>, paused: bool) {
    let (scene, on) = (&mut shell.scene, &mut shell.stage.canvas);
    scene.plain = shell.stage.settings.classic;
    scene.level(e, on, part);
    scene.overlay(e, on);
    if paused {
        scene.pause(on);
    }
    if let Some(at) = sight {
        scene.sight(e, on, at);
    }
    if shell.melt.as_mut().is_some_and(|m| !m.draw(on)) {
        shell.melt = None;
    }
    shell.stage.show();
}

/// Says when it is time for the next step.
struct Clock {
    next: Instant,
    /// How long it is from the last step to the next.
    pause: Duration,
}

impl Clock {
    fn new() -> Clock {
        Clock { next: Instant::now() + STEP, pause: STEP }
    }

    /// Returns whether a step was due at this moment. After a long wait the game goes on from where it was instead of
    /// catching up.
    fn rings(&mut self, now: Instant) -> bool {
        if now > self.next + 4 * STEP {
            self.next = now;
        }
        now >= self.next
    }

    /// Call this after each step.
    fn stepped(&mut self, scene: &Scene) {
        self.pause = if scene.slow() { 2 * STEP } else { STEP };
        self.next += self.pause;
    }

    /// How much of the time between the last step and the next has passed.
    fn part(&self) -> f32 {
        let left = self.next.saturating_duration_since(Instant::now());
        (1.0 - left.as_secs_f32() / self.pause.as_secs_f32()).clamp(0.0, 1.0)
    }
}

/// Plays the level that is loaded, and those that follow, until something ends the game.
fn play(e: &mut Engine, shared: &SharedShell) -> Stop {
    let mut clock = Clock::new();
    let mut paused = false;
    shared.borrow_mut().stage.controls.release();
    loop {
        {
            let shell = &mut *shared.borrow_mut();
            shell.stage.listen();
            if shell.stage.closed {
                return Stop::Closed;
            }
            paused |= !shell.stage.focused;
            let dead = e.focus().is_some_and(|f| e.objs[f].state == DEAD);
            while let Some(key) = shell.press() {
                let is = |c: char| key == c as i32;
                if matches!(key, keys::ESC | keys::PAD_SELECT) {
                    return Stop::Menu;
                } else if key == keys::F1 || is('h') || is('/') {
                    shell.help(e);
                    shell.stage.controls.release();
                    clock = Clock::new();
                } else if paused {
                    let go = [keys::SPACE, keys::ENTER, keys::MOUSE_LEFT, keys::PAD_START, keys::PAD_SOUTH];
                    if go.contains(&key) || is('p') {
                        paused = false;
                        shell.stage.controls.release();
                        clock = Clock::new();
                    }
                } else if is('p') || key == keys::PAD_START && !dead {
                    paused = true;
                } else if is('v') {
                    let back = shell.stage.canvas.clone();
                    shell.volume(e, &back);
                    shell.stage.controls.release();
                    clock = Clock::new();
                } else {
                    choose_weapon(e, key);
                }
            }
            let wheel = std::mem::take(&mut shell.stage.controls.wheel);
            if wheel != 0.0 && !paused {
                let v = &mut e.players[0];
                if wheel > 0.0 { v.last_weapon() } else { v.next_weapon() }
            }
        }
        // The player has to see where they are before anything happens there.
        if shared.borrow().melt.is_some() {
            clock = Clock::new();
        }
        let now = Instant::now();
        while !paused && clock.rings(now) {
            if let Some(stop) = step(e, shared) {
                return stop;
            }
            clock.stepped(&shared.borrow().scene);
        }
        // A new level is there even when the player has turned to another window.
        if paused && !change_level(e, shared) {
            return Stop::Menu;
        }
        let shell = &mut *shared.borrow_mut();
        let at = aim(e, &shell.stage, &shell.scene);
        picture(e, shell, if paused { 1.0 } else { clock.part() }, Some(at), paused);
    }
}

/// Goes to another level if a script wants that. Returns false if there is no such level.
fn change_level(e: &mut Engine, shared: &SharedShell) -> bool {
    let Some(name) = e.wanted_level.take() else { return true };
    let shell = &mut *shared.borrow_mut();
    // The old picture runs down the screen with the new level behind it. After a report, that is the
    // report.
    if !shell.scene.plain && shell.melt.is_none() {
        shell.melt = Some(Melt::new(shell.stage.canvas.clone(), DEATH_MELT));
    }
    enter_level(e, shell, &name)
}

/// One step of the game, with all that belongs to it.
fn step(e: &mut Engine, shared: &SharedShell) -> Option<Stop> {
    if !change_level(e, shared) {
        return Some(Stop::Menu);
    }
    {
        let shell = &mut *shared.borrow_mut();
        let input = input(e, &shell.stage, &shell.scene);
        let controls = &mut shell.stage.controls;
        let v = &mut e.players[0];
        v.set_input(&input);
        if let Some(weapon) = v.new_weapon.take() {
            v.current_weapon = weapon;
        }
        for (code, down) in v.keys.iter_mut().enumerate() {
            *down = controls.down(code as i32);
        }
        // Any of these lets a dead player go on.
        v.keys[keys::SPACE as usize] |= controls.any_down(&[keys::PAD_SOUTH, keys::PAD_START]);
        e.keys_down.copy_from_slice(&e.players[0].keys);
        e.sfx_volume = shell.stage.settings.sfx_volume;
        controls.stepped();
    }
    // A script may ask the shell for something in here.
    e.step();
    let shell = &mut *shared.borrow_mut();
    shell.scene.step(e);
    shell.stage.play_cues(e);
    std::mem::take(&mut e.wanted_end).then_some(Stop::End)
}

/// Plays a recording until it is over or the player touches something.
fn show_demo(e: &mut Engine, shared: &SharedShell, name: &str) {
    let Some(mut demo) = e.files.read(name).and_then(Demo::open) else { return };
    let shell = &mut *shared.borrow_mut();
    shell.fade_out(16);
    if e.start_demo(&demo) {
        shell.scene.enter(e);
        shell.stage.controls.release();
        e.cues.clear();
        let mut clock = Clock::new();
        'demo: while !shell.stage.closed && shell.press().is_none() {
            let now = Instant::now();
            while clock.rings(now) {
                let Some(packet) = demo.next() else { break 'demo };
                // The disc's scripts are a little newer than its recording, so things go differently after
                // a while. The original does not mind either.
                e.process_packet(&packet);
                if e.wanted_level.is_some() || e.focus().is_none_or(|f| e.objs[f].state == DEAD) {
                    break 'demo;
                }
                e.sfx_volume = shell.stage.settings.sfx_volume;
                e.step();
                shell.scene.step(e);
                shell.stage.play_cues(e);
                clock.stepped(&shell.scene);
            }
            picture(e, shell, clock.part(), None, false);
            shell.stage.listen();
        }
        if !shell.stage.closed {
            shell.fade_out(16);
        }
    }
    (e.wanted_level, e.wanted_end) = (None, false);
    e.cues.clear();
    e.set_difficulty(&shell.stage.settings.difficulty);
    e.reset_player(0);
    e.drop_level();
}

/// The names of the recordings that can be shown. The retail disc has one, but not the level it was made on.
fn demos(e: &mut Engine) -> Vec<String> {
    let mut names = Vec::new();
    let mut list = e.global("demos").unwrap_or_default();
    while list.truthy() {
        let name = e.lisp.car(list);
        names.push(e.string_of(name));
        list = e.lisp.cdr(list);
    }
    names.retain(|n| e.files.read(n).and_then(Demo::open).is_some_and(|d| e.files.read(&d.level).is_some()));
    names
}

/// The whole game, from the title until the player leaves. `level` skips the title, and `at` is where
/// the player starts in it.
pub fn run(e: &mut Engine, stage: Stage, level: Option<String>, mut at: Option<(i32, i32)>) -> Stage {
    // The scripts have to draw as much as the window shows.
    let (w, h) = stage.view;
    e.draw_margin = (((w - VIEW_W + 1) / 2).max(0), ((h - VIEW_H + 1) / 2).max(0));
    let scene = Scene::new(e);
    let shared: SharedShell = Rc::new(RefCell::new(Shell { stage, scene, melt: None, has_demo: false }));
    e.front = Some(Box::new(shared.clone()));
    e.set_difficulty(&shared.borrow().stage.settings.difficulty);
    let mut choice = None;
    if let Some(level) = level {
        e.first_level = level;
        choice = Some(Choice::Start);
    } else {
        shared.borrow_mut().title(e);
    }
    let demos = demos(e);
    shared.borrow_mut().has_demo = !demos.is_empty();
    let mut demo = 0;
    let mut fresh = true;
    loop {
        let wanted = choice.take().unwrap_or_else(|| shared.borrow_mut().menu(e, fresh));
        fresh = true;
        let ready = match wanted {
            Choice::Quit => break,
            Choice::Return => true,
            Choice::Start => {
                let first = e.first_level.clone();
                let ok = enter_level(e, &mut shared.borrow_mut(), &first);
                e.reset_player(0);
                if let (Some((x, y)), Some(focus)) = (at.take(), e.focus()) {
                    (e.objs[focus].x, e.objs[focus].y) = (x, y);
                }
                shared.borrow_mut().scene.enter(e);
                ok
            }
            Choice::Load(slot) => {
                e.last_slot = slot;
                enter_level(e, &mut shared.borrow_mut(), &save_name(slot))
            }
            Choice::Demo => {
                if let Some(name) = demos.get(demo % demos.len().max(1)) {
                    show_demo(e, &shared, name);
                }
                demo += 1;
                false
            }
        };
        if !ready {
            continue;
        }
        match play(e, &shared) {
            Stop::Closed => break,
            Stop::Menu => fresh = false,
            Stop::End => {
                shared.borrow_mut().ending(e);
                e.drop_level();
            }
        }
    }
    e.front = None;
    let mut shell = match Rc::try_unwrap(shared) {
        Ok(shell) => shell.into_inner(),
        Err(_) => unreachable!("only the engine had the other reference"),
    };
    if !shell.stage.closed {
        shell.fade_out(12);
    }
    shell.stage
}
