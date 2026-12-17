//! The samples of SSX Tricky's `tricky.bnk` in SSX 3: when [`cues`] says
//! so, on the engine's extra voices.
//!
//! The importer decodes the bank's three samples (and the two of
//! `trickyut.bnk`, which SSX Tricky loads on Untracked) to
//! `sounds/<bank>-<patch>.pcm` beside the overlay. Two hooks:
//!
//! - `Rider_AddBoost` (0x10e098), SSX 3's form of SSX Tricky's 0x11b018:
//!   after the game's own body, boost added at a full meter with Uber time
//!   running arms the cues for a local player's rider;
//! - `SSXAudioSystem_UpdateBanksAndStreams` (0x2ab958), once an audio
//!   frame: the armed rider's Uber level and timer decide what plays.
//!
//! The loop (`sounds/loop-<song>.pcm`, rendered by the importer) starts with
//! the Uber time, on the song's next beat: SSX 3 kept the beat clock of SSX
//! Tricky's music system (`MusicPlayer_GetMsToNextBeat`, 0x2b4920).
//!
//! Nothing plays unless one of the added songs is the one that plays.

use std::sync::Mutex;

use ssx3_game::call::call_ptr;
use ssx3_iop::voices::{self, Clip};
use ssx3_plugin::reg::{A0, RA};
use ssx3_plugin::{Cpu, HookError, Hooks, Prev};

use crate::cues::{self, Cue, Cues};

/// `void Rider_AddBoost(Rider* rider, float amount /*f12*/, int source)`.
const RIDER_ADD_BOOST: u32 = 0x0010_e098;
/// `void SSXAudioSystem_UpdateBanksAndStreams(SSXAudioSystem* this)`.
const AUDIO_UPDATE: u32 = 0x002a_b958;
/// `Rider`: `uberTimer` (s), `uberLevel`, `boostMeter` (0..1).
const UBER_TIMER: u32 = 0x2f0;
const UBER_LEVEL: u32 = 0x2f4;
const BOOST_METER: u32 = 0x2f8;
/// `Rider`: two words that are both set for a rider the game's own meter
/// sound (`SSXAudioSystem_PlayMeterFullSound`, 0x2997b8) plays for: a
/// player on this machine, not a computer rider.
const LOCAL: [u32; 2] = [0x874, 0x87c];
/// The Uber level at which the timer no longer counts (SUPER UBER spelled).
const COMPLETE: i32 = 10;
/// `float MusicPlayer_GetMsToNextBeat(MusicPlayer* this)`.
const MS_TO_NEXT_BEAT: u32 = 0x002b_4920;
/// The course SSX Tricky loads `trickyut.bnk` on.
const UNTRACKED: &str = "UNTRACKED";

static PREV_BOOST: Prev = Prev::new();
static PREV_UPDATE: Prev = Prev::new();

#[derive(Default)]
struct Sounds {
    /// `tricky.bnk` and `trickyut.bnk`, by patch.
    banks: [Vec<Option<Clip>>; 2],
    cues: Cues,
    /// The voice of a warn sample, to cut it off.
    warn: u32,
    /// The voice of the loop, and the songs' loops read so far.
    looping: u32,
    loops: Vec<(u32, Option<Clip>)>,
    live: Vec<u32>,
    log: bool,
    /// `SSX3_TRICKY_MUSIC_TEST`: fill the meter once / count a trick once.
    fill: bool,
    trick: bool,
    /// `SSX3_TRICKY_MUSIC_LOG=boost`: every boost a player earns.
    boosts: bool,
}

static SOUNDS: Mutex<Option<Sounds>> = Mutex::new(None);

const MAGIC: &[u8; 8] = b"TRPCM1\0\0";

/// The importer's file: magic, rate, frame count, 16-bit stereo.
pub fn parse(bytes: &[u8]) -> Option<Clip> {
    if bytes.len() < 16 || &bytes[..8] != MAGIC {
        return None;
    }
    let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let (rate, count) = (word(8), word(12) as usize);
    let data = bytes.get(16..16 + count.checked_mul(4)?)?;
    if rate == 0 || count == 0 {
        return None;
    }
    let frames: Vec<[i16; 2]> =
        data.chunks_exact(4).map(|f| [i16::from_le_bytes([f[0], f[1]]), i16::from_le_bytes([f[2], f[3]])]).collect();
    Some(Clip { rate, frames: frames.into() })
}

fn folder() -> Option<std::path::PathBuf> {
    crate::overlay().and_then(|o| o.parent().map(|p| p.join("sounds")))
}

/// `clip` after `ms` of silence.
pub fn delayed(clip: &Clip, ms: f32) -> Clip {
    let lead = (f64::from(ms.clamp(0.0, 5000.0)) * f64::from(clip.rate) / 1000.0).round() as usize;
    let mut frames = vec![[0i16; 2]; lead];
    frames.extend_from_slice(&clip.frames);
    Clip { rate: clip.rate, frames: frames.into() }
}

