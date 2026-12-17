//! Best times and high scores for plugin courses.
//!
//! A plugin event runs on a game event (its template), and the engine keeps
//! its results off the memory card (`career_guard`, "Career and saves" in
//! ssx3-decomp's docs/plugins.md): without that, a run on a plugin course
//! would land in the template's record table. So nothing remembers them.
//!
//! This plugin does: when a human rider finishes a plugin event, the time
//! (races) and the score go into a file of their own beside the memory card,
//! `<card>.tricky-records.tsv`, one line per event and rider (`records.rs`). The card is never touched. The game does not show these
//! records; whoever starts the game can (s2X3 does).
//!
//! The game's own events are kept the same way, as `ssx3/<course code>:<event>`
//! (`ssx3/ARA1:0`): the game has its records on the memory card, but nothing
//! outside the game reads them there, so the file is where a launcher finds
//! them. Only runs finished with this plugin loaded are in it.
//!
//! Hooks, both wrapping the engine's guard, which leaves the game's function
//! out for plugin events:
//!
//! | function | what is read |
//! | --- | --- |
//! | `BEScoreInt_SubmitRaceResult(self, rider, stats, score)` 0x154ab8 | the rider's race stats: the clock at +0x6c, the countdown at +0x60, the score at +0x9c |
//! | `BEScoreInt_SubmitPlacement(self, rider, place, score)` 0x154ee8 | the place |
//!
//! The game calls them for a normal race only, not for a replay.
//! `SSX3_TRICKY_RECORDS_LOG=1` prints what they were handed.

pub mod records;

use std::path::PathBuf;
use std::sync::Mutex;

use ssx3_game::call::call_ptr;
use ssx3_plugin::manifest::Kind;
use ssx3_plugin::reg::{A0, A1, A2, RA, V0};
use ssx3_plugin::{Cpu, HookError, Hooks, Plugin, Prev};

use records::{Record, Run};

const SUBMIT_RACE_RESULT: u32 = 0x0015_4ab8;
const SUBMIT_PLACEMENT: u32 = 0x0015_4ee8;
/// `(rider)`: 0 or 1 for the two players, more for the game's riders.
const GET_RIDER_PROFILE: u32 = 0x0014_a0e0;
const GET_HUMAN_RIDER: u32 = 0x0014_6e98;
const GET_CHARACTER: u32 = 0x0014_7398;

/// The race stats: the rider's clock (a float, 60 a second from the start of
/// the countdown), the countdown's length in milliseconds (a float, 3333.33
/// in the races measured) and the score.
const STATS_CLOCK: u32 = 0x6c;
const STATS_COUNTDOWN: u32 = 0x60;
const STATS_SCORE: u32 = 0x9c;
/// The countdown, if the stats hold nothing sensible.
const COUNTDOWN_MS: f32 = 3333.333;

static PREV_RESULT: Prev = Prev::new();
static PREV_PLACE: Prev = Prev::new();

/// The plugin event being played: id, kind, name.
/// The event being played, as the file names it.
#[derive(Debug, Clone, PartialEq)]
struct Played {
    /// `<plugin>/<event>`, or `ssx3/<course code>:<event>` for the game's own.
    id: String,
    kind: &'static str,
    name: String,
    discipline: String,
}

static EVENT: Mutex<Option<Played>> = Mutex::new(None);

fn logging() -> bool {
    std::env::var_os("SSX3_TRICKY_RECORDS_LOG").is_some()
}

fn of(e: &ssx3_plugin::catalog::Event) -> Played {
    let name = e.name.clone().unwrap_or_else(|| e.id.rsplit('/').next().unwrap_or(&e.id).to_string());
    let kind = match e.kind {
        Kind::Race => "race",
        Kind::Freestyle => "freestyle",
    };
    Played { id: e.id.clone(), kind, name, discipline: String::new() }
}

fn event_started(_: &mut Cpu, event: &ssx3_plugin::catalog::Event, _: u32) -> ssx3_game::call::Flow {
    *EVENT.lock().unwrap() = Some(of(event));
    Ok(())
}

fn event_ended(_: &mut Cpu) {
    *EVENT.lock().unwrap() = None;
}

/// The game's course records (100 bytes each): the name at +4, the course
/// code at +0x34 (`event_boot`).
const COURSES: u32 = 0x0043_d950;
const COURSE_COUNT: u32 = 17;
/// The race being set up or played (`BENewRaceInt`): the course's index, the
/// event type and the event.
const RACE_TRACK: u32 = 0x0053_5c08;
const RACE_EVENT_TYPE: u32 = 0x0053_5c10;
const RACE_EVENT: u32 = 0x0053_5c12;

