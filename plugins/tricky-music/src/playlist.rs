//! The added songs in SSX 3's own playlist: owned without buying, ticked
//! like any other song, and none of it in the save.
//!
//! SSX 3 keeps two 64-bit masks per profile in the save (`BERewardInt`,
//! record `+0xf70` and `+0xf78`): the songs the player owns (bought on the
//! Request Line) and the songs ticked for the playlist. A song's bit is its
//! place in the song table; the importer puts the added songs behind the
//! game's own (`ADDTOFE = 1`), so they get the bits from `base` on.
//!
//! Four accessors are wrapped:
//!
//! - `GetUnlockedSongs` (0x158728): the added songs are always owned;
//! - `SetUnlockedSongs` (0x158820): their bits never reach the save;
//! - `GetEnabledSongs` (0x158750) and `SetEnabledSongs` (0x158848): their
//!   ticks are kept in a file of ours, `<memory card>.tricky-playlist`
//!   (`<player> <slot> <mask in hex>` a line), and joined in on the way out;
//! - `CountEnabledSongs` (0x1587b8) counts them too.
//!
//! Without the plugin the save is what it was: the game's songs, the game's
//! ticks.

use std::path::PathBuf;
use std::sync::Mutex;

use ssx3_plugin::reg::{A1, A2, A3, V0};
use ssx3_plugin::{Cpu, HookError, Hooks, Prev};

const GET_UNLOCKED: u32 = 0x0015_8728;
const GET_ENABLED: u32 = 0x0015_8750;
const SET_UNLOCKED: u32 = 0x0015_8820;
const SET_ENABLED: u32 = 0x0015_8848;
const COUNT_ENABLED: u32 = 0x0015_87b8;
/// `int BERewardInt_GetAudioSetting(this, player, slot)`: the radio mode
/// (1: the player's playlist). Only the test switch touches it.
const GET_AUDIO_SETTING: u32 = 0x0015_8700;

static PREV_GET_UNLOCKED: Prev = Prev::new();
static PREV_GET_ENABLED: Prev = Prev::new();
static PREV_SET_UNLOCKED: Prev = Prev::new();
static PREV_SET_ENABLED: Prev = Prev::new();
static PREV_COUNT_ENABLED: Prev = Prev::new();
static PREV_GET_AUDIO_SETTING: Prev = Prev::new();

/// The bits of the added songs: `added` of them from bit `base` on.
pub fn bits(base: u32, added: u32) -> u64 {
    if base >= 64 {
        return 0;
    }
    let count = added.min(64 - base);
    if count == 0 {
        0
    } else {
        (u64::MAX >> (64 - count)) << base
    }
}

/// The ticks of the added songs, by profile.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ticks {
    profiles: Vec<((u32, u32), u64)>,
}

impl Ticks {
    pub fn parse(text: &str, ours: u64) -> Ticks {
        let mut ticks = Ticks::default();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let (Some(player), Some(slot), Some(mask)) = (words.next(), words.next(), words.next()) else { continue };
            if let (Ok(player), Ok(slot), Ok(mask)) = (player.parse(), slot.parse(), u64::from_str_radix(mask, 16)) {
                ticks.set((player, slot), mask & ours);
            }
        }
        ticks
    }

    pub fn get(&self, profile: (u32, u32)) -> u64 {
        self.profiles.iter().find(|(p, _)| *p == profile).map_or(0, |(_, mask)| *mask)
    }

    /// True when something changed.
    pub fn set(&mut self, profile: (u32, u32), mask: u64) -> bool {
        if self.get(profile) == mask {
            return false;
        }
        self.profiles.retain(|(p, _)| *p != profile);
        if mask != 0 {
            self.profiles.push((profile, mask));
        }
        true
    }

    pub fn text(&self) -> String {
        self.profiles.iter().map(|((player, slot), mask)| format!("{player} {slot} {mask:x}\n")).collect()
    }
}

struct Playlist {
    ours: u64,
    ticks: Ticks,
    file: Option<PathBuf>,
    log: bool,
    /// The test switch: every added song ticked, for every profile.
    all: bool,
}

impl Playlist {
    fn ticked(&self, profile: (u32, u32)) -> u64 {
        if self.all {
            self.ours
        } else {
            self.ticks.get(profile)
        }
    }
}

static PLAYLIST: Mutex<Option<Playlist>> = Mutex::new(None);
static LOGGED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn profile(c: &Cpu) -> (u32, u32) {
    (c.g[A1][0] as u32, c.g[A2][0] as u32)
}

fn get_unlocked(c: &mut Cpu) {
    PREV_GET_UNLOCKED.call(c);
    if let Some(p) = PLAYLIST.lock().unwrap().as_ref() {
        c.g[V0][0] |= p.ours;
    }
}

fn set_unlocked(c: &mut Cpu) {
    if let Some(p) = PLAYLIST.lock().unwrap().as_ref() {
        c.g[A3][0] &= !p.ours;
    }
    PREV_SET_UNLOCKED.call(c);
}

