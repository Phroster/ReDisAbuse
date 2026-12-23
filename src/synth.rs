//! Plays the original's songs. The game sent them to a General MIDI device such as a Roland Sound
//! Canvas. Here they play as they go along on the Roland set that comes with Windows.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use crate::dls::{Bank, Region, Tuning, Wave};
use crate::hmi::{Song, What, TICKS};

pub const RATE: u32 = 48000;
/// How many samples a tick of a song lasts.
pub const TICK: usize = (RATE / TICKS) as usize;
/// The sound of a note changes in steps of this many samples, in a straight line from one to the next.
const STEP: usize = 16;
const STEPS: usize = TICK / STEP;
/// How long a note that is cut off takes to fade.
const CUT_FADE: u32 = RATE / 100;
/// A pedal does not hold a note for longer.
const LONGEST_PEDAL: u32 = 20 * TICKS;

/// What a controller is set to. Changes take a tick, to avoid clicks.
#[derive(Clone, Copy)]
struct Glide {
    from: f32,
    to: f32,
}

impl Glide {
    fn new(v: f32) -> Glide {
        Glide { from: v, to: v }
    }

    /// The value after a part of this tick, from 0 to 1.
    fn at(&self, part: f32) -> f32 {
        self.from + (self.to - self.from) * part
    }
}

struct Channel {
    program: u8,
    bank: u8,
    bend_range: f32,
    parameter: Option<u16>,
    bend: Glide,
    modulation: Glide,
    volume: Glide,
    pan: Glide,
    expression: Glide,
    sustain: Glide,
    reverb: Glide,
}

impl Channel {
    fn new() -> Channel {
        Channel {
            program: 0,
            bank: 0,
            bend_range: 2.0,
            parameter: None,
            bend: Glide::new(0.0),
            modulation: Glide::new(0.0),
            volume: Glide::new(100.0),
            pan: Glide::new(64.0),
            expression: Glide::new(127.0),
            sustain: Glide::new(0.0),
            reverb: Glide::new(40.0),
        }
    }

    fn glides(&mut self) -> [&mut Glide; 7] {
        [
            &mut self.bend,
            &mut self.modulation,
            &mut self.volume,
            &mut self.pan,
            &mut self.expression,
            &mut self.sustain,
            &mut self.reverb,
        ]
    }

    fn control(&mut self, number: u8, value: u8) {
        let v = value as f32;
        match number {
            1 => self.modulation.to = v,
            7 => self.volume.to = v,
            10 => self.pan.to = v,
            11 => self.expression.to = v,
            64 => self.sustain.to = v,
            91 => self.reverb.to = v,
            // Registered parameter 0 is the range of the pitch wheel. Others belong to certain devices.
            98 | 99 => self.parameter = None,
            101 => self.parameter = Some((value as u16) << 7),
            100 => self.parameter = self.parameter.map(|p| p & !127 | value as u16),
            6 if self.parameter == Some(0) => self.bend_range = v,
            _ => {}
        }
    }
}

/// Times are in seconds.
struct Envelope {
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}

impl Envelope {
    /// `held` is when the key came up, if it did.
    fn linear(&self, t: f32, held: Option<f32>) -> f32 {
        let up = held.unwrap_or(f32::MAX);
        let value = self.while_down(t.min(up));
        if t <= up {
            value
        } else {
            (value - (t - up) / self.release).max(0.0)
        }
    }

    /// Volume rises in a straight line, then falls by the same number of decibels every second.
    fn amplitude(&self, t: f32, held: Option<f32>) -> f32 {
        let up = held.unwrap_or(f32::MAX);
        let down = t.min(up);
        let value = self.while_down(down);
        let value = if down < self.attack { value } else { decibels(96.0 * (value - 1.0)) };
        if t <= up {
            value
        } else {
            value * decibels(-96.0 * (t - up) / self.release)
        }
    }

