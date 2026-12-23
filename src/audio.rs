//! Mixes the original's effects exactly as its own sound library did, adds the music, and sends
//! both to the speakers.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};

use crate::assets::Sound;
use crate::dls::Bank;
use crate::hmi::Song;
use crate::synth::{Synth, RATE, TICK};

/// The original's library mixes this many effects. When all are taken, another one stays silent.
const VOICES: usize = 32;
/// The original sets every sound card to this rate, which is also that of all of its effects.
const CARD: u32 = 11025;
/// How many ticks of music are ready ahead of time: a tenth of a second.
const AHEAD: usize = 12;
/// What each of the two may take of the speakers' range.
const EFFECTS: f32 = 0.8;
const MUSIC: f32 = 0.4;
/// Only where both are loud at once, their sum gets rounded off.
const KNEE: f32 = 0.8;

struct Voice {
    samples: Arc<[u8]>,
    at: usize,
    /// Up to 0x7fff.
    volume: i32,
}

impl Voice {
    /// `volume` goes up to 127.
    fn new(sound: &Sound, volume: i32) -> Voice {
        Voice { samples: sound.samples.clone(), at: 0, volume: volume.clamp(0, 127) << 8 | 0xff }
    }
}

/// The mixer of the original's sound library, HMI's SOS, with a 16-bit card. It plays everything in
/// the middle: the original hands it no direction. What is too loud for the card gets cut off.
#[derive(Default)]
struct Card {
    voices: Vec<Voice>,
}

impl Card {
    fn start(&mut self, voice: Voice) {
        if self.voices.len() < VOICES && !voice.samples.is_empty() {
            self.voices.push(voice);
        }
    }

    fn next(&mut self) -> f32 {
        let mut sum = 0;
        for v in &mut self.voices {
            let sample = (v.samples[v.at] as i32 - 128) << 8;
            sum += if v.volume >= 0x7ff0 { sample } else { (sample * v.volume >> 16) * 2 };
            v.at += 1;
        }
        self.voices.retain(|v| v.at < v.samples.len());
        sum.clamp(-0x8000, 0x7fff) as f32 / 32768.0
    }
}

/// How many samples of the speakers a step takes to rise, before and after its middle.
const REACH: usize = 16;
/// Places for a step between two samples. All steps fall on these with 44100 or 48000 in a second.
const PLACES: u32 = 147;

/// Brings what the card plays to the rate of the speakers. The cards of 1996 held each sample until
/// the next one, which gives these sounds their edge. Smoothing the steps away would dull them.
struct Hold {
    rate: u32,
    /// How a step rises, for each place, without what is too high for the speakers.
    rise: Vec<[f32; 2 * REACH]>,
    /// What the steps until now add to the next samples.
    ahead: [f32; 2 * REACH],
    at: usize,
    /// Time until the next sample of the card. One sample of the speakers takes `CARD`.
    until: u32,
    last: f32,
    level: f32,
    /// A card's output lets no constant level through, only what is above some 10 Hz.
    leak: f32,
}

impl Hold {
    fn new(rate: u32) -> Hold {
        let rise = (0..PLACES)
            .map(|place| {
                let parts: [f64; 2 * REACH] = std::array::from_fn(|i| {
                    let x = (i + 1) as f64 - place as f64 / PLACES as f64 - REACH as f64;
                    let sinc = if x == 0.0 { 1.0 } else { (PI * 0.92 * x).sin() / (PI * 0.92 * x) };
                    let turn = PI * x / REACH as f64;
                    sinc * (0.42 + 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos())
                });
                let sum: f64 = parts.iter().sum();
                parts.map(|p| (p / sum) as f32)
            })
            .collect();
        let leak = (2.0 * PI * 10.0 / rate as f64) as f32;
        Hold { rate, rise, ahead: [0.0; 2 * REACH], at: 0, until: 0, last: 0.0, level: 0.0, leak }
    }

