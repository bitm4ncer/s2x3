//! SSX Tricky's course music in SSX 3.
//!
//! The importer (`prepare/prepare.py`) adds Tricky's songs to SSX 3's song
//! list and second music archive and writes `DATA/CONFIG/TRMUSIC.MAP`: which
//! of them belong to which Tricky course. This code makes the music player
//! start one of a course's songs while that course is played.
//!
//! One hook, on `MusicPlayer_StartSong` (0x2b3838): with a course active it
//! sets the player's current song (`+0x3f0`) to the next of the course's
//! songs, so the game's own body starts that song. Starts by name (menus, a
//! peak's theme) and starts without an active course are only forwarded.
//!
//! Which course is active:
//! - a plugin event whose world is `TR_<COURSE>_R` or `TR_<COURSE>_F` (the
//!   SSX Tricky courses plugin), from the engine's event listener or, for a
//!   `SSX3_EVENT=<plugin>/<event>` boot, from the catalog;
//! - `SSX3_TRICKY_MUSIC=<COURSE>` forces a course's songs on every event
//!   (`GARI`, `SNOW`, ...), with or without the courses plugin;
//!   `SSX3_TRICKY_MUSIC=all` plays every added song on every event,
//!   `SSX3_TRICKY_MUSIC=mix` gives the added songs their share of the
//!   game's own turns. A Tricky course keeps its own songs under both.
//!
//! `SSX3_TRICKY_MUSIC_LOG=1` logs every song start.
//!
//! # The playlist
//!
//! The added songs are in the game's own song list (Request Line, pause
//! menu): owned without buying, ticked like any other song. See
//! [`playlist`]. `SSX3_TRICKY_MUSIC_TEST=playlist` ticks them all for the
//! first profile without writing anything.
//!
//! # The Tricky samples
//!
//! While one of the added songs plays, the samples of SSX Tricky's
//! `tricky.bnk` play over it as they do in SSX Tricky: see [`cues`] for
//! when, and `sounds.rs` for how. SSX 3 has no sound bank for them, so they
//! go to the engine's extra voices (`ssx3_iop::voices`); an engine without
//! those builds this plugin without the samples.
//! With them comes the song's Tricky loop: the phrase of its loop bank that
//! SSX Tricky plays, on the song's beat, when the rider becomes Tricky.
//! `SSX3_TRICKY_MUSIC_TEST=fill` fills the first player's meter on the
//! first boost they earn, `fill+trick` also counts an Uber trick three
//! seconds later (to hear the samples without playing).

use std::sync::Mutex;

pub mod cues;
pub mod playlist;
#[cfg(tricky_voices)]
mod sounds;

use ssx3_plugin::reg::{A0, A1};
use ssx3_plugin::{Cpu, HookError, Hooks, Plugin, Prev};

/// `void MusicPlayer_StartSong(MusicPlayer* this, const char* name, int, int)`.
pub const START_SONG: u32 = 0x002b_3838;
/// `MusicPlayer`: the number of songs in its table.
const SONG_COUNT: u32 = 0x3e4;
/// `MusicPlayer`: how many songs its playlist has enabled.
const ENABLED_SONGS: u32 = 0x3e8;
/// `MusicPlayer`: the index of the current song.
const CURRENT_SONG: u32 = 0x3f0;
/// `MusicPlayer`: the song names, 11 bytes each.
const SONG_NAMES: u32 = 0x124;

static PREV: Prev = Prev::new();

/// The importer's table: the songs of SSX 3, the songs added, and the added
/// songs of each course (indices into the game's song table).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Table {
    pub base: u32,
    pub added: u32,
    pub courses: Vec<(String, Vec<u32>)>,
}