    fn while_down(&self, t: f32) -> f32 {
        if t < self.attack {
            t / self.attack
        } else if self.decay > 0.0 {
            self.sustain.max(1.0 - (t - self.attack) / self.decay)
        } else {
            self.sustain
        }
    }
}

fn decibels(value: f32) -> f32 {
    10f32.powf(value / 20.0)
}

struct Voice {
    channel: usize,
    key: u8,
    region: Rc<Region>,
    wave: Rc<Wave>,
    tuning: Tuning,
    /// In samples.
    age: u32,
    /// The tick in which the key comes up. The pedal may hold the note for longer.
    key_up: u32,
    held: Option<f32>,
    /// The age at which another note took this one's place.
    cut: Option<u32>,
    phase: f64,
    volume: Envelope,
    pitch: Envelope,
    gain: f32,
    send: f32,
    cents: f32,
    sweep: f32,
    vibrato: f32,
    /// How much vibrato the modulation wheel adds.
    wheel: f32,
    vibrato_speed: f32,
    vibrato_delay: f32,
    pan: f32,
    levels: (f32, f32),
}

impl Voice {
    fn new(channel: usize, c: &Channel, region: Rc<Region>, wave: Rc<Wave>, note: (u8, u8), key_up: u32) -> Voice {
        let (key, velocity) = note;
        let (hard, high) = (velocity as f32 / 127.0, key as f32 / 127.0);
        let tuning = region.tuning.or(wave.tuning).unwrap_or(Tuning { key: 60, ..Default::default() });
        let shape = region.shape.clone().unwrap_or_default();
        let value = |source, control, target, or: f32| shape.value(source, control, target).unwrap_or(or);
        let envelope = |attack, decay, sustain, release: f32| Envelope { attack, decay, sustain, release: release.max(0.006) };
        let mut v = Voice {
            channel,
            key,
            tuning,
            age: 0,
            key_up,
            held: None,
            cut: None,
            phase: 0.0,
            volume: envelope(
                shape.seconds(0x206, 2, hard),
                shape.seconds(0x207, 3, high),
                value(0, 0, 0x20a, 1000.0) / 1000.0,
                shape.seconds(0x209, 0, 0.0),
            ),
            pitch: envelope(
                shape.seconds(0x30a, 0, 0.0),
                shape.seconds(0x30b, 0, 0.0),
                value(0, 0, 0x30e, 0.0) / 1000.0,
                shape.seconds(0x30d, 0, 0.0),
            ),
            gain: hard * hard * decibels(tuning.decibels),
            send: c.reverb.from / 127.0,
            cents: ((key as i32 - tuning.key) * 100 + tuning.cents) as f32,
            sweep: value(5, 0, 3, 0.0),
            vibrato: value(1, 0, 3, 0.0),
            wheel: value(1, 0x81, 3, 0.0),
            vibrato_speed: 440.0 * ((value(0, 0, 0x104, -851.3) - 6900.0) / 1200.0).exp2(),
            vibrato_delay: shape.seconds(0x105, 0, 0.0),
            pan: value(0, 0, 4, 0.0) / 1000.0,
            levels: (0.0, 0.0),
            region,
            wave,
        };
        v.levels = v.levels_at(c, 0.0, 0.0);
        v
    }

    fn levels_at(&self, c: &Channel, t: f32, part: f32) -> (f32, f32) {
        let loud = c.volume.at(part) / 127.0 * c.expression.at(part) / 127.0;
        let level = self.gain * self.volume.amplitude(t, self.held) * loud * loud;
        let side = (c.pan.at(part) / 127.0 + self.pan).clamp(0.0, 1.0) * FRAC_PI_2;
        (level * side.cos(), level * side.sin())
    }

    fn cents_at(&self, c: &Channel, t: f32, part: f32) -> f32 {
        let mut cents = self.cents + 100.0 * c.bend.at(part) + self.sweep * self.pitch.linear(t, self.held);
        let depth = self.vibrato + self.wheel * c.modulation.at(part) / 127.0;
        if depth != 0.0 && t > self.vibrato_delay {
            cents += depth * (TAU * (self.vibrato_speed * (t - self.vibrato_delay)).fract()).sin();
        }
        cents
    }