    fn next(&mut self, mut card: impl FnMut() -> f32) -> f32 {
        while self.until < CARD {
            let sample = card();
            let height = sample - self.last;
            self.last = sample;
            if height != 0.0 {
                let place = self.until * PLACES / CARD;
                for (i, part) in self.rise[place as usize].iter().enumerate() {
                    self.ahead[(self.at + i) % (2 * REACH)] += height * part;
                }
            }
            self.until += self.rate;
        }
        self.until -= CARD;
        self.level += std::mem::take(&mut self.ahead[self.at]) - self.level * self.leak;
        self.at = (self.at + 1) % (2 * REACH);
        self.level
    }
}

enum Order {
    Effect(Voice),
    MusicVolume(f32),
}

enum SongOrder {
    Play(u32, Vec<u8>),
    Stop,
}

/// A tick of music, with the number of its song.
type Block = (u32, Box<[[f32; 2]; TICK]>);

/// What runs on the sound card's own thread.
struct Mixer {
    orders: Receiver<Order>,
    blocks: Receiver<Block>,
    wanted_song: Arc<AtomicU32>,
    card: Card,
    hold: Hold,
    music_volume: f32,
    block: Option<Block>,
    in_block: usize,
    /// The music's last four samples and the place between the middle two, for devices with another rate.
    music: [[f32; 2]; 4],
    between: f32,
    speed: f32,
}

impl Mixer {
    /// A mixer for speakers with this rate, and the two ends that feed it.
    fn new(rate: u32, wanted_song: Arc<AtomicU32>) -> (Mixer, Sender<Order>, SyncSender<Block>) {
        let (orders, taken_orders) = channel();
        let (blocks, taken_blocks) = sync_channel(AHEAD);
        let mixer = Mixer {
            orders: taken_orders,
            blocks: taken_blocks,
            wanted_song,
            card: Card { voices: Vec::with_capacity(VOICES) },
            hold: Hold::new(rate),
            music_volume: 1.0,
            block: None,
            in_block: 0,
            music: [[0.0; 2]; 4],
            between: 0.0,
            speed: RATE as f32 / rate as f32,
        };
        (mixer, orders, blocks)
    }

    fn next_music(&mut self) -> [f32; 2] {
        let wanted = self.wanted_song.load(Ordering::Relaxed);
        loop {
            if let Some((song, samples)) = &self.block {
                if *song == wanted && self.in_block < TICK {
                    self.in_block += 1;
                    return samples[self.in_block - 1];
                }
            }
            self.block = self.blocks.try_recv().ok();
            self.in_block = 0;
            if self.block.is_none() {
                return [0.0; 2];
            }
        }
    }

    fn music(&mut self) -> [f32; 2] {
        if self.speed == 1.0 {
            return self.next_music();
        }
        self.between += self.speed;
        while self.between >= 1.0 {
            self.between -= 1.0;
            self.music.rotate_left(1);
            self.music[3] = self.next_music();
        }
        let f = self.between;
        std::array::from_fn(|side| {
            let [p0, p1, p2, p3] = self.music.map(|m| m[side]);
            p1 + 0.5 * f * (p2 - p0 + f * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + f * (3.0 * (p1 - p2) + p3 - p0)))
        })
    }

    fn take_orders(&mut self) {
        while let Ok(order) = self.orders.try_recv() {
            match order {
                Order::Effect(v) => self.card.start(v),
                Order::MusicVolume(v) => self.music_volume = v,
            }
        }
    }

    fn next(&mut self) -> [f32; 2] {
        let effects = self.hold.next(|| self.card.next()) * EFFECTS;
        let volume = self.music_volume * MUSIC;
        self.music().map(|m| soften(effects + m * volume))
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        self.take_orders();
        for frame in out.chunks_mut(channels) {
            let [left, right] = self.next();
            for (i, s) in frame.iter_mut().enumerate() {
                *s = T::from_sample(match i {
                    _ if channels == 1 => (left + right) / 2.0,
                    0 => left,
                    1 => right,
                    _ => 0.0,
                });
            }
        }
    }
}

fn soften(x: f32) -> f32 {
    let size = x.abs();
    if size <= KNEE {
        x
    } else {
        (KNEE + (1.0 - KNEE) * ((size - KNEE) / (1.0 - KNEE)).tanh()).copysign(x)
    }
}