/// The time to the playing song's next beat, in ms. Everything the caller
/// set up is put back. `None`: the call unwound, nothing more may run here.
fn ms_to_next_beat(c: &mut Cpu, player: u32) -> Option<f32> {
    let saved: Vec<u64> = (0..32).map(|i| c.g[i][0]).collect();
    let floats = c.f;
    c.g[A0][0] = u64::from(player);
    if call_ptr(c, MS_TO_NEXT_BEAT, saved[RA] as u32).is_err() {
        return None;
    }
    let ms = f32::from_bits(c.f[0]);
    for (i, v) in saved.iter().enumerate() {
        c.g[i][0] = *v;
    }
    c.f = floats;
    Some(if ms.is_finite() { ms } else { 0.0 })
}

fn load() -> [Vec<Option<Clip>>; 2] {
    let dir = folder();
    ["tricky", "trickyut"].map(|bank| {
        (0..3)
            .map(|patch| {
                let path = dir.as_ref()?.join(format!("{bank}-{patch}.pcm"));
                parse(&std::fs::read(path).ok()?)
            })
            .collect()
    })
}

fn float(c: &mut Cpu, at: u32) -> f32 {
    f32::from_bits(c.lw(at) as u32)
}

/// SSX Tricky plays the samples for the listener's own rider only.
fn local(c: &mut Cpu, rider: u32) -> bool {
    LOCAL.iter().all(|&at| c.lw(rider + at) as u32 != 0)
}

impl Sounds {
    fn play(&mut self, cue: Cue) {
        if cue.ends_loop() {
            self.end_loop();
        }
        let Some(playing) = crate::playing() else {
            if self.log {
                eprintln!("[tricky-music] {cue:?}: not one of the added songs, nothing played");
            }
            return;
        };
        let bank = usize::from(playing.course.as_deref() == Some(UNTRACKED));
        if cue.cuts_warn() && self.warn != 0 {
            voices::stop(self.warn);
            self.warn = 0;
        }
        self.live.retain(|&id| voices::playing(id));
        let Some(clip) = self.banks[bank].get(cue.patch()).and_then(Option::as_ref) else {
            // `trickyut.bnk` has no warn sample: SSX Tricky plays nothing there either.
            if self.log {
                eprintln!("[tricky-music] {cue:?}: bank {bank} has no patch {}", cue.patch());
            }
            return;
        };
        let id = voices::play(clip, cues::LEVEL);
        self.live.push(id);
        if cue == Cue::Warn {
            self.warn = id;
        }
        if self.log {
            eprintln!("[tricky-music] {cue:?}: patch {} of bank {bank}, {} frames at {} Hz", cue.patch(), clip.frames.len(), clip.rate);
        }
    }

    fn end_loop(&mut self) {
        if self.looping != 0 {
            voices::stop(self.looping);
            self.looping = 0;
        }
    }

    /// The Uber time has started (SSX Tricky's 0x21c610): the song's loop,
    /// from its next beat on. Not while one still plays.
    fn start_loop(&mut self, c: &mut Cpu) {
        if self.looping != 0 && voices::playing(self.looping) {
            return;
        }
        let Some(playing) = crate::playing() else { return };
        if !self.loops.iter().any(|(song, _)| *song == playing.song) {
            let clip = folder()
                .and_then(|dir| std::fs::read(dir.join(format!("loop-{}.pcm", playing.song))).ok())
                .and_then(|bytes| parse(&bytes));
            self.loops.push((playing.song, clip));
        }
        let Some(clip) = self.loops.iter().find(|(song, _)| *song == playing.song).and_then(|(_, clip)| clip.clone()) else {
            if self.log {
                eprintln!("[tricky-music] song {} has no loop", playing.song);
            }
            return;
        };
        let Some(ms) = ms_to_next_beat(c, playing.player) else { return };
        self.looping = voices::play(&delayed(&clip, ms), cues::LEVEL);
        if self.log {
            let seconds = clip.frames.len() as f32 / clip.rate as f32;
            eprintln!("[tricky-music] loop of song {}: {seconds:.2} s, from the next beat in {ms:.0} ms", playing.song);
        }
    }

    /// One audio frame (SSX Tricky's 0x21c6d0).
    fn frame(&mut self, c: &mut Cpu) {
        let Some(rider) = self.cues.rider() else { return };
        let (mut level, timer, meter) = (c.lw(rider + UBER_LEVEL) as i32, float(c, rider + UBER_TIMER), float(c, rider + BOOST_METER));
        if !(0..=COMPLETE).contains(&level) || !(0.0..=1.0).contains(&meter) || !timer.is_finite() {
            self.cues.clear(); // no longer a rider: the event is over
            self.end_loop();
            return;
        }
        if timer <= 0.0 {
            self.end_loop();
        }
        if self.trick && timer < 17.0 && (1..COMPLETE).contains(&level) {
            self.trick = false;
            level += 1;
            c.sw(rider + UBER_LEVEL, level as u64);
            eprintln!("[tricky-music] test: Uber level {level} written");
        }
        if let Some(cue) = self.cues.tick(level, timer) {
            if self.log {
                eprintln!("[tricky-music] cue {cue:?} at level {level}, {timer:.2} s left");
            }
            self.play(cue);
        }
    }
}