    /// The recording between two of its samples, on a smooth curve through its neighbours.
    fn sample(&self) -> f32 {
        let pcm = &self.wave.samples;
        let i = self.phase as usize;
        let f = (self.phase - i as f64) as f32;
        let (p1, p0) = (pcm.get(i).copied().unwrap_or(0.0), pcm.get(i.saturating_sub(1)).copied().unwrap_or(0.0));
        let (start, length) = (self.tuning.loop_start, self.tuning.loop_length);
        let after = |mut i: usize| {
            if length > 0 && i >= start + length {
                i = start + (i - start) % length;
            }
            pcm.get(i).copied().unwrap_or(0.0)
        };
        let (p2, p3) = (after(i + 1), after(i + 2));
        p1 + 0.5 * f * (p2 - p0 + f * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + f * (3.0 * (p1 - p2) + p3 - p0)))
    }

    /// Adds one tick of the note. Returns whether there is more to come.
    fn play(&mut self, c: &Channel, dry: &mut [[f32; 2]; TICK], wet: &mut [[f32; 2]; TICK]) -> bool {
        let (start, length) = (self.tuning.loop_start, self.tuning.loop_length);
        for step in 0..STEPS {
            let t = self.age as f32 / RATE as f32;
            if self.held.is_some_and(|up| t > up + self.volume.release * 0.75) {
                return false;
            }
            let part = step as f32 / STEPS as f32;
            let speed = (self.cents_at(c, t, part) as f64 / 1200.0).exp2() * self.wave.rate as f64 / RATE as f64;
            let next = self.levels_at(c, t + STEP as f32 / RATE as f32, part + 1.0 / STEPS as f32);
            let (mut left, mut right) = self.levels;
            let (more_left, more_right) = ((next.0 - left) / STEP as f32, (next.1 - right) / STEP as f32);
            for i in step * STEP..(step + 1) * STEP {
                if length > 0 {
                    while self.phase >= (start + length) as f64 {
                        self.phase -= length as f64;
                    }
                } else if self.phase >= self.wave.samples.len() as f64 {
                    return false;
                }
                let mut s = self.sample();
                if let Some(cut) = self.cut {
                    if self.age >= cut + CUT_FADE {
                        return false;
                    }
                    s *= 1.0 - (self.age - cut) as f32 / CUT_FADE as f32;
                }
                let (l, r) = (s * left, s * right);
                dry[i][0] += l;
                dry[i][1] += r;
                wet[i][0] += l * self.send;
                wet[i][1] += r * self.send;
                left += more_left;
                right += more_right;
                self.phase += speed;
                self.age += 1;
            }
            self.levels = next;
        }
        // A note that has died away while its key is still down.
        let t = self.age as f32 / RATE as f32;
        t < self.volume.attack || self.volume.amplitude(t, self.held) > 2e-5
    }
}

/// Where the player is in a song, which goes on forever.
struct Reader {
    next: usize,
    /// What to add to the tick of an event, after some loops.
    offset: u32,
}

impl Reader {
    /// The next event up to a tick.
    fn read(&mut self, song: &Song, tick: u32) -> Option<What2> {
        loop {
            match song.events.get(self.next) {
                Some(e) => {
                    if e.tick + self.offset > tick {
                        return None;
                    }
                    self.next += 1;
                    return Some((e.channel as usize, e.what));
                }
                None => {
                    if song.loop_end + self.offset > tick {
                        return None;
                    }
                    self.offset += song.loop_end - song.loop_start;
                    self.next = song.events.partition_point(|e| e.tick < song.loop_start);
                    if self.next == song.events.len() {
                        return None;
                    }
                }
            }
        }
    }
}

type What2 = (usize, What);