/// Plays songs from start to end and around again, always a little ahead of the speakers.
fn play_songs(orders: Receiver<SongOrder>, blocks: SyncSender<Block>) {
    let Some(bank) = Bank::system() else { return };
    let mut bank = Some(bank);
    let mut synth: Option<Synth> = None;
    let mut playing = None;
    loop {
        let order = if playing.is_some() {
            match orders.try_recv() {
                Ok(o) => Some(o),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            match orders.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            }
        };
        match order {
            Some(SongOrder::Play(number, data)) => {
                playing = Song::parse(&data).map(|song| {
                    match (&mut synth, bank.take()) {
                        (Some(s), _) => s.change_song(song),
                        (None, Some(bank)) => synth = Some(Synth::new(bank, song)),
                        _ => {}
                    }
                    number
                });
            }
            Some(SongOrder::Stop) => playing = None,
            None => {}
        }
        if let (Some(number), Some(synth)) = (playing, &mut synth) {
            let mut samples = Box::new([[0.0; 2]; TICK]);
            synth.play(&mut samples);
            if blocks.send((number, samples)).is_err() {
                return;
            }
        }
    }
}

pub struct Audio {
    orders: Sender<Order>,
    songs: Sender<SongOrder>,
    wanted_song: Arc<AtomicU32>,
    lost: Arc<AtomicBool>,
    _stream: cpal::Stream,
}

impl Audio {
    /// Opens the speakers that the system prefers.
    pub fn open() -> Option<Audio> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        let rate = config.sample_rate();
        let wanted_song = Arc::new(AtomicU32::new(0));
        let (mixer, orders, blocks) = Mixer::new(rate, wanted_song.clone());
        let (songs, song_orders) = channel();
        let lost = Arc::new(AtomicBool::new(false));
        let format = config.sample_format();
        let config = config.into();
        let stream = match format {
            SampleFormat::F32 => start::<f32>(&device, config, mixer, lost.clone()),
            SampleFormat::I16 => start::<i16>(&device, config, mixer, lost.clone()),
            SampleFormat::U16 => start::<u16>(&device, config, mixer, lost.clone()),
            SampleFormat::I32 => start::<i32>(&device, config, mixer, lost.clone()),
            _ => None,
        }?;
        thread::Builder::new().name("music".to_string()).spawn(move || play_songs(song_orders, blocks)).ok()?;
        Some(Audio { orders, songs, wanted_song, lost, _stream: stream })
    }

    /// Whether the speakers are gone, such as headphones that got unplugged.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// `volume` goes up to 127.
    pub fn play(&self, sound: &Sound, volume: i32) {
        let _ = self.orders.send(Order::Effect(Voice::new(sound, volume)));
    }

    pub fn play_song(&mut self, data: &[u8]) {
        let number = self.wanted_song.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.songs.send(SongOrder::Play(number, data.to_vec()));
    }

    pub fn stop_song(&mut self) {
        self.wanted_song.fetch_add(1, Ordering::Relaxed);
        let _ = self.songs.send(SongOrder::Stop);
    }

    /// `volume` goes up to 127.
    pub fn set_music_volume(&self, volume: i32) {
        // A MIDI device gets twice as quiet for every 40 off the top, so it takes the square.
        let part = volume as f32 / 127.0;
        let _ = self.orders.send(Order::MusicVolume(part * part));
    }
}

fn start<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut mixer: Mixer,
    lost: Arc<AtomicBool>,
) -> Option<cpal::Stream> {
    let channels = config.channels.max(1) as usize;
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| mixer.fill(out, channels);
    let failed = move |e: cpal::Error| {
        if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
            lost.store(true, Ordering::Relaxed);
        }
    };
    let stream = device.build_output_stream(config, fill, failed, None).ok()?;
    stream.play().ok()?;
    Some(stream)
}

