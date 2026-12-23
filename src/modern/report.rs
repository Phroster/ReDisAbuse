//! What the player has done in a level, shown at its end. Follows `LevelReport.cs` of Disabuse, but
//! without its sounds, which the original does not have.

use super::paint::mix;
use super::text;
use super::things::{self, Kind, Role};
use crate::canvas::Canvas;
use crate::engine::Engine;

/// Times in ticks: before the first row, from one row to the next, for counting, and at the end.
const INTRO: i64 = 36;
const INTERVAL: i64 = 80;
const COUNTING: i64 = 60;
const HOLD: i64 = 165;

const W: i32 = 480;
const H: i32 = 332;
const GREEN: u32 = 0xb9ff75;
const WHITE: u32 = 0xe1f1e9;
const AMBER: u32 = 0xffba57;
const OFF: u32 = 0x537070;
const LINE: u32 = 0x233436;

struct Row {
    label: &'static str,
    count: i32,
    /// Time has no total.
    total: Option<i32>,
}

pub struct Report {
    heading: String,
    rows: [Row; 4],
}

fn is_enemy(kind: Kind, role: Role) -> bool {
    matches!(role, Role::Walker | Role::Flyer | Role::Fixture) && (kind == Kind::Ant || kind.is_machine())
}

/// How many ants still come out of a crack in the wall.
fn still_hidden(frame: i32, more: i32) -> i32 {
    if frame >= 4 { 0 } else { more.max(1) }
}

/// Hidden walls are made of several pieces. Those that touch each other are one secret. Returns for
/// each piece the number of its group, and how many groups there are.
fn groups(places: &[(i32, i32)]) -> (Vec<usize>, usize) {
    let mut group = vec![usize::MAX; places.len()];
    let mut total = 0;
    for first in 0..places.len() {
        if group[first] != usize::MAX {
            continue;
        }
        let mut open = vec![first];
        while let Some(i) = open.pop() {
            group[i] = total;
            for j in 0..places.len() {
                let (dx, dy) = (places[i].0 - places[j].0, places[i].1 - places[j].1);
                if group[j] == usize::MAX && dx.abs() <= 60 && dy.abs() <= 45 {
                    open.push(j);
                }
            }
        }
        total += 1;
    }
    (group, total)
}

impl Report {
    /// Compares the level with how it was at its start. This also works in a saved game.
    pub fn new(e: &Engine) -> Option<Report> {
        let name = e.level.start.clone();
        let (pieces, first_tick) = e.level_contents(&name)?;
        let kinds: Vec<_> = e.type_names.iter().map(|n| things::look_up(n, 0)).collect();
        let more = |id| {
            let o = &e.objs[id];
            still_hidden(o.frame as i32, e.lvar(id, 0))
        };
        let is_hidden_ant = |name: &str| name == "HIDDEN_ANT";

        // What is still there.
        let (mut alive, mut pickups, mut walls) = (0, Vec::new(), Vec::new());
        for id in e.all_objects() {
            let o = &e.objs[id];
            let thing = kinds[o.otype as usize];
            let name = &*e.type_names[o.otype as usize];
            if is_enemy(thing.kind, thing.role) && o.hp > 0 || is_hidden_ant(name) {
                alive += 1;
            }
            match (thing.kind, thing.role) {
                (Kind::Crack, _) => alive += more(id),
                (_, Role::Pickup) => pickups.push((name.to_string(), o.x, o.y)),
                (_, Role::HiddenWall) if !is_hidden_ant(name) => walls.push((o.x, o.y)),
                _ => {}
            }
        }

        // What there was.
        let (mut enemies, mut items, mut found) = (0, 0, 0);
        let mut secrets = Vec::new();
        for p in &pieces {
            let thing = things::look_up(&p.kind, 0);
            if is_enemy(thing.kind, thing.role) || is_hidden_ant(&p.kind) {
                enemies += 1;
            }
            match (thing.kind, thing.role) {
                (Kind::Crack, _) => enemies += still_hidden(p.frame, p.more),
                (_, Role::Pickup) => {
                    items += 1;
                    // It may have fallen since.
                    let rest = pickups.iter().any(|(k, x, y)| *k == p.kind && (x - p.x).abs() < 3 && *y > p.y - 3);
                    found += !rest as i32;
                }
                (_, Role::HiddenWall) if !is_hidden_ant(&p.kind) => secrets.push((p.x, p.y)),
                _ => {}
            }
        }
        let (group, total) = groups(&secrets);
        let mut open = vec![false; total];
        for (place, g) in secrets.iter().zip(group) {
            open[g] |= !walls.contains(place);
        }

        let digits: String = name.chars().filter(char::is_ascii_digit).collect();
        let row = |label, count: i32, total: i32| Row { label, count: count.clamp(0, total), total: Some(total) };
        let seconds = (e.level.tick.saturating_sub(first_tick) / 15).min(99 * 60 + 59) as i32;
        Some(Report {
            heading: format!("LEVEL {digits} / ABUSE"),
            rows: [
                row("KILLS", enemies - alive, enemies),
                row("ITEMS", found, items),
                row("SECRETS", open.iter().filter(|o| **o).count() as i32, total as i32),
                Row { label: "TIME", count: seconds, total: None },
            ],
        })
    }

    /// All of it in one line.
    pub fn summary(&self) -> String {
        let row = |r: &Row| format!("{} {}/{}", r.label, r.count, r.total.unwrap_or(0));
        format!("{}: {}", self.heading, self.rows.iter().map(row).collect::<Vec<_>>().join(", "))
    }

