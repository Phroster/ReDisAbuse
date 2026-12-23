//! ReDisAbuse: Abuse (1996) rebuilt in Rust.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ant;
mod assets;
mod audio;
mod canvas;
mod chars;
mod check;
mod classic;
mod compiled;
mod demo;
mod disc;
mod dls;
mod draw;
mod engine;
mod eval;
mod eye;
mod files;
mod game;
mod hmi;
mod hud;
mod image;
mod intersect;
mod items;
mod keys;
mod lettering;
mod level;
mod levelfile;
mod light;
mod lisp;
mod menu;
mod modern;
mod natives;
mod natives_table;
mod object;
mod objects;
mod particle;
mod player;
mod prompt;
mod scene;
mod settings;
mod shell;
mod spe;
mod stage;
mod synth;
mod title;
mod trig;
mod view;
mod window;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

use disc::Disc;
use engine::Engine;
use files::Files;
use settings::Settings;
use stage::Stage;
use window::{Frames, Input, Order};

/// What the player can ask for on the command line.
#[derive(Default)]
struct Options {
    /// Starts in this level, without the title.
    level: Option<String>,
    /// Puts the player somewhere else in that level, to try something out.
    at: Option<(i32, i32)>,
    disc: Option<PathBuf>,
    mute: bool,
}

/// Where the copy of the disc, the saved games and the settings are.
fn home() -> PathBuf {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if let Some(f) = folder("REDISABUSE_FOLDER") {
        return f;
    } else if cfg!(windows) {
        folder("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        folder("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        folder("XDG_DATA_HOME").or_else(|| folder("HOME").map(|h| h.join(".local/share")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("ReDisAbuse")
}

fn settings_file(home: &Path) -> PathBuf {
    home.join("settings.txt")
}

/// The whole game, on its own thread.
fn run_game(mut stage: Stage, home: &Path, options: Options) -> Result<(), String> {
    let installed = home.join("disc");
    let mut disc = match &options.disc {
        Some(path) => Disc::open(path),
        None => Disc::open(&installed),
    };
    // Without a disc there is no game.
    let first = options.disc.is_none() && !installed.exists();
    loop {
        let trouble = match disc {
            Ok(disc) => match Engine::new(Files::new(disc, home.to_path_buf()), false) {
                Ok(mut e) => {
                    let stage = game::run(&mut e, stage, options.level, options.at);
                    stage.settings.save(&settings_file(home));
                    return Ok(());
                }
                Err(why) => Some(why),
            },
            Err(why) => Some(why).filter(|_| !first),
        };
        let Some(next) = prompt::ask_for_disc(&mut stage, home, trouble) else { return Ok(()) };
        disc = Ok(next);
    }
}

/// What went wrong in the program, and where.
static MISTAKE: Mutex<String> = Mutex::new(String::new());

/// Remembers the first mistake for the window that tells the player.
fn watch_for_mistakes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(mut m) = MISTAKE.lock() {
            if m.is_empty() {
                *m = info.to_string();
            }
        }
        usual(info);
    }));
}

fn start(options: Options) -> Result<(), String> {
    watch_for_mistakes();
    let home = home();
    let settings = Settings::load(&settings_file(&home));
    let (events, proxy) = window::event_loop()?;
    let frames = Arc::new(Frames::new());
    let (inputs, taken): (_, Receiver<Input>) = channel();
    let (tube, fullscreen, narrow) = (settings.tube, settings.fullscreen, settings.narrow);
    let gamma = menu::gamma(settings.gray);
    let view = if narrow { stage::NARROW } else { stage::WIDE };
    let game = {
        let frames = frames.clone();
        // The scripts call each other deeply.
        std::thread::Builder::new().name("game".to_string()).stack_size(32 << 20).spawn(move || {
            let window = proxy.clone();
            let mut stage = Stage::new(frames, Box::new(move |o| drop(window.send_event(o))), taken, settings);
            stage.mute = options.mute;
            stage.tell(Order::Tube(tube));
            stage.tell(Order::Gamma(gamma));
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_game(stage, &home, options)));
            let _ = proxy.send_event(Order::Quit);
            result.unwrap_or_else(|_| {
                let place = MISTAKE.lock().map(|m| m.clone()).unwrap_or_default();
                Err(format!("The game has stopped because of a mistake in it.\n\n{place}"))
            })
        })
    };
    let game = game.map_err(|e| e.to_string())?;
    window::run(events, frames, inputs, (view.0 * stage::SCALE, view.1 * stage::SCALE), fullscreen)?;
    game.join().unwrap_or_else(|_| Err("The game has stopped".to_string()))
}

/// Drawing spreads over a few threads. More of them than this only get in each other's way.
const THREADS: usize = 8;

fn main() {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    // If this fails, drawing uses as many as it likes.
    let _ = rayon::ThreadPoolBuilder::new().num_threads(cores.clamp(1, THREADS)).build_global();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--check") {
        std::process::exit(check::run(&args[1..]));
    }
    let mut options = Options::default();
    for a in &args {
        if a == "--mute" {
            options.mute = true;
        } else if let Some(level) = a.strip_prefix("--level=") {
            options.level = Some(format!("levels/level{level:0>2}.spe"));
        } else if let Some(at) = a.strip_prefix("--at=") {
            options.at = at.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        } else {
            options.disc = Some(PathBuf::from(a));
        }
    }
    if let Err(why) = start(options) {
        eprintln!("{why}");
        rfd::MessageDialog::new()
            .set_title(window::TITLE)
            .set_description(why)
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1);
    }
}