pub struct Synth {
    bank: Bank,
    song: Song,
    /// Reads the controllers of the tick after this one, so that they arrive in time.
    controls: Reader,
    notes: Reader,
    tick: u32,
    channels: Vec<Channel>,
    voices: Vec<Voice>,
    hall: Hall,
}

impl Synth {
    pub fn new(bank: Bank, song: Song) -> Synth {
        let mut s = Synth {
            bank,
            tick: song.first_tick(),
            song,
            controls: Reader { next: 0, offset: 0 },
            notes: Reader { next: 0, offset: 0 },
            channels: Vec::new(),
            voices: Vec::new(),
            hall: Hall::new(),
        };
        s.restart();
        s
    }

    /// Plays another song with the same instruments.
    pub fn change_song(&mut self, song: Song) {
        self.song = song;
        self.voices.clear();
        self.restart();
    }

    fn restart(&mut self) {
        self.tick = self.song.first_tick();
        self.channels = (0..16).map(|_| Channel::new()).collect();
        self.controls = Reader { next: 0, offset: 0 };
        self.notes = Reader { next: 0, offset: 0 };
        self.read_controls(self.tick);
    }

    fn read_controls(&mut self, tick: u32) {
        while let Some((channel, what)) = self.controls.read(&self.song, tick) {
            let c = &mut self.channels[channel];
            match what {
                What::Control { number, value } => c.control(number, value),
                What::Bend(bend) => c.bend.to = bend * c.bend_range,
                _ => {}
            }
        }
    }

    /// Writes the next tick of the song.
    pub fn play(&mut self, out: &mut [[f32; 2]; TICK]) {
        for c in &mut self.channels {
            for g in c.glides() {
                g.from = g.to;
            }
        }
        while let Some((channel, what)) = self.notes.read(&self.song, self.tick) {
            match what {
                What::Program(p) => self.channels[channel].program = p,
                What::Control { number: 0, value } => self.channels[channel].bank = value,
                What::Note { key, velocity, length } if velocity > 0 => self.start(channel, key, velocity, length),
                _ => {}
            }
        }
        self.read_controls(self.tick + 1);

        let seconds = 1.0 / RATE as f32;
        for v in &mut self.voices {
            let pedal = self.channels[v.channel].sustain.from >= 64.0 && self.tick < v.key_up + LONGEST_PEDAL;
            if v.held.is_none() && self.tick >= v.key_up && !pedal {
                v.held = Some(v.age as f32 * seconds);
            }
        }
        *out = [[0.0; 2]; TICK];
        let mut wet = [[0.0; 2]; TICK];
        let channels = &self.channels;
        self.voices.retain_mut(|v| v.play(&channels[v.channel], out, &mut wet));
        self.hall.add(&wet, out);
        self.tick += 1;
    }

    fn start(&mut self, channel: usize, key: u8, velocity: u8, length: u32) {
        let c = &self.channels[channel];
        let Some(region) = self.bank.find(channel as u8, c.bank, c.program, key, velocity) else { return };
        let Some(wave) = self.bank.wave(region.wave) else { return };
        // A repeated key or a closing hi-hat cuts off the note it replaces.
        for v in &mut self.voices {
            let same = v.key == key && !region.overlaps || v.region.group == region.group && region.group > 0;
            if v.channel == channel && same && v.age > 0 && v.cut.is_none() {
                v.cut = Some(v.age);
            }
        }
        let v = Voice::new(channel, c, region, wave, (key, velocity), self.tick + length.max(1));
        if v.tuning.loop_start + v.tuning.loop_length <= v.wave.samples.len() {
            self.voices.push(v);
        }
    }
}

/// How many samples the hall works on at a time.
const PART: usize = 512;

/// A soft hall from decaying noise, standing in for the Sound Canvas's own.
struct Hall {
    fourier: Fourier,
    /// The echo of each side, in parts. Each part follows the one before by `PART` samples.
    echo: [Vec<Spectrum>; 2],
    /// What went in lately, with the newest at `newest`.
    past: [Vec<Spectrum>; 2],
    newest: usize,
    input: Vec<[f32; 2]>,
    last_input: Vec<[f32; 2]>,
    output: Vec<[f32; 2]>,
    taken: usize,
}