    /// When a row starts to count.
    fn start(&self, row: usize) -> i64 {
        INTRO + INTERVAL * self.rows[..row].iter().filter(|r| r.total != Some(0)).count() as i64
    }

    /// When everything has been counted.
    pub fn counted(&self) -> i64 {
        self.start(self.rows.len() - 1) + COUNTING
    }

    pub fn end(&self) -> i64 {
        self.counted() + HOLD
    }

    /// Draws it over the last picture of the level.
    pub fn draw(&self, on: &mut Canvas, level: &Canvas, age: i64) {
        let t = (age as f32 / 26.0).clamp(0.0, 1.0);
        let fade = (255.0 * t * t * (3.0 - 2.0 * t)) as i32;
        for (p, b) in on.pixels.iter_mut().zip(&level.pixels) {
            *p = mix(*b, 0x030914, 136);
        }
        let (x, y) = ((on.w - W) / 2, (on.h - H) / 2 + (255 - fade) / 9);
        self.panel(on, x, y);
        for i in 0..self.rows.len() {
            self.row(on, x + 28, y + 108 + i as i32 * 53, i, age);
        }
        if fade < 255 {
            for (p, b) in on.pixels.iter_mut().zip(&level.pixels) {
                *p = mix(*b, *p, fade);
            }
        }
    }

    /// Steel with cut corners, a display in it and warning stripes.
    fn panel(&self, on: &mut Canvas, x: i32, y: i32) {
        for row in 0..H {
            let edge = row.min(H - 1 - row);
            let cut = (15 - edge).max(0);
            let w = W - cut * 2;
            on.rect(x + cut, y + row + 5, w, 1, 0x020507);
            on.rect(x + cut, y + row, w, 1, if row < 2 { 0x92a8aa } else { 0x425257 });
            if edge < 2 {
                continue;
            }
            on.rect(x + cut + 2, y + row, w - 4, 1, mix(0x253439, 0x0f191e, row * 255 / H));
            if (93..H - 11).contains(&row) {
                on.rect(x + 12, y + row, W - 24, 1, if row % 2 == 0 { 0x091416 } else { 0x0b171a });
            }
        }
        on.rect(x + 12, y + 91, W - 24, 2, 0x03090c);
        on.rect(x + 12, y + H - 11, W - 24, 1, 0x425557);
        on.letters(x + 29, y + 21, &self.heading, 2, 0x95b6b6, 255);
        on.letters(x + 28, y + 49, "LEVEL CLEAR", 6, 0x030708, 255);
        on.letters(x + 28, y + 46, "LEVEL CLEAR", 6, WHITE, 255);
        for i in 0..5 {
            on.streak(x + 380 + i * 14, y + 68, x + 391 + i * 14, y + 46, AMBER, 7);
        }
        for i in 0..3 {
            let lamp = x + 422 + 11 * i;
            on.rect(lamp, y + 22, 7, 5, GREEN);
            on.glow(lamp + 3, y + 24, 13, 10, GREEN, 63.0);
        }
    }

    fn row(&self, on: &mut Canvas, x: i32, y: i32, i: usize, age: i64) {
        let row = &self.rows[i];
        let age = age - self.start(i);
        let waits = age < 0;
        let count = (row.count as i64 * age.clamp(0, COUNTING) / COUNTING) as i32;
        let color = if row.total.is_none() { AMBER } else { GREEN };
        let lit = if waits { 0x3b504c } else { color };
        on.letters(x, y + 5, row.label, 3, if waits { OFF } else { 0xaac1bc }, 255);
        let Some(total) = row.total else {
            let time = format!("{:02}:{:02}", count / 60, count % 60);
            on.letters(x + 430 - text::width(&time, 6), y, &time, 6, lit, 255);
            Self::shine(on, x, y, age, color);
            return;
        };
        on.rect(x, y + 39, W - 56, 1, LINE);
        if total == 0 {
            on.letters(x + 360, y + 3, "N/A", 4, if waits { OFF } else { 0x99b3ae }, 255);
            return;
        }
        for i in 0..26 {
            let fill = (26 * count - i * total).clamp(0, total);
            on.rect(x + 126 + i * 6, y + 6, 4, 13, mix(0x203431, 0x76ce63, fill * 255 / total));
        }
        // Three digits do not fit between the others, so they are smaller.
        let (many, size) = (format!("{count:02}"), if count > 99 { 4 } else { 5 });
        on.letters(x + 355 - text::width(&many, size), y + 1, &many, size, lit, 255);
        on.letters(x + 362, y + 6, "/", 3, OFF, 255);
        let size = if total > 99 { 3 } else { 4 };
        on.letters(x + 386, y + 3, &format!("{total:02}"), size, 0x99b3ae, 255);
        Self::shine(on, x, y, age, color);
    }

    fn shine(on: &mut Canvas, x: i32, y: i32, age: i64, color: u32) {
        if age >= 0 {
            let flash = (COUNTING + 14 - age).clamp(0, 14);
            let strength = if age < COUNTING { 36 } else { 22 + flash * 5 };
            on.glow(x + 326, y + 14, 66, 28, color, strength as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_that_touch_are_one_secret() {
        let (group, total) = groups(&[(0, 0), (500, 0), (60, 30), (120, 45), (500, 100)]);
        assert_eq!(total, 3);
        assert_eq!(group, [0, 1, 0, 0, 2]);
    }
}