impl Table {
    /// `songs <base> <added>` and then `<COURSE> <index>...` per line.
    pub fn parse(text: &str) -> Option<Table> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty());
        let mut head = lines.next()?.split_whitespace();
        if head.next()? != "songs" {
            return None;
        }
        let base: u32 = head.next()?.parse().ok()?;
        let added: u32 = head.next()?.parse().ok()?;
        let mut courses = Vec::new();
        for line in lines {
            let mut words = line.split_whitespace();
            let name = words.next()?.to_ascii_uppercase();
            let songs: Vec<u32> = words.map(|w| w.parse().ok()).collect::<Option<_>>()?;
            if songs.is_empty() || songs.iter().any(|&s| s < base || s >= base + added) {
                return None;
            }
            courses.push((name, songs));
        }
        Some(Table { base, added, courses })
    }

    /// The course a name stands for: Tricky's own name (`MERQUERY`) or the
    /// shorter code the courses plugin uses in its world names (`MERQUER`).
    pub fn course(&self, code: &str) -> Option<usize> {
        let code = code.to_ascii_uppercase();
        if code.is_empty() {
            return None;
        }
        self.courses.iter().position(|(name, _)| *name == code)
            .or_else(|| self.courses.iter().position(|(name, _)| name.starts_with(&code) || code.starts_with(name.as_str())))
    }

    /// The course of a world of the courses plugin: `TR_GARI_R` -> `GARI`.
    pub fn course_of_world(&self, world: &str) -> Option<usize> {
        let world = world.to_ascii_uppercase();
        let rest = world.strip_prefix("TR_")?;
        let code = rest.strip_suffix("_R").or_else(|| rest.strip_suffix("_F")).unwrap_or(rest);
        self.course(code)
    }
}

/// Whose songs take the playlist's turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Songs {
    /// One course's.
    Course(usize),
    /// Every added song.
    All,
    /// Every added song, sharing the turns with the game's enabled songs.
    Mix,
}

impl Table {
    /// `SSX3_TRICKY_MUSIC`: `all` or a course.
    pub fn forced(&self, value: &str) -> Option<Songs> {
        for (name, songs) in [("all", Songs::All), ("mix", Songs::Mix)] {
            if value.eq_ignore_ascii_case(name) {
                return (self.added > 0).then_some(songs);
            }
        }
        self.course(value).map(Songs::Course)
    }

    /// How many songs `songs` stands for, and the `turn`th of them.
    pub fn song(&self, songs: Songs, turn: usize) -> (usize, u32) {
        match songs {
            Songs::Course(i) => {
                let list = &self.courses[i].1;
                (list.len(), list[turn % list.len()])
            }
            Songs::All | Songs::Mix => (self.added as usize, self.base + (turn % self.added as usize) as u32),
        }
    }

    /// Under [`Songs::Mix`]: is this turn an added song's? `enabled` is how
    /// many songs the game's playlist holds, `roll` any number: the added
    /// songs get `added` turns in `enabled + added`.
    pub fn mix_turn(&self, enabled: u32, roll: u64) -> bool {
        let total = u64::from(enabled.clamp(1, 64) + self.added);
        scramble(roll) % total < u64::from(self.added)
    }
}