fn text(c: &mut Cpu, at: u32, limit: u32) -> String {
    (0..limit).map(|i| c.lb(at + i) as u8).take_while(|&b| b != 0).map(char::from).collect::<String>().trim().to_string()
}

/// The event types of the event select tables (`SSX3_EVENT=list`): what
/// counts (the time or the score) and what the game calls them.
pub fn event_type(kind: u8) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        0 => ("race", "Race"),
        1 => ("freestyle", "Slopestyle"),
        2 => ("freestyle", "Big Air"),
        3 => ("freestyle", "Super Pipe"),
        5 => ("race", "Backcountry race"),
        6 => ("freestyle", "Backcountry freestyle"),
        _ => return None,
    })
}

/// One of the game's own events, from the race interface's state. `None`
/// for an event type the event select tables do not have (free ride, the
/// career's challenges): those have no time or score to compare.
fn native(c: &mut Cpu) -> Option<Played> {
    let track = c.lw(RACE_TRACK) as u32;
    if track >= COURSE_COUNT {
        return None;
    }
    let (kind, discipline) = event_type(c.lb(RACE_EVENT_TYPE) as u8)?;
    let event = c.lb(RACE_EVENT) as u8;
    let record = COURSES + track * 100;
    let code = text(c, record + 0x34, 4);
    let name = text(c, record + 4, 48);
    if code.is_empty() {
        return None;
    }
    Some(Played {
        id: format!("ssx3/{code}:{event}"),
        kind,
        name: if name.is_empty() { code } else { name },
        discipline: discipline.into(),
    })
}

/// The event being played: a plugin's, or one of the game's own.
fn current(c: &mut Cpu) -> Option<Played> {
    if !ssx3_game::event_boot::plugin_event_active() {
        return native(c);
    }
    if let Some(e) = EVENT.lock().unwrap().clone() {
        return Some(e);
    }
    // A `SSX3_EVENT=<plugin>/<event>` boot does not tell the listeners.
    let want = std::env::var("SSX3_EVENT").ok()?;
    ssx3_game::plugin_host::catalog().event(&want).map(of)
}

/// The records file for the memory card in use: beside it, under its name.
pub fn file() -> Option<PathBuf> {
    let card = ssx3_core::platform_paths::memory_card();
    let text = card.to_string_lossy();
    if text.is_empty() || text == "none" {
        return None;
    }
    Some(card.with_extension("tricky-records.tsv"))
}

fn read(path: &std::path::Path) -> Vec<Record> {
    std::fs::read_to_string(path).map(|t| records::parse(&t)).unwrap_or_default()
}

/// Written beside and moved over: a crash leaves the old file.
fn write(path: &std::path::Path, all: &[Record]) -> std::io::Result<()> {
    let part = path.with_extension("tsv.part");
    std::fs::write(&part, records::format(all))?;
    std::fs::rename(&part, path)
}

fn change(what: impl FnOnce(&mut Vec<Record>) -> String) {
    let Some(path) = file() else {
        eprintln!("[tricky-records] no memory card file: nothing kept");
        return;
    };
    let mut all = read(&path);
    let said = what(&mut all);
    match write(&path, &all) {
        Ok(()) => eprintln!("[tricky-records] {said} ({})", path.display()),
        Err(e) => eprintln!("[tricky-records] {said}, but {} could not be written: {e}", path.display()),
    }
}

/// Call a game function with (`a0`, `a1`) and put back everything the
/// caller set up. `None`: the call unwound, nothing more may run here.
fn ask(c: &mut Cpu, function: u32, a0: u32, a1: u32) -> Option<u32> {
    let saved: Vec<u64> = (0..32).map(|i| c.g[i][0]).collect();
    let ra = saved[RA] as u32;
    c.g[A0][0] = u64::from(a0);
    c.g[A1][0] = u64::from(a1);
    if call_ptr(c, function, ra).is_err() {
        return None;
    }
    let answer = c.g[V0][0] as u32;
    for (i, v) in saved.iter().enumerate() {
        c.g[i][0] = *v;
    }
    Some(answer)
}

/// Is `rider` one of the players?
fn human(c: &mut Cpu, rider: u32) -> Option<bool> {
    ask(c, GET_RIDER_PROFILE, rider, 0).map(|profile| profile < 2)
}

