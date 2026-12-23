//! Tests that need the original's files:
//! `ReDisAbuse --check <disc> [levels] [tour] [saves] [ending] [songs] [demo file...]
//! [find=<type>] [picture=<level or demo>,<step>,<file.bmp>[,<x>,<y>]]
//! [sound=<level or demo>,<steps>,<file.wav>[,<x>,<y>]]`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::audio::Tape;
use crate::canvas::Canvas;
use crate::demo::Demo;
use crate::disc::Disc;
use crate::engine::{Cue, Engine, Front};
use crate::files::Files;
use crate::scene::Scene;
use crate::stage::{SCALE, WIDE};
use crate::synth::RATE;
use crate::view::Input;

fn start(disc: &str, folder: &Path) -> Result<Engine, String> {
    let disc = Disc::open(Path::new(disc))?;
    let now = Instant::now();
    let e = Engine::new(Files::new(disc, folder.to_path_buf()), true)?;
    println!(
        "scripts: {} types, {} weapons, {} items, {} errors, {} ms",
        e.types.len(),
        e.weapon_types.len(),
        e.assets.len(),
        e.script_errors,
        now.elapsed().as_millis()
    );
    Ok(e)
}

/// Plays a recording of the original and compares every checksum in it.
fn replay(e: &mut Engine, path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let Some(mut demo) = fs::read(path).ok().and_then(|d| Demo::open(d.into())) else {
        println!("{name}: not a demo");
        return false;
    };
    if !e.start_demo(&demo) {
        println!("{name}: cannot load {}", demo.level);
        return false;
    }
    if let Ok(view) = std::env::var("REDISABUSE_VIEW") {
        let n: Vec<i32> = view.split(',').filter_map(|n| n.parse().ok()).collect();
        let v = &mut e.players[0];
        (v.cx1, v.cy1, v.cx2, v.cy2) = (n[0], n[1], n[2], n[3]);
    }
    let show = std::env::var("REDISABUSE_SHOW").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let (mut steps, mut same) = (0, 0);
    let mut first = None;
    while let Some(packet) = demo.next() {
        if let Some(sync) = e.process_packet(&packet) {
            if steps < show {
                let f = e.focus().unwrap_or_default();
                let (x, y) = (e.objs[f].x, e.objs[f].y);
                let rand = sync.recorded ^ x as u16 ^ y as u16;
                println!("{steps}: recorded {:04x} ours {:04x}; at {x} {y}, random {} instead of {rand}; {packet:02x?}", sync.recorded, sync.ours, e.rand_on);
                let v = &e.players[0];
                println!("   camera {} {}, last {} {}, shift {} {}, pan {} {}", v.xoff(), v.yoff(), v.last_x, v.last_y, v.shift_right, v.shift_down, v.pan_x, v.pan_y);
            }
            if sync.recorded == sync.ours {
                same += 1;
            } else if first.is_none() {
                first = Some(steps);
            }
        }
        e.trace = steps < show;
        e.step();
        e.collect_draws();
        steps += 1;
        if let Some(level) = e.wanted_level.take() {
            println!("{name}: wants {level} at step {steps}");
            break;
        }
    }
    let what = match first {
        None => "all the same".to_string(),
        Some(n) => format!("first difference at step {n}"),
    };
    println!("{name}: {same} of {steps} checksums agree, {what}");
    first.is_none()
}

/// Loads every level and lets it run for a while.
fn levels(e: &mut Engine) -> bool {
    let mut ok = true;
    let mut names: Vec<String> =
        e.files.disc.names().into_iter().filter(|n| n.starts_with("levels/") && n.ends_with(".spe")).collect();
    names.sort();
    for name in names {
        let errors = e.script_errors;
        let now = Instant::now();
        ok &= e.load_level(&name);
        for p in 0..e.players.len() {
            e.reset_player(p);
        }
        let loaded = now.elapsed().as_millis();
        let total = e.all_objects().len();
        let now = Instant::now();
        for _ in 0..300 {
            e.step();
            e.collect_draws();
        }
        ok &= e.script_errors == errors;
        println!(
            "{name}: {total} objects, {} lights, song {:?}, loaded in {loaded} ms, 300 steps in {} ms, {} errors",
            e.lights.len(),
            e.level_song(),
            now.elapsed().as_millis(),
            e.script_errors - errors
        );
    }
    ok
}