/// The lower half of the frequencies of something real, which is all there is to know about it.
#[derive(Clone)]
struct Spectrum {
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Spectrum {
    fn new() -> Spectrum {
        Spectrum { re: vec![0.0; PART + 1], im: vec![0.0; PART + 1] }
    }

    fn add_product(&mut self, a: &Spectrum, b: &Spectrum) {
        let sum = self.re.iter_mut().zip(self.im.iter_mut());
        let a = a.re.iter().zip(&a.im);
        let b = b.re.iter().zip(&b.im);
        for (((re, im), (ar, ai)), (br, bi)) in sum.zip(a).zip(b) {
            *re += ar * br - ai * bi;
            *im += ar * bi + ai * br;
        }
    }
}

impl Hall {
    fn new() -> Hall {
        let fourier = Fourier::new(2 * PART);
        let length = RATE as usize * 9 / 5;
        // The first echo comes after 20 ms. Working in parts already takes some of that.
        let delay = RATE as usize / 50 - PART;
        let mut seed = 1996u32;
        let mut sides = [vec![0.0f32; delay + length], vec![0.0f32; delay + length]];
        for side in &mut sides {
            let (mut low, mut rumble) = (0.0, 0.0);
            let soften = 1.0 - (-TAU * 3500.0 / RATE as f32).exp();
            let slow = 1.0 - (-TAU * 150.0 / RATE as f32).exp();
            for (i, out) in side[delay..].iter_mut().enumerate() {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                low += (noise - low) * soften;
                rumble += (low - rumble) * slow;
                *out = (low - rumble) * (-6.9 * i as f32 / length as f32).exp();
            }
            let power: f32 = side.iter().map(|s| s * s).sum();
            let level = 0.335 / power.sqrt();
            side.iter_mut().for_each(|s| *s *= level);
        }
        let parts = sides[0].len().div_ceil(PART);
        let mut echo = [vec![], vec![]];
        for i in 0..parts {
            let part = |side: &[f32], n: usize| side.get(i * PART + n).copied().unwrap_or(0.0);
            let both: Vec<[f32; 2]> = (0..PART).map(|n| [part(&sides[0], n), part(&sides[1], n)]).collect();
            let [l, r] = fourier.forward(&both, &[]);
            echo[0].push(l);
            echo[1].push(r);
        }
        Hall {
            fourier,
            echo,
            past: [vec![Spectrum::new(); parts], vec![Spectrum::new(); parts]],
            newest: 0,
            input: Vec::with_capacity(PART),
            last_input: vec![[0.0; 2]; PART],
            output: vec![[0.0; 2]; PART],
            taken: 0,
        }
    }

    fn add(&mut self, wet: &[[f32; 2]], out: &mut [[f32; 2]]) {
        for (w, o) in wet.iter().zip(out) {
            self.input.push(*w);
            let echo = self.output[self.taken];
            o[0] += echo[0];
            o[1] += echo[1];
            self.taken += 1;
            if self.input.len() == PART {
                self.work();
                self.taken = 0;
            }
        }
    }

    fn work(&mut self) {
        let parts = self.echo[0].len();
        self.newest = (self.newest + parts - 1) % parts;
        let [l, r] = self.fourier.forward(&self.last_input, &self.input);
        self.past[0][self.newest] = l;
        self.past[1][self.newest] = r;
        let mut sums = [Spectrum::new(), Spectrum::new()];
        for (side, sum) in sums.iter_mut().enumerate() {
            for i in 0..parts {
                sum.add_product(&self.past[side][(self.newest + i) % parts], &self.echo[side][i]);
            }
        }
        // The first half of the result mixes with what wrapped around. The second half is right.
        self.output = self.fourier.backward(&sums);
        std::mem::swap(&mut self.last_input, &mut self.input);
        self.input.clear();
    }
}

/// Fast Fourier transforms of two real signals at a time.
struct Fourier {
    size: usize,
    turns: Vec<(f32, f32)>,
}

impl Fourier {
    fn new(size: usize) -> Fourier {
        let turn = |i| -std::f64::consts::TAU * i as f64 / size as f64;
        Fourier { size, turns: (0..size / 2).map(|i| (turn(i).cos() as f32, turn(i).sin() as f32)).collect() }
    }