/// splitmix64's finisher: the cycle counter's low bits repeat between runs.
fn scramble(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[derive(Default)]
struct State {
    table: Option<Table>,
    /// The course of the plugin event being played.
    event: Option<usize>,
    /// `SSX3_TRICKY_MUSIC`.
    forced: Option<Songs>,
    /// Songs started so far: the position in a course's list.
    turn: usize,
    seeded: bool,
    log: bool,
    /// `SSX3_EVENT` has been looked up in the catalog.
    booted: bool,
    /// The song that plays, if it is one of the added ones.
    song: Option<u32>,
    /// The music player, as the game last handed it to us.
    player: u32,
    /// The last start was our choice.
    picked: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The added song that plays.
#[cfg(tricky_voices)]
pub(crate) struct Playing {
    /// Its place in the game's song table.
    pub song: u32,
    /// The Tricky course being played, if one is.
    pub course: Option<String>,
    /// The game's music player.
    pub player: u32,
}

#[cfg(tricky_voices)]
pub(crate) fn playing() -> Option<Playing> {
    let guard = STATE.lock().unwrap();
    let state = guard.as_ref()?;
    let song = state.song?;
    let course = if ssx3_game::event_boot::plugin_event_active() { state.event } else { None };
    let course = course.and_then(|i| state.table.as_ref().map(|t| t.courses[i].0.clone()));
    Some(Playing { song, course, player: state.player })
}

/// Our overlay folder, if the importer has run.
pub(crate) fn overlay() -> Option<std::path::PathBuf> {
    ssx3_game::plugin_host::overlays()
        .iter()
        .find(|p| p.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "tricky-music"))
        .cloned()
}

fn configure() {
    // `SSX3_TRICKY_MUSIC=off`: the game's own music everywhere.
    if std::env::var("SSX3_TRICKY_MUSIC").is_ok_and(|v| v == "off" || v == "0") {
        *STATE.lock().unwrap() = None;
        return;
    }
    let table = overlay()
        .and_then(|root| std::fs::read_to_string(root.join("DATA/CONFIG/TRMUSIC.MAP")).ok())
        .and_then(|text| Table::parse(&text));
    if table.is_none() {
        eprintln!("[tricky-music] no song table: run `ssx3 plugins prepare tricky-music`");
    }
    let forced = std::env::var("SSX3_TRICKY_MUSIC").ok().filter(|v| !v.is_empty()).and_then(|value| {
        let songs = table.as_ref().and_then(|t| t.forced(&value));
        if songs.is_none() && table.is_some() {
            eprintln!("[tricky-music] SSX3_TRICKY_MUSIC={value}: no such course (or `all`)");
        }
        songs
    });
    *STATE.lock().unwrap() = Some(State {
        table,
        forced,
        log: std::env::var("SSX3_TRICKY_MUSIC_LOG").is_ok_and(|v| v != "0"),
        ..State::default()
    });
}

fn event_started(_: &mut Cpu, event: &ssx3_plugin::catalog::Event, _: u32) -> ssx3_game::call::Flow {
    if let Some(state) = STATE.lock().unwrap().as_mut() {
        state.event = state.table.as_ref().and_then(|t| t.course_of_world(&event.world));
    }
    Ok(())
}

fn event_ended(_: &mut Cpu) {
    if let Some(state) = STATE.lock().unwrap().as_mut() {
        state.event = None;
        state.song = None;
    }
    #[cfg(tricky_voices)]
    sounds::silence();
}

fn guest_string(c: &mut Cpu, at: u32, limit: u32) -> String {
    (0..limit).map(|i| c.lbu(at + i) as u8).take_while(|&b| b != 0).map(char::from).collect()
}

/// The song to start in place of the one the game asks for, if a course is active.
fn pick(c: &mut Cpu, player: u32, name: u32) -> Option<u32> {
    let mut guard = STATE.lock().unwrap();
    let state = guard.as_mut()?;
    if !state.booted {
        // A `SSX3_EVENT=<plugin>/<event>` boot does not tell the listeners.
        state.booted = true;
        if let (Ok(want), Some(table)) = (std::env::var("SSX3_EVENT"), state.table.as_ref()) {
            let catalog = ssx3_game::plugin_host::catalog();
            state.event = catalog.events.iter().find(|e| e.id == want).and_then(|e| table.course_of_world(&e.world));
        }
    }
    let asked = if name == 0 { String::new() } else { guest_string(c, name, 32) };
    let event = if ssx3_game::event_boot::plugin_event_active() { state.event } else { None };
    // A forced course wins; `all` and `mix` leave a Tricky course its songs.
    let course = match (state.forced, event) {
        (Some(Songs::Course(i)), _) => Some(Songs::Course(i)),
        (_, Some(i)) => Some(Songs::Course(i)),
        (forced, None) => forced,
    };
    let table = state.table.as_ref()?;
    let count = c.lw(player + SONG_COUNT) as u32;
    // A start by name is a song the game wants as such (a menu, a peak's
    // theme): only the playlist's turn is ours.
    let picked = course.filter(|_| asked.is_empty()).and_then(|songs| {
        if count != table.base + table.added {
            return None; // not the song list the importer wrote
        }
        if songs == Songs::Mix {
            let enabled = c.lw(player + ENABLED_SONGS) as u32;
            if !table.mix_turn(enabled, c.cycles as u64 ^ ((state.turn as u64) << 40)) {
                return None; // the game's own turn
            }
        }
        if !state.seeded {
            state.seeded = true;
            state.turn = (c.cycles as usize) % table.song(songs, 0).0;
        }
        let (_, song) = table.song(songs, state.turn);
        state.turn += 1;
        Some(song)
    });
    // A start by name is the menu's or a peak's own music: the ride is over.
    let named = !asked.is_empty();
    state.picked = picked.is_some();
    state.player = player;
    #[cfg(tricky_voices)]
    if named {
        sounds::silence();
    }
    let _ = named;
    if state.log {
        let current = c.lw(player + CURRENT_SONG) as u32;
        let to = picked.map(|s| format!(" -> song {s} ({})", guest_string(c, player + SONG_NAMES + 11 * s, 11)));
        eprintln!("[tricky-music] start song {asked:?} (current {current} of {count}){}", to.unwrap_or_default());
    }
    picked
}

fn start_song(c: &mut Cpu) {
    let player = c.g[A0][0] as u32;
    let name = c.g[A1][0] as u32;
    if let Some(song) = pick(c, player, name) {
        c.sw(player + CURRENT_SONG, u64::from(song));
    }
    PREV.call(c);
    // Whoever chose it (the playlist can hold the added songs too): is the
    // song that now plays one of ours?
    let current = c.lw(player + CURRENT_SONG) as u32;
    if let Some(state) = STATE.lock().unwrap().as_mut() {
        let ours = state.table.as_ref().is_some_and(|t| (t.base..t.base + t.added).contains(&current));
        state.song = ours.then_some(current);
        if state.log && ours && !state.picked {
            eprintln!("[tricky-music] the game's own choice: song {current} ({})", guest_string(c, player + SONG_NAMES + 11 * current, 11));
        }
    }
}

struct TrickyMusic;

impl Plugin for TrickyMusic {
    fn id(&self) -> &str {
        "tricky-music"
    }

    fn install(&self, hooks: &mut Hooks<'_>) -> Result<(), HookError> {
        configure();
        ssx3_game::plugin_host::add_event_listener(ssx3_game::plugin_host::EventListener {
            started: event_started,
            ended: event_ended,
        });
        hooks.chain(START_SONG, start_song, &PREV)?;
        let table = STATE.lock().unwrap().as_ref().and_then(|s| s.table.as_ref().map(|t| (t.base, t.added)));
        if let Some((base, added)) = table {
            playlist::install(hooks, base, added)?;
        }
        #[cfg(tricky_voices)]
        sounds::install(hooks)?;
        Ok(())
    }
}

/// What `ssx3 plugins build` links in.
pub fn plugin() -> Box<dyn Plugin> {
    Box::new(TrickyMusic)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = "songs 45 19\nGARI 48 51 52\nMERQUERY 54 50 62\nUNTRACKED 59\n";

    #[test]
    fn the_table_is_read() {
        let t = Table::parse(MAP).unwrap();
        assert_eq!((t.base, t.added), (45, 19));
        assert_eq!(t.courses[0], ("GARI".to_string(), vec![48, 51, 52]));
    }

    #[test]
    fn a_song_outside_the_added_ones_is_refused() {
        assert_eq!(Table::parse("songs 45 19\nGARI 44\n"), None);
        assert_eq!(Table::parse("songs 45 19\nGARI 64\n"), None);
        assert_eq!(Table::parse("songs 45 19\nGARI\n"), None);
        assert_eq!(Table::parse("GARI 48\n"), None);
    }

    #[test]
    fn all_goes_through_every_added_song() {
        let t = Table::parse(MAP).unwrap();
        assert_eq!(t.forced("ALL"), Some(Songs::All));
        assert_eq!(t.forced("gari"), Some(Songs::Course(0)));
        assert_eq!(t.forced("nowhere"), None);
        assert_eq!(t.song(Songs::All, 0), (19, 45));
        assert_eq!(t.song(Songs::All, 18), (19, 63));
        assert_eq!(t.song(Songs::All, 19), (19, 45));
        assert_eq!(t.song(Songs::Course(0), 4), (3, 51));
    }

    #[test]
    fn mix_shares_the_turns_by_the_number_of_songs() {
        let t = Table::parse(MAP).unwrap();
        assert_eq!(t.forced("mix"), Some(Songs::Mix));
        let ours = (0..5400u64).filter(|&r| t.mix_turn(35, r * 7919)).count();
        assert!((1700..2100).contains(&ours), "{ours} of 5400, want about 19 in 54");
        // an empty playlist still leaves the game a turn
        assert!((0..200u64).any(|r| !t.mix_turn(0, r)));
    }

    #[test]
    fn worlds_of_the_courses_plugin_name_their_course() {
        let t = Table::parse(MAP).unwrap();
        assert_eq!(t.course_of_world("TR_GARI_R"), Some(0));
        assert_eq!(t.course_of_world("tr_gari_f"), Some(0));
        assert_eq!(t.course_of_world("TR_MERQUER_R"), Some(1));
        assert_eq!(t.course_of_world("TR_UNTRACK_R"), Some(2));
        assert_eq!(t.course_of_world("snowjam"), None);
        assert_eq!(t.course_of_world("TR__R"), None);
    }
}