/// Visits many places in every level, where the player shoots around, and draws all of it. Finds
/// pictures that the program cannot draw, and those that take long.
fn tour(e: &mut Engine) -> bool {
    let mut names: Vec<String> =
        e.files.disc.names().into_iter().filter(|n| n.starts_with("levels/") && n.ends_with(".spe")).collect();
    names.sort();
    let mut dice = 1u32;
    let mut roll = |below: i32| {
        dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        ((dice >> 8) % below.max(1) as u32) as i32
    };
    let mut scene = Scene::new(e);
    let mut canvas = Canvas::new(WIDE.0 * SCALE, WIDE.1 * SCALE);
    for name in names {
        if !e.load_level(&name) {
            return false;
        }
        e.reset_player(0);
        scene.enter(e);
        let all = e.all_objects();
        let places: Vec<(i32, i32)> =
            all.iter().step_by((all.len() / 40).max(1)).map(|&id| (e.objs[id].x, e.objs[id].y)).collect();
        let (mut total, mut longest, mut pictures) = (0.0, (0.0, (0, 0)), 0);
        for &(x, y) in &places {
            let Some(focus) = e.focus() else { return false };
            (e.objs[focus].x, e.objs[focus].y, e.objs[focus].hp) = (x, y, 100);
            let weapons = e.weapon_types.len() as i32;
            let v = &mut e.players[0];
            v.weapons.fill(100);
            v.current_weapon = roll(weapons);
            for step in 0..12 {
                let sight = (roll(1000) as f32 - 70.0, roll(600) as f32 - 60.0);
                let (pointer_x, pointer_y) = scene.to_level(sight);
                let (x, y) = (roll(3) - 1, roll(3) - 1);
                let input = Input { x, y, special: roll(2) == 0, fire: true, b3: false, b4: false, pointer_x, pointer_y };
                e.players[0].set_input(&input);
                e.step();
                e.cues.clear();
                if e.wanted_level.take().is_some() || e.level.first.is_none() {
                    e.load_level(&name);
                    e.reset_player(0);
                    scene.enter(e);
                }
                e.wanted_end = false;
                scene.step(e);
                if step % 3 != 2 {
                    continue;
                }
                scene.plain = step == 11;
                let now = Instant::now();
                scene.level(e, &mut canvas, roll(100) as f32 / 100.0);
                scene.overlay(e, &mut canvas);
                scene.sight(e, &mut canvas, sight);
                let time = now.elapsed().as_secs_f32() * 1000.0;
                if !scene.plain {
                    (total, pictures) = (total + time, pictures + 1);
                    if time > longest.0 {
                        longest = (time, (e.objs[focus].x, e.objs[focus].y));
                    }
                }
                scene.plain = false;
            }
        }
        let last = canvas.clone();
        if let Some(report) = crate::modern::Report::new(e) {
            report.draw(&mut canvas, &last, 1000);
            print!("{} | ", report.summary());
        }
        println!(
            "{name}: {pictures} pictures, {:.2} ms each, at most {:.2} ms at {:?}",
            total / pictures.max(1) as f32,
            longest.0,
            longest.1
        );
    }
    true
}