fn add_boost(c: &mut Cpu) {
    let rider = c.g[A0][0] as u32;
    let mut amount = f32::from_bits(c.f[12]);
    let ours = local(c, rider);
    let before = float(c, rider + UBER_TIMER);
    // The test fill takes the first call that is not a loss (the game also
    // calls with nothing to add, every frame on the ground).
    if ours && amount >= 0.0 {
        if let Some(s) = SOUNDS.lock().unwrap().as_mut() {
            if s.fill {
                s.fill = false;
                amount = 1.0;
                c.f[12] = amount.to_bits();
                eprintln!("[tricky-music] test: the meter is filled");
            }
        }
    }
    PREV_BOOST.call(c);
    let (level, meter) = (c.lw(rider + UBER_LEVEL) as i32, float(c, rider + BOOST_METER));
    if SOUNDS.lock().unwrap().as_ref().is_some_and(|s| s.boosts) && amount > 0.0 {
        let timer = float(c, rider + UBER_TIMER);
        eprintln!("[tricky-music] boost {amount:+.3} for rider {rider:#x}: meter {meter:.3}, Uber level {level}, {timer:.2} s{}", if ours { "" } else { " (not a local player)" });
    }
    if !ours || !(amount > 0.0) || meter < 1.0 || level < 1 {
        return;
    }
    if let Some(s) = SOUNDS.lock().unwrap().as_mut() {
        // As the original: what was armed is looked at once more, then armed anew.
        s.frame(c);
        if s.log && s.cues.rider().is_none() {
            let timer = float(c, rider + UBER_TIMER);
            eprintln!("[tricky-music] armed: rider {rider:#x}, Uber level {level}, {timer:.2} s");
        }
        s.cues.arm(rider, level, COMPLETE);
        if before <= 0.0 {
            s.start_loop(c);
        }
    }
}

fn update(c: &mut Cpu) {
    if let Some(s) = SOUNDS.lock().unwrap().as_mut() {
        s.frame(c);
    }
    PREV_UPDATE.call(c);
}

/// The ride is over: nothing armed, nothing sounding.
pub fn silence() {
    if let Some(s) = SOUNDS.lock().unwrap().as_mut() {
        s.cues.clear();
        for id in s.live.drain(..) {
            voices::stop(id);
        }
        s.warn = 0;
        s.end_loop();
    }
}

pub fn install(hooks: &mut Hooks<'_>) -> Result<(), HookError> {
    if std::env::var("SSX3_TRICKY_MUSIC").is_ok_and(|v| v == "off" || v == "0") {
        return Ok(());
    }
    let banks = load();
    let found = banks.iter().flatten().flatten().count();
    if found == 0 {
        eprintln!("[tricky-music] no Tricky samples: run `ssx3 plugins prepare tricky-music`");
        return Ok(());
    }
    if !hooks.has_slot(RIDER_ADD_BOOST) || !hooks.has_slot(AUDIO_UPDATE) {
        eprintln!("[tricky-music] this engine build has no hook for the Tricky samples");
        return Ok(());
    }
    let test = std::env::var("SSX3_TRICKY_MUSIC_TEST").unwrap_or_default();
    *SOUNDS.lock().unwrap() = Some(Sounds {
        banks,
        log: std::env::var("SSX3_TRICKY_MUSIC_LOG").is_ok_and(|v| v != "0"),
        fill: test.starts_with("fill"),
        trick: test == "fill+trick",
        boosts: std::env::var("SSX3_TRICKY_MUSIC_LOG").is_ok_and(|v| v == "boost"),
        ..Sounds::default()
    });
    hooks.chain(RIDER_ADD_BOOST, add_boost, &PREV_BOOST)?;
    hooks.chain(AUDIO_UPDATE, update, &PREV_UPDATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_importers_file_is_read() {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(22050u32.to_le_bytes());
        bytes.extend(2u32.to_le_bytes());
        for v in [1i16, -1, 2, -2] {
            bytes.extend(v.to_le_bytes());
        }
        let clip = parse(&bytes).unwrap();
        assert_eq!(clip.rate, 22050);
        assert_eq!(&clip.frames[..], [[1, -1], [2, -2]]);
        assert!(parse(&bytes[..bytes.len() - 1]).is_none(), "cut short");
        assert!(parse(b"RIFF....WAVEfmt ").is_none());
    }

    #[test]
    fn a_delay_is_silence_in_front() {
        let clip = Clip { rate: 1000, frames: vec![[5i16, 6]; 2].into() };
        let late = delayed(&clip, 3.0);
        assert_eq!(&late.frames[..], [[0, 0], [0, 0], [0, 0], [5, 6], [5, 6]]);
        assert_eq!(delayed(&clip, -1.0).frames.len(), 2);
        assert_eq!(delayed(&clip, f32::NAN).frames.len(), 2);
    }
}