/// A character's name ("Kaori"); "rider 12" for one the list does not have.
pub fn rider_name(character: u32) -> String {
    match ssx3_game::event_boot::RIDERS.get(character as usize) {
        Some(name) => {
            let mut letters = name.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        }
        None => format!("rider {character}"),
    }
}

/// The first player's character (`BENewPlayerInt_GetHumanRider`, then
/// `BENewPlayerInt_GetCharacter`; neither reads its `this`). Empty when the
/// game names none.
fn rider(c: &mut Cpu) -> Option<String> {
    let player = ask(c, GET_HUMAN_RIDER, 0, 0)?;
    if player > 5 {
        return Some(String::new());
    }
    let character = ask(c, GET_CHARACTER, 0, player)? as u8 as i8;
    Some(if character < 0 { String::new() } else { rider_name(character as u32) })
}

fn float(c: &mut Cpu, at: u32) -> f32 {
    f32::from_bits(c.lw(at) as u32)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn race_result(c: &mut Cpu) {
    let (rider_index, stats) = (c.g[A1][0] as u32, c.g[A2][0] as u32);
    let event = current(c);
    if logging() {
        let (clock, countdown, score) = (float(c, stats + STATS_CLOCK), float(c, stats + STATS_COUNTDOWN), c.lw(stats + STATS_SCORE) as u32);
        eprintln!("[tricky-records] result of rider {rider_index}: clock {clock} countdown {countdown} score {score} event {event:?}");
    }
    if let Some(played) = event {
        match human(c, rider_index) {
            None => return,
            Some(false) => {}
            Some(true) => {
                let Some(rider) = rider(c) else { return };
                let countdown = float(c, stats + STATS_COUNTDOWN);
                let countdown = if (1000.0..10_000.0).contains(&countdown) { countdown } else { COUNTDOWN_MS };
                let time_ms = match played.kind {
                    "race" => records::race_time_ms(float(c, stats + STATS_CLOCK), countdown),
                    _ => None,
                };
                let score = c.lw(stats + STATS_SCORE) as u32;
                let id = played.id.clone();
                let run = Run {
                    event: played.id,
                    kind: played.kind.into(),
                    name: played.name,
                    time_ms,
                    score: (score <= i32::MAX as u32).then_some(score),
                    when: now(),
                    discipline: played.discipline,
                    rider,
                };
                change(|all| {
                    let improved = records::add(all, &run);
                    let time = run.time_ms.map(records::clock).unwrap_or_else(|| "-".into());
                    format!(
                        "{id}: {} time {time}{}, score {}{}",
                        if run.rider.is_empty() { "?" } else { &run.rider },
                        if improved.time { " (best)" } else { "" },
                        run.score.map(|s| s.to_string()).unwrap_or_else(|| "-".into()),
                        if improved.score { " (best)" } else { "" },
                    )
                });
            }
        }
    }
    PREV_RESULT.call(c);
}

fn placement(c: &mut Cpu) {
    let (rider_index, place) = (c.g[A1][0] as u32, c.g[A2][0] as u32);
    let event = current(c);
    if logging() {
        eprintln!("[tricky-records] place of rider {rider_index}: {place} event {event:?}");
    }
    if let Some(played) = event {
        let id = played.id;
        match human(c, rider_index) {
            None => return,
            Some(true) => {
                let Some(rider) = rider(c) else { return };
                change(|all| {
                    let better = records::place(all, &id, &rider, place + PLACE_BASE);
                    format!("{id}: {rider} place {}{}", place + PLACE_BASE, if better { " (best)" } else { "" })
                })
            }
            Some(false) => {}
        }
    }
    PREV_PLACE.call(c);
}

/// The game counts places from here; the file counts from 1.
const PLACE_BASE: u32 = 1;

struct TrickyRecords;

impl Plugin for TrickyRecords {
    fn id(&self) -> &str {
        "tricky-records"
    }

    fn install(&self, hooks: &mut Hooks<'_>) -> Result<(), HookError> {
        ssx3_game::plugin_host::add_event_listener(ssx3_game::plugin_host::EventListener {
            started: event_started,
            ended: event_ended,
        });
        hooks.chain(SUBMIT_RACE_RESULT, race_result, &PREV_RESULT)?;
        hooks.chain(SUBMIT_PLACEMENT, placement, &PREV_PLACE)
    }
}

/// What `ssx3 plugins build` links in.
pub fn plugin() -> Box<dyn Plugin> {
    Box::new(TrickyRecords)
}