/// Plays the first two minutes of every song and tells how loud they are. Writes them to a folder too,
/// if there is one to write to.
fn songs(e: &Engine) -> bool {
    let mut names: Vec<String> = e.files.disc.names().into_iter().filter(|n| n.ends_with(".hmi")).collect();
    names.sort();
    let folder = std::env::var("REDISABUSE_SONGS").map(PathBuf::from).ok();
    for name in &names {
        let now = Instant::now();
        let Some(samples) = e.files.read(name).and_then(|d| crate::audio::record(&d, 120)) else {
            println!("{name}: does not play");
            return false;
        };
        let power: f32 = samples.iter().flatten().map(|s| s * s).sum::<f32>() / (2 * samples.len()) as f32;
        let peak = samples.iter().flatten().fold(0f32, |a, s| a.max(s.abs()));
        println!("{name}: level {:.3}, peak {peak:.2}, {} ms", power.sqrt(), now.elapsed().as_millis());
        if let Some(folder) = &folder {
            let path = folder.join(name.replace('/', "-").replace(".hmi", ".f32"));
            let bytes: Vec<u8> = samples.iter().flatten().flat_map(|s| s.to_le_bytes()).collect();
            if let Err(why) = fs::write(&path, bytes) {
                println!("{}: {why}", path.display());
            }
        }
    }
    !names.is_empty()
}