fn get_enabled(c: &mut Cpu) {
    let who = profile(c);
    PREV_GET_ENABLED.call(c);
    if let Some(p) = PLAYLIST.lock().unwrap().as_ref() {
        let saved = c.g[V0][0];
        c.g[V0][0] = (saved & !p.ours) | p.ticked(who);
        if p.log && LOGGED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 4 {
            eprintln!("[tricky-music] playlist of profile {who:?}: {saved:#x} in the save, {:#x} with the added songs", c.g[V0][0]);
        }
    }
}

fn set_enabled(c: &mut Cpu) {
    let who = profile(c);
    if let Some(p) = PLAYLIST.lock().unwrap().as_mut() {
        let mask = c.g[A3][0];
        c.g[A3][0] = mask & !p.ours;
        if p.ticks.set(who, mask & p.ours) {
            if p.log {
                eprintln!("[tricky-music] playlist of profile {who:?}: added songs {:#x}", mask & p.ours);
            }
            if let Some(file) = &p.file {
                if let Err(e) = std::fs::write(file, p.ticks.text()) {
                    eprintln!("[tricky-music] {} could not be written: {e}", file.display());
                }
            }
        }
    }
    PREV_SET_ENABLED.call(c);
}

fn count_enabled(c: &mut Cpu) {
    let who = profile(c);
    PREV_COUNT_ENABLED.call(c);
    if let Some(p) = PLAYLIST.lock().unwrap().as_ref() {
        c.g[V0][0] += u64::from(p.ticked(who).count_ones());
    }
}

fn get_audio_setting(c: &mut Cpu) {
    PREV_GET_AUDIO_SETTING.call(c);
    c.g[V0][0] = 1;
}

/// `base` songs of the game's own, `added` of ours behind them.
pub fn install(hooks: &mut Hooks<'_>, base: u32, added: u32) -> Result<(), HookError> {
    let ours = bits(base, added);
    let slots = [GET_UNLOCKED, GET_ENABLED, SET_UNLOCKED, SET_ENABLED, COUNT_ENABLED];
    if ours == 0 || !slots.iter().all(|&at| hooks.has_slot(at)) {
        return Ok(());
    }
    let file = std::env::var_os("SSX3_MEMCARD").filter(|v| !v.is_empty()).map(|card| {
        let mut name = card;
        name.push(".tricky-playlist");
        PathBuf::from(name)
    });
    let test = std::env::var("SSX3_TRICKY_MUSIC_TEST").is_ok_and(|v| v == "playlist");
    let ticks =
        file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|text| Ticks::parse(&text, ours)).unwrap_or_default();
    // The test switch writes nothing.
    let file = if test { None } else { file };
    *PLAYLIST.lock().unwrap() =
        Some(Playlist { ours, ticks, file, all: test, log: std::env::var("SSX3_TRICKY_MUSIC_LOG").is_ok_and(|v| v != "0") });
    if test && hooks.has_slot(GET_AUDIO_SETTING) {
        // The test also plays from the playlist, whatever the save says.
        hooks.chain(GET_AUDIO_SETTING, get_audio_setting, &PREV_GET_AUDIO_SETTING)?;
    }
    hooks.chain(GET_UNLOCKED, get_unlocked, &PREV_GET_UNLOCKED)?;
    hooks.chain(SET_UNLOCKED, set_unlocked, &PREV_SET_UNLOCKED)?;
    hooks.chain(GET_ENABLED, get_enabled, &PREV_GET_ENABLED)?;
    hooks.chain(SET_ENABLED, set_enabled, &PREV_SET_ENABLED)?;
    hooks.chain(COUNT_ENABLED, count_enabled, &PREV_COUNT_ENABLED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_added_songs_get_the_bits_behind_the_games_own() {
        assert_eq!(bits(45, 19), 0xffff_e000_0000_0000);
        assert_eq!(bits(45, 2), 0x0000_6000_0000_0000);
        assert_eq!(bits(45, 40), 0xffff_e000_0000_0000, "the mask ends at 64 songs");
        assert_eq!(bits(0, 64), u64::MAX);
        assert_eq!(bits(64, 3), 0);
        assert_eq!(bits(45, 0), 0);
    }

    #[test]
    fn ticks_are_kept_by_profile_and_only_for_our_bits() {
        let ours = bits(45, 19);
        let mut t = Ticks::parse("0 0 ffffffffffffffff\n1 2 2000000000000\nnonsense\n0 x 1\n", ours);
        assert_eq!(t.get((0, 0)), ours);
        assert_eq!(t.get((1, 2)), 1 << 49);
        assert_eq!(t.get((3, 3)), 0);
        assert!(!t.set((1, 2), 1 << 49), "nothing new");
        assert!(t.set((1, 2), 0));
        assert!(!t.set((5, 5), 0), "no line for nothing");
        assert_eq!(Ticks::parse(&t.text(), ours), t);
    }
}