    fn transform(&self, data: &mut [(f32, f32)]) {
        let size = self.size;
        let mut j = 0;
        for i in 1..size {
            let mut bit = size >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            if i < j {
                data.swap(i, j);
            }
        }
        let mut half = 1;
        while half < size {
            for start in (0..size).step_by(2 * half) {
                for i in 0..half {
                    let t = self.turns[i * (size / (2 * half))];
                    let (a, b) = (data[start + i], data[start + i + half]);
                    let b = (b.0 * t.0 - b.1 * t.1, b.0 * t.1 + b.1 * t.0);
                    data[start + i] = (a.0 + b.0, a.1 + b.1);
                    data[start + i + half] = (a.0 - b.0, a.1 - b.1);
                }
            }
            half *= 2;
        }
    }

    /// The spectra of the left and the right side of `a` followed by `b`, and zeros up to the full size.
    fn forward(&self, a: &[[f32; 2]], b: &[[f32; 2]]) -> [Spectrum; 2] {
        let mut data: Vec<(f32, f32)> = a.iter().chain(b).map(|s| (s[0], s[1])).collect();
        data.resize(self.size, (0.0, 0.0));
        self.transform(&mut data);
        let mut sides = [Spectrum::new(), Spectrum::new()];
        for k in 0..=self.size / 2 {
            let (p, q) = (data[k], data[(self.size - k) % self.size]);
            sides[0].re[k] = (p.0 + q.0) / 2.0;
            sides[0].im[k] = (p.1 - q.1) / 2.0;
            sides[1].re[k] = (p.1 + q.1) / 2.0;
            sides[1].im[k] = (q.0 - p.0) / 2.0;
        }
        sides
    }

    /// The second half of the signals that have these spectra.
    fn backward(&self, sides: &[Spectrum; 2]) -> Vec<[f32; 2]> {
        let [l, r] = sides;
        let mut data = vec![(0.0, 0.0); self.size];
        for k in 0..=self.size / 2 {
            // Turning the sign of the imaginary part before and after makes the transform go backward.
            data[k] = (l.re[k] - r.im[k], -(l.im[k] + r.re[k]));
            if k > 0 && k < self.size / 2 {
                data[self.size - k] = (l.re[k] + r.im[k], -(r.re[k] - l.im[k]));
            }
        }
        self.transform(&mut data);
        let scale = 1.0 / self.size as f32;
        data[self.size / 2..].iter().map(|d| [d.0 * scale, -d.1 * scale]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hall_repeats_what_goes_in() {
        let mut hall = Hall::new();
        let mut echo = [[0.0f32; 2]; 4 * TICK];
        let mut click = [[0.0; 2]; 4 * TICK];
        click[7] = [1.0, 0.0];
        hall.add(&click, &mut echo);
        let first = echo.iter().position(|e| e[0].abs() > 1e-6).unwrap();
        assert!((first as i32 - 7 - RATE as i32 / 50).abs() < 4, "{first}");
        assert!(echo.iter().all(|e| e[1].abs() < 1e-5));
        let mut power: f32 = echo.iter().map(|e| e[0] * e[0]).sum();
        for _ in 0..70 {
            let mut more = [[0.0f32; 2]; 4 * TICK];
            hall.add(&[[0.0; 2]; 4 * TICK], &mut more);
            power += more.iter().map(|e| e[0] * e[0]).sum::<f32>();
        }
        assert!((power.sqrt() - 0.335).abs() < 0.001, "{}", power.sqrt());
    }
}