/// Writes a picture that any program can open.
fn write_bmp(path: &Path, canvas: &Canvas) -> bool {
    let size = canvas.pixels.len() * 4;
    let mut out = b"BM".to_vec();
    for n in [54 + size as u32, 0, 54, 40, canvas.w as u32, -canvas.h as u32, 1 | 32 << 16, 0, size as u32, 0, 0, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    out.extend(canvas.pixels.iter().flat_map(|p| p.to_le_bytes()));
    fs::write(path, out).map_err(|why| println!("{}: {why}", path.display())).is_ok()
}

/// Starts a level, with the player at some place, or a demo.
fn begin(e: &mut Engine, name: &str, place: &[&str]) -> Option<Option<Demo>> {
    if name.ends_with(".dat") {
        let demo = fs::read(name).ok().map(|d| d.into()).or_else(|| e.files.read(name)).and_then(Demo::open);
        if !demo.as_ref().is_some_and(|d| e.start_demo(d)) {
            println!("{name}: not a demo");
            return None;
        }
        return Some(demo);
    }
    if !e.load_level(name) {
        println!("{name}: not a level");
        return None;
    }
    e.reset_player(0);
    let place: Vec<i32> = place.iter().filter_map(|n| n.parse().ok()).collect();
    if let ([x, y], Some(focus)) = (&place[..], e.focus()) {
        (e.objs[focus].x, e.objs[focus].y) = (*x, *y);
    }
    Some(None)
}

/// Plays a level or a demo for some steps, and writes down what the speakers would play.
fn sound(e: &mut Engine, what: &str) -> bool {
    let parts: Vec<&str> = what.split(',').collect();
    let [name, steps, file, ..] = parts[..] else {
        println!("sound=<level or demo>,<steps>,<file.wav>[,<x>,<y>]");
        return false;
    };
    let Some(mut demo) = begin(e, name, &parts[3..]) else { return false };
    e.cues.clear();
    let mut tape = Tape::new();
    // A level without a song of its own keeps the last one, which is the title's at first.
    let song = e.level_song().unwrap_or_else(|| "music/intro.hmi".to_string());
    println!("{name}: song {song}");
    if let Some(data) = e.files.read(&song) {
        tape.play_song(&data);
    }
    for step in 0..steps.parse().unwrap_or(0) {
        if let Some(packet) = demo.as_mut().and_then(Demo::next) {
            e.process_packet(&packet);
        }
        e.step();
        for cue in std::mem::take(&mut e.cues) {
            match cue {
                Cue::Sound { id, volume } => {
                    if let Some(sound) = e.assets.sound(&e.files, id) {
                        println!("{step}: {} volume {volume}", e.assets.file(id));
                        tape.play(&sound, volume);
                    }
                }
                Cue::Song(name) => {
                    println!("{step}: song {name}");
                    if let Some(data) = e.files.read(&name) {
                        tape.play_song(&data);
                    }
                }
                Cue::StopSong => {}
            }
        }
        tape.step();
    }
    let samples: Vec<u8> = tape.samples.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + samples.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    for n in [16, 1 | 2 << 16, RATE, RATE * 4, 4 | 16 << 16] {
        out.extend(n.to_le_bytes());
    }
    out.extend(b"data");
    out.extend((samples.len() as u32).to_le_bytes());
    out.extend(samples);
    fs::write(file, out).map_err(|why| println!("{file}: {why}")).is_ok()
}

/// Plays a level or a demo up to some step, and writes down what the window would show then.
fn picture(e: &mut Engine, what: &str) -> bool {
    let parts: Vec<&str> = what.split(',').collect();
    let [name, steps, file, ..] = parts[..] else {
        println!("picture=<level or demo>,<step>,<file.bmp>[,<x>,<y>]");
        return false;
    };
    let Some(mut demo) = begin(e, name, &parts[3..]) else { return false };
    let mut scene = Scene::new(e);
    scene.enter(e);
    // 20.75 shows a later moment between two steps than 20, which is in the middle.
    let time: f32 = steps.parse().unwrap_or(0.0);
    let part = if steps.contains('.') { time.fract() } else { 0.5 };
    for _ in 0..time as u32 {
        if let Some(packet) = demo.as_mut().and_then(Demo::next) {
            e.process_packet(&packet);
        }
        e.step();
        scene.step(e);
    }
    let mut canvas = Canvas::new(WIDE.0 * SCALE, WIDE.1 * SCALE);
    let now = Instant::now();
    const TIMES: u32 = 20;
    for _ in 0..TIMES {
        scene.level(e, &mut canvas, part);
        scene.overlay(e, &mut canvas);
    }
    println!("{name}: {:.2} ms for each picture", now.elapsed().as_secs_f32() * 1000.0 / TIMES as f32);
    write_bmp(Path::new(file), &canvas)
}

/// Always saves in the same place.
struct FirstSlot;

impl Front for FirstSlot {
    fn choose_slot(&mut self, _: &mut Engine) -> i32 {
        SLOT
    }

    fn show_stats(&mut self, _: &mut Engine) {}
}

const SLOT: i32 = 5;

/// Everything about a level that the next steps depend on.
fn state(e: &Engine) -> Vec<String> {
    let mut all = vec![format!("{} tick {} rand {}", e.level.first_name, e.level.tick, e.rand_on)];
    let objects = e.all_objects();
    let number = |id| objects.iter().position(|&o| o == id);
    for &id in &objects {
        let o = &e.objs[id];
        let links: Vec<_> = o.objs.iter().map(|&o| number(o)).collect();
        let what = (o.otype, o.state, o.frame, o.x, o.y, o.direction, o.hp, o.aistate, o.aistate_time);
        all.push(format!("{what:?} {links:?} {} lights {:?}", o.lights.len(), o.lvars));
    }
    all.extend(e.lights.iter().map(|l| format!("light {} {} {} {} {}", l.kind, l.x, l.y, l.inner, l.outer)));
    all
}

/// Saves the game at each station of each level, loads it again, and compares the two.
fn saves(e: &mut Engine) -> bool {
    let mut names: Vec<String> =
        e.files.disc.names().into_iter().filter(|n| n.starts_with("levels/level") && n.ends_with(".spe")).collect();
    names.sort();
    e.front = Some(Box::new(FirstSlot));
    let Some(station) = e.type_names.iter().position(|n| &**n == "RESTART_POSITION") else { return false };
    let (mut ok, mut total) = (true, 0);
    for name in names {
        if !e.load_level(&name) {
            return false;
        }
        e.reset_player(0);
        let objects = e.all_objects();
        let places: Vec<_> = objects.iter().map(|&o| &e.objs[o]).filter(|o| o.otype as usize == station).collect();
        let places: Vec<_> = places.iter().map(|o| (o.x, o.y)).collect();
        for &(x, y) in &places {
            let path = crate::menu::save_name(SLOT);
            if let Some(file) = e.files.local(&path) {
                let _ = fs::remove_file(file);
            }
            e.load_level(&name);
            e.reset_player(0);
            let Some(focus) = e.focus() else { return false };
            let mut saved = false;
            for step in 0..40 {
                // Some stations have no floor below them until something happens.
                (e.objs[focus].x, e.objs[focus].y) = (x, y);
                let press = Input { y: (step > 10) as i32, ..Input::default() };
                e.players[0].set_input(&press);
                e.step();
                if e.files.read_local(&path).is_some() {
                    saved = true;
                    break;
                }
            }
            total += 1;
            if !saved {
                let o = &e.objs[focus];
                println!("{name}: nothing was saved at {x} {y}, the player is at {} {} with {} health", o.x, o.y, o.hp);
                ok = false;
                continue;
            }
            // The station saved in the middle of a step, so save again to have the same moment twice.
            ok &= e.save_level(&path);
            let before = state(e);
            let first = e.level.first_name.clone();
            ok &= e.load_level(&path) && e.level.first_name == first;
            let after = state(e);
            let other = before.iter().zip(&after).filter(|(a, b)| a != b).count() + before.len().abs_diff(after.len());
            let errors = e.script_errors;
            for _ in 0..150 {
                e.step();
            }
            println!(
                "{name} at {x} {y}: {} objects, {other} lines differ after loading, {} errors",
                before.len() - 1,
                e.script_errors - errors
            );
            ok &= other == 0;
            for (a, b) in before.iter().zip(&after).filter(|(a, b)| a != b).take(4) {
                println!("    {a}\n    {b}");
            }
            ok &= e.script_errors == errors;
        }
    }
    e.front = None;
    println!("{total} stations");
    ok
}

/// Turns the last switch of the game and waits for the end.
fn ending(e: &mut Engine) -> bool {
    e.load_level("levels/level21.spe");
    e.reset_player(0);
    let objects = e.all_objects();
    let find = |name: &str| objects.iter().copied().find(|&o| &*e.type_names[e.objs[o].otype as usize] == name);
    let (Some(switch), Some(end), Some(focus)) = (find("SWITCH_ONCE"), find("END_GAME"), e.focus()) else {
        println!("the last level has no end");
        return false;
    };
    (e.objs[focus].x, e.objs[focus].y) = (e.objs[switch].x, e.objs[switch].y);
    for step in 0..300 {
        let press = Input { y: (20..24).contains(&step) as i32, ..Input::default() };
        e.players[0].set_input(&press);
        e.step();
        if step % 20 == 0 {
            let show = |o| (e.objs[o].x, e.objs[o].y, e.objs[o].aistate, e.objs[o].frame);
            println!("{step}: player {:?}, switch {:?}, end {:?} {}", show(focus), show(switch), show(end), e.objs[end].objs.len());
        }
        if e.wanted_end {
            println!("the game is over after {step} steps");
            return true;
        }
    }
    false
}

/// Tells where all objects of a type are.
fn find(e: &mut Engine, kind: &str) -> bool {
    let Some(kind) = e.type_names.iter().position(|n| n.eq_ignore_ascii_case(kind)) else {
        println!("there is no type {kind}");
        return false;
    };
    let mut names: Vec<String> =
        e.files.disc.names().into_iter().filter(|n| n.starts_with("levels/") && n.ends_with(".spe")).collect();
    names.sort();
    for name in names {
        e.load_level(&name);
        let places: Vec<String> = e
            .all_objects()
            .iter()
            .map(|&o| &e.objs[o])
            .filter(|o| o.otype as usize == kind)
            .map(|o| format!("{},{} ({})", o.x, o.y, o.aistate))
            .collect();
        if !places.is_empty() {
            println!("{name}: {}", places.join("  "));
        }
    }
    true
}

/// Lists the light of every level, and how large the pictures of each type are.
fn looks(e: &mut Engine) -> bool {
    let mut names: Vec<String> =
        e.files.disc.names().into_iter().filter(|n| n.starts_with("levels/level") && n.ends_with(".spe")).collect();
    names.sort();
    for name in names {
        e.load_level(&name);
        let mut kinds = [0; 10];
        for l in &e.lights {
            kinds[l.kind.min(9) as usize] += 1;
        }
        let ambient: std::collections::BTreeSet<i32> = e.level.areas.iter().map(|a| a.ambient).collect();
        let raised = e.level.fg.iter().filter(|&&t| t & crate::level::FG_RAISED != 0).count();
        let l = &e.level;
        println!(
            "{name} {}x{} ambient {} areas {ambient:?} lights {kinds:?} raised {raised} back {}/{} {}/{}",
            l.fg_w, l.fg_h, e.players[0].ambient, l.bg_xmul, l.bg_xdiv, l.bg_ymul, l.bg_ydiv
        );
    }
    for (i, t) in e.types.iter().enumerate() {
        let (mut w, mut h, mut n) = (0, 0, 0);
        for id in t.seq.iter().flatten().flat_map(|s| s.iter()) {
            let f = e.assets.figure(&e.files, *id);
            (w, h, n) = (w.max(f.forward.w), h.max(f.forward.h), n + 1);
        }
        print!("{} {w}x{h}x{n}, ", e.type_names[i]);
    }
    println!();
    true
}

/// Lists all types of objects and in how many levels and how often they appear.
fn types(e: &mut Engine) -> bool {
    let mut names: Vec<String> =
        e.files.disc.names().into_iter().filter(|n| n.starts_with("levels/level") && n.ends_with(".spe")).collect();
    names.sort();
    let mut seen = vec![(0, 0); e.types.len()];
    for name in names {
        e.load_level(&name);
        let mut here = vec![0; e.types.len()];
        for o in e.all_objects() {
            here[e.objs[o].otype as usize] += 1;
        }
        for (s, n) in seen.iter_mut().zip(here) {
            *s = (s.0 + (n > 0) as i32, s.1 + n);
        }
    }
    for (i, (levels, total)) in seen.iter().enumerate() {
        let t = &e.types[i];
        let funs: Vec<String> = t.funs.iter().flatten().map(|f| e.lisp.sym(*f).name.to_string()).collect();
        println!("{i} {} flags {:x} in {levels} levels, {total} times, {}", e.type_names[i], t.cflags, funs.join(" "));
    }
    true
}

pub fn run(args: &[String]) -> i32 {
    let folder = std::env::var("REDISABUSE_FOLDER").map(PathBuf::from);
    let folder = folder.unwrap_or_else(|_| std::env::temp_dir().join("redisabuse-check"));
    let Some(disc) = args.first() else {
        println!("--check <disc> [levels] [tour] [saves] [ending] [songs] [demo file...]");
        return 2;
    };
    let mut e = match start(disc, &folder) {
        Ok(e) => e,
        Err(why) => {
            println!("{why}");
            return 1;
        }
    };
    let mut ok = e.script_errors == 0;
    for a in &args[1..] {
        ok &= match a.as_str() {
            "levels" => levels(&mut e),
            "songs" => songs(&e),
            "tour" => tour(&mut e),
            "saves" => saves(&mut e),
            "ending" => ending(&mut e),
            "types" => types(&mut e),
            "looks" => looks(&mut e),
            _ if a.starts_with("difficulty=") => {
                e.set_difficulty(&a["difficulty=".len()..]);
                true
            }
            _ if a.starts_with("find=") => find(&mut e, &a["find=".len()..]),
            _ if a.starts_with("picture=") => picture(&mut e, &a["picture=".len()..]),
            _ if a.starts_with("sound=") => sound(&mut e, &a["sound=".len()..]),
            _ => replay(&mut e, Path::new(a)),
        };
    }
    println!("{}", if ok { "all fine" } else { "not all fine" });
    !ok as i32
}
