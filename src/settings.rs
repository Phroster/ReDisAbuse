//! What the player has chosen, kept in a small text file between two visits.

use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// From 0 to 127, like the original's.
    pub music_volume: i32,
    pub sfx_volume: i32,
    /// Looks like the monitor of the time.
    pub tube: bool,
    pub fullscreen: bool,
    /// The 256 colours of 1996 instead of the new light.
    pub classic: bool,
    /// As wide as the monitor of the time.
    pub narrow: bool,
    pub difficulty: String,
    /// The darkest of 32 grays that the player can see. 4 changes nothing.
    pub gray: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            music_volume: 127,
            sfx_volume: 127,
            tube: true,
            fullscreen: true,
            classic: false,
            narrow: false,
            // As the original's scripts have it.
            difficulty: "hard".to_string(),
            gray: 4,
        }
    }
}

pub const DIFFICULTIES: [&str; 4] = ["easy", "medium", "hard", "extreme"];

impl Settings {
    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            let on = value == "on";
            let volume = value.parse::<i32>().ok().filter(|v| (0..=127).contains(v));
            match name {
                "music" => s.music_volume = volume.unwrap_or(s.music_volume),
                "effects" => s.sfx_volume = volume.unwrap_or(s.sfx_volume),
                "tube" => s.tube = on,
                "fullscreen" => s.fullscreen = on,
                "classic" => s.classic = on,
                "narrow" => s.narrow = on,
                "gray" => s.gray = volume.filter(|v| (1..32).contains(v)).unwrap_or(s.gray),
                "difficulty" if DIFFICULTIES.contains(&value) => s.difficulty = value.to_string(),
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        format!(
            "music = {}\neffects = {}\ntube = {}\nfullscreen = {}\nclassic = {}\nnarrow = {}\ngray = {}\ndifficulty = {}\n",
            self.music_volume,
            self.sfx_volume,
            on(self.tube),
            on(self.fullscreen),
            on(self.classic),
            on(self.narrow),
            self.gray,
            self.difficulty
        )
    }

    pub fn load(file: &Path) -> Settings {
        fs::read_to_string(file).map(|t| Settings::parse(&t)).unwrap_or_default()
    }

    /// Without this file the game starts with its usual settings, so a failure can pass.
    pub fn save(&self, file: &Path) {
        if let Some(folder) = file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(file, self.text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were() {
        let s = Settings {
            music_volume: 12,
            sfx_volume: 0,
            tube: false,
            fullscreen: false,
            classic: true,
            narrow: true,
            difficulty: "extreme".to_string(),
            gray: 9,
        };
        assert_eq!(Settings::parse(&s.text()), s);
    }

    #[test]
    fn nonsense_leaves_the_usual_settings() {
        assert_eq!(Settings::parse("music = 900\n\n==\ndifficulty = silly\nwhat"), Settings::default());
    }
}