/// Takes the place of the speakers and keeps what they would play, to look at it.
pub struct Tape {
    mixer: Mixer,
    orders: Sender<Order>,
    blocks: SyncSender<Block>,
    wanted_song: Arc<AtomicU32>,
    synth: Option<Synth>,
    /// The next block of the song, when there was no more room for it.
    waiting: Option<Block>,
    /// Left and right in turns.
    pub samples: Vec<f32>,
}

impl Tape {
    pub fn new() -> Tape {
        let wanted_song = Arc::new(AtomicU32::new(0));
        let (mixer, orders, blocks) = Mixer::new(RATE, wanted_song.clone());
        Tape { mixer, orders, blocks, wanted_song, synth: None, waiting: None, samples: Vec::new() }
    }

    pub fn play(&self, sound: &Sound, volume: i32) {
        let _ = self.orders.send(Order::Effect(Voice::new(sound, volume)));
    }

    pub fn play_song(&mut self, data: &[u8]) {
        self.wanted_song.fetch_add(1, Ordering::Relaxed);
        self.waiting = None;
        self.synth = Bank::system().zip(Song::parse(data)).map(|(bank, song)| Synth::new(bank, song));
    }

    /// Lets one step of the game pass.
    pub fn step(&mut self) {
        let number = self.wanted_song.load(Ordering::Relaxed);
        while let Some(synth) = &mut self.synth {
            let block = self.waiting.take().unwrap_or_else(|| {
                let mut samples = Box::new([[0.0; 2]; TICK]);
                synth.play(&mut samples);
                (number, samples)
            });
            if let Err(TrySendError::Full(block)) = self.blocks.try_send(block) {
                self.waiting = Some(block);
                break;
            }
        }
        let at = self.samples.len();
        self.samples.resize(at + 2 * RATE as usize / 15, 0.0);
        self.mixer.fill(&mut self.samples[at..], 2);
    }
}

/// Plays part of a song into memory, to look at it.
pub fn record(data: &[u8], seconds: u32) -> Option<Vec<[f32; 2]>> {
    let mut synth = Synth::new(Bank::system()?, Song::parse(data)?);
    let mut all = Vec::new();
    for _ in 0..seconds * crate::hmi::TICKS {
        let mut block = [[0.0; 2]; TICK];
        synth.play(&mut block);
        all.extend(block);
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(samples: &[u8]) -> Sound {
        Sound { samples: samples.into() }
    }

    #[test]
    fn the_card_adds_up_and_cuts_off() {
        let mut card = Card::default();
        card.start(Voice::new(&sound(&[128, 192, 64, 255]), 127));
        assert_eq!([card.next(), card.next()], [0.0, 0.5]);
        card.start(Voice::new(&sound(&[0, 255, 128]), 127));
        // Half of the volume is 64 of 128 steps.
        card.start(Voice::new(&sound(&[128, 128, 192]), 63));
        assert_eq!(card.next(), -1.0);
        assert_eq!(card.next(), 32767.0 / 32768.0);
        assert!((card.next() - 0.25).abs() < 0.002);
        assert!(card.voices.is_empty());
    }

    #[test]
    fn only_so_many_effects_play_at_once() {
        let mut card = Card::default();
        for _ in 0..40 {
            card.start(Voice::new(&sound(&[129; 10]), 127));
        }
        assert_eq!(card.next(), 32.0 / 128.0);
    }

    #[test]
    fn held_samples_keep_their_level() {
        for rate in [44100, 48000, 96000] {
            let samples: Vec<u8> = [128, 192, 192, 64].iter().flat_map(|&s| [s; 40]).collect();
            let mut card = Card::default();
            card.start(Voice::new(&sound(&samples), 127));
            let mut hold = Hold { leak: 0.0, ..Hold::new(rate) };
            let out: Vec<f32> = (0..rate as usize / 50).map(|_| hold.next(|| card.next())).collect();
            for (sample, level) in [(20, 0.0), (60, 0.5), (100, 0.5), (140, -0.5), (200, 0.0)] {
                let at = out[sample * rate as usize / CARD as usize + REACH];
                assert!((at - level).abs() < 0.002, "{rate} {sample}: {at}");
            }
        }
    }
}
