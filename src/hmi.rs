//! The original's songs: MIDI scores in a format of their own by Human Machine Interfaces.

/// How many ticks of a song pass in a second.
pub const TICKS: u32 = 120;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Note { key: u8, velocity: u8, length: u32 },
    Control { number: u8, value: u8 },
    Program(u8),
    /// From -1 to 1.
    Bend(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub tick: u32,
    pub channel: u8,
    pub what: What,
}

/// When a song reaches `loop_end`, it goes on from `loop_start`.
pub struct Song {
    pub events: Vec<Event>,
    pub loop_start: u32,
    pub loop_end: u32,
}

struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Bytes<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    /// A number in groups of seven bits. All but the last have the top bit set.
    fn variable(&mut self) -> Option<u32> {
        let mut n = 0u32;
        loop {
            let b = self.byte()?;
            n = n << 7 | (b & 127) as u32;
            if b < 128 {
                return Some(n);
            }
        }
    }
}

impl Song {
    pub fn parse(data: &[u8]) -> Option<Song> {
        if !data.starts_with(b"HMI-MIDISONG061595") {
            return None;
        }
        let int = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
        let mut song = Song { events: Vec::new(), loop_start: 0, loop_end: 0 };
        let (tracks, table) = (int(0xe4)?, int(0xe8)?);
        for track in 0..tracks {
            let start = int(table + 4 * track)?;
            song.read_track(Bytes { data, pos: start + int(start + 0x57)? })?;
        }
        if song.loop_end <= song.loop_start {
            return None;
        }
        song.events.sort_by_key(|e| e.tick);
        song.events.retain(|e| e.tick < song.loop_end);
        Some(song)
    }

    fn read_track(&mut self, mut b: Bytes) -> Option<()> {
        let (mut tick, mut status) = (0, 0);
        loop {
            tick += b.variable()?;
            let first = *b.data.get(b.pos)?;
            let second = *b.data.get(b.pos + 1)?;
            match (first, second) {
                // Every track has branch points, but only the first one starts and ends the loop.
                (0xfe, 0x10) => b.pos += *b.data.get(b.pos + 4)? as usize + 9,
                (0xfe, 0x14) => {
                    self.loop_start = tick;
                    b.pos += 4;
                }
                (0xfe, 0x15) => {
                    self.loop_end = tick;
                    b.pos += 8;
                }
                (0xfe, _) => return None,
                (0xff, 0x2f) => return Some(()),
                (0xff, _) => {
                    b.pos += 2;
                    let skip = b.variable()? as usize;
                    b.pos += skip;
                }
                _ => {
                    if first >= 0x80 {
                        status = first;
                        b.pos += 1;
                    }
                    let one = b.byte()?;
                    let what = match status >> 4 {
                        // A note carries its own length instead of a separate note off.
                        9 => What::Note { key: one & 127, velocity: b.byte()? & 127, length: b.variable()? },
                        11 => What::Control { number: one, value: b.byte()? },
                        12 => What::Program(one),
                        14 => What::Bend((((b.byte()? as i32) << 7 | one as i32) - 8192) as f32 / 8192.0),
                        13 => continue,
                        8 | 10 => {
                            b.byte()?;
                            continue;
                        }
                        _ => return None,
                    };
                    self.events.push(Event { tick, channel: status & 15, what });
                }
            }
        }
    }

    /// Where to start. Most songs are silent before their loop, so there is nothing to wait for.
    pub fn first_tick(&self) -> u32 {
        let lead_in = |e: &Event| e.tick < self.loop_start && matches!(e.what, What::Note { .. });
        if self.events.iter().any(lead_in) {
            0
        } else {
            self.loop_start
        }
    }
}
