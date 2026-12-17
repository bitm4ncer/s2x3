//! Custom boards: boards made in the s2X3 launcher's board editor, added to
//! SSX 3's gear database as new entries and made owned and equippable.
//!
//! The prepare step writes a gear database with one new entry per custom
//! board and rider, appended after each rider's last entry, and an archive
//! with the boards' textures; both are served through this plugin's overlay.
//! This code fixes up what the game keeps per profile:
//!
//! * **Owned.** The game's gear state per profile and rider (from
//!   `BE_InitCharProfileBoltMap`, 0x151a88): `+0x288` a map from gear id to
//!   slot (`i16`, -1 none), `+0x28c` the slot count, `+0x290` 525 slots of
//!   (`u16` id, `u16` flags). Flag 2 is owned (`BE_SetCharProfileBoltOwned`),
//!   0x10 equipped. A custom board's slot gets its id and flag 2.
//! * **The memory card stays the game's own.** The card keeps the slots by
//!   position, and the game maps ids to positions from the database at boot.
//!   Custom entries come after all of a rider's own entries, so every own
//!   entry keeps its position. The slot count is raised to the rider's full
//!   database count (the game keeps the card's), so the custom slots are
//!   listed; a card with the larger count loads in the game without this
//!   plugin too (tested).
//! * **Saving.** A card never stores a custom board as equipped: while the
//!   profile is written (`BESaveInt_BuildProfileSave`, 0x152950) the rider's
//!   first own board stands in, and marks (flags 0x8000 / 0x4000, unused by
//!   the game) let loading (`BESaveInt_LoadProfileSave`, 0x152de0) put the
//!   custom board back. Without this plugin the card shows the stand-in.
//! * **Shifted slots.** Designs come and go, so a custom slot can hold
//!   another custom id than before. Such a slot starts over: owned, nothing
//!   else, so no board inherits another one's state.
//! * **One board at a time.** The game treats a rider's boards (children of
//!   gear id 190) as one contiguous run of entries. Custom entries are outside
//!   that run, so equipping any board takes custom boards off
//!   (`BE_SetCharProfileBoltEquipped`, 0x151c90), and the checks that a board
//!   is equipped (`BE_EnsureDefaultBoltsEquipped` 0x1521f0,
//!   `BE_ValidateExclusiveBolts` 0x1520e8) count an equipped custom board.
//!
//! Which ids are custom: every id from `first` (the database's id count
//! before the boards were added) on; `first` is in `boards.txt` of the
//! plugin's content (`first=<n>`), or `SSX3_CUSTOM_BOARDS_FROM`.

use std::sync::OnceLock;

use ssx3_plugin::{Cpu, HookError, Hooks, Plugin, Prev};

/// The gear database object (`Bolts_GetDB`).
const DB: u32 = 0x004a_6750;
const PROFILES: u32 = 0x004a_6ca8;
const PROFILE: u32 = 0x9b50;
const RIDER: u32 = 0xf88;
const RIDERS: u32 = 10;
const ENTRY: u32 = 0x38;
const BOARD_PARENT: i16 = 190;
const BOARD_CATEGORY: u64 = 4;
const OWNED: u64 = 2;
const EQUIPPED: u64 = 0x10;

const COUNT_AVAILABLE: u32 = 0x0014_b2f8;
const GET_AVAILABLE: u32 = 0x0014_b378;
const COLLECT_BY_GROUP: u32 = 0x0014_d7e8;
const DISPATCH_CATEGORY: u32 = 0x0014_b700;
const SET_PROFILE_EQUIPPED: u32 = 0x0015_1c90;
const ENSURE_DEFAULT: u32 = 0x0015_21f0;
const VALIDATE_EXCLUSIVE: u32 = 0x0015_20e8;
const BUILD_PROFILE_SAVE: u32 = 0x0015_2950;
const LOAD_PROFILE_SAVE: u32 = 0x0015_2de0;
/// The game's own "equipped as saved" flag (`BEBoltInt_SaveEquipFlags`).
const SAVED_EQUIPPED: u64 = 0x4;
/// Marks, in the saved card only: a custom board that was equipped, and the
/// own board standing in for it. The game uses flag bits up to 0x20.
const MARK_CUSTOM: u64 = 0x8000;
const MARK_STAND_IN: u64 = 0x4000;

static COUNT_PREV: Prev = Prev::new();
static GET_PREV: Prev = Prev::new();
static COLLECT_PREV: Prev = Prev::new();
static DISPATCH_PREV: Prev = Prev::new();
static EQUIP_PREV: Prev = Prev::new();
static ENSURE_PREV: Prev = Prev::new();
static VALIDATE_PREV: Prev = Prev::new();
static BUILD_PREV: Prev = Prev::new();
static LOAD_PREV: Prev = Prev::new();

fn log_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SSX3_CUSTOM_BOARDS_LOG").is_some())
}

/// `first=<n>` from the content file.
fn parse_first(text: &str) -> Option<u32> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("first="))
        .find_map(|v| v.trim().parse().ok())
}

/// The plugin's content folder (the parent of its overlay).
fn content() -> Option<std::path::PathBuf> {
    ssx3_game::plugin_host::overlays()
        .iter()
        .find(|p| {
            p.parent()
                .and_then(|d| d.file_name())
                .is_some_and(|n| n == "custom-boards")
        })
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

fn first_custom() -> Option<u32> {
    static FIRST: OnceLock<Option<u32>> = OnceLock::new();
    *FIRST.get_or_init(|| {
        if let Some(v) = std::env::var("SSX3_CUSTOM_BOARDS_FROM")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            return Some(v);
        }
        parse_first(&std::fs::read_to_string(content()?.join("boards.txt")).ok()?)
    })
}

/// The database entry of `id` for `char`, or 0: through the database's id
/// map when it has one, else by a search of the rider's entries (as
/// `Bolts_FindBoltIndex`, 0x14d448, does).
fn entry(c: &mut Cpu, char: u32, id: u32) -> u32 {
    let base = c.lw(DB + 4) as u32;
    let map = c.lw(DB + 0x4dc + char * 4) as u32;
    if map != 0 {
        let idx = c.lh(map + id * 2) as i16;
        return if idx < 0 {
            0
        } else {
            base + idx as u32 * ENTRY
        };
    }
    let (start, count, _) = char_entries(c, char);
    (start..start + count)
        .map(|i| base + i * ENTRY)
        .find(|&e| c.lhu(e + 4) as u32 == id)
        .unwrap_or(0)
}

fn is_board(c: &mut Cpu, e: u32) -> bool {
    e != 0 && c.lbu(e + 3) == BOARD_CATEGORY && c.lh(e + 6) as i16 == BOARD_PARENT
}

/// The entries of `char` in the database: (first index, count, base).
fn char_entries(c: &mut Cpu, char: u32) -> (u32, u32, u32) {
    let start = c.lw(DB + 0xa4 + char * 4) as u32;
    let count = c.lw(DB + 0x2c + char * 4) as u32;
    (start, count, c.lw(DB + 4) as u32)
}

/// The custom board ids `char` has (its entries with an id from `first`).
fn custom_boards(c: &mut Cpu, char: u32, first: u32) -> Vec<u32> {
    let (start, count, base) = char_entries(c, char);
    let mut out = Vec::new();
    for i in start..start + count {
        let e = base + i * ENTRY;
        let id = c.lhu(e + 4) as u32;
        if id >= first && is_board(c, e) {
            out.push(id);
        }
    }
    out
}

/// The slot address of `id` in the profile rider at `base`, or 0.
fn slot(c: &mut Cpu, base: u32, id: u32) -> u32 {
    let map = c.lw(base + 0x288) as u32;
    if map == 0 {
        return 0;
    }
    let s = c.lh(map + id * 2) as i16;
    if s < 0 {
        return 0;
    }
    base + 0x290 + s as u32 * 4
}

fn char_of(c: &mut Cpu, base: u32) -> u32 {
    c.lbu(base + 0xbc0) as u32
}

/// Custom boards: their slot has their id and is owned, and the slot count
/// covers them.
fn ensure_slots(c: &mut Cpu) {
    let Some(first) = first_custom() else { return };
    for p in 0..3 {
        for r in 0..RIDERS {
            let base = PROFILES + p * PROFILE + r * RIDER;
            if c.lw(base + 0x288) == 0 {
                continue;
            }
            let char = char_of(c, base);
            if char >= 30 {
                continue;
            }
            let customs = custom_boards(c, char, first);
            if customs.is_empty() {
                continue;
            }
            let full = char_entries(c, char).1;
            if c.lw(base + 0x28c) as u32 != full {
                c.sw(base + 0x28c, u64::from(full));
            }
            for id in customs {
                let at = slot(c, base, id);
                if at == 0 {
                    continue;
                }
                let flags = c.lhu(at + 2);
                if c.lhu(at) as u32 != id {
                    // Another board's slot before: start over.
                    c.sh(at, u64::from(id));
                    c.sh(at + 2, OWNED);
                    if log_on() {
                        eprintln!(
                            "[custom-boards] profile {p} rider {r}: board {id} new in its slot"
                        );
                    }
                } else if flags & OWNED == 0 {
                    c.sh(at + 2, flags | OWNED);
                    if log_on() {
                        eprintln!("[custom-boards] profile {p} rider {r}: board {id} owned");
                    }
                }
            }
        }
    }
}

/// Whether the profile rider at `base` has a custom board equipped.
fn custom_equipped(c: &mut Cpu, base: u32) -> bool {
    let Some(first) = first_custom() else {
        return false;
    };
    let char = char_of(c, base);
    custom_boards(c, char, first).into_iter().any(|id| {
        let at = slot(c, base, id);
        at != 0 && c.lhu(at + 2) & EQUIPPED != 0
    })
}

fn unequip_customs(c: &mut Cpu, base: u32, except: u32) {
    let Some(first) = first_custom() else { return };
    let char = char_of(c, base);
    for id in custom_boards(c, char, first) {
        let at = slot(c, base, id);
        if id == except || at == 0 {
            continue;
        }
        let f = c.lhu(at + 2);
        if f & EQUIPPED != 0 {
            c.sh(at + 2, f & !EQUIPPED);
            if log_on() {
                eprintln!("[custom-boards] board {id} taken off");
            }
        }
    }
}

/// `BE_SetCharProfileBoltEquipped(profile rider, id, on)`.
fn set_profile_equipped(c: &mut Cpu) {
    let (base, id, on) = (c.g[4][0] as u32, c.g[5][0] as u32, c.g[6][0] != 0);
    if on && first_custom().is_some() {
        let char = char_of(c, base);
        let e = entry(c, char, id);
        if is_board(c, e) {
            unequip_customs(c, base, id);
        }
    }
    EQUIP_PREV.call(c);
    if log_on() && id >= first_custom().unwrap_or(u32::MAX) {
        eprintln!("[custom-boards] equip {id} on={on} -> {}", c.g[2][0] as i32);
    }
}

/// Runs `prev` with the rider's first own board marked equipped while a
/// custom board is, so the game's "a board is equipped" checks see one.
fn with_stand_in(c: &mut Cpu, prev: &Prev) {
    let base = c.g[4][0] as u32;
    let mut stand_in = 0;
    if custom_equipped(c, base) {
        let char = char_of(c, base);
        let (start, count, entries) = char_entries(c, char);
        if let Some(e) = (start..start + count)
            .map(|i| entries + i * ENTRY)
            .find(|&e| is_board(c, e))
        {
            let id = c.lhu(e + 4) as u32;
            let at = slot(c, base, id);
            if at != 0 && c.lhu(at + 2) & EQUIPPED == 0 {
                stand_in = at;
            }
        }
    }
    if stand_in == 0 {
        prev.call(c);
        return;
    }
    let f = c.lhu(stand_in + 2);
    c.sh(stand_in + 2, f | EQUIPPED);
    prev.call(c);
    let f = c.lhu(stand_in + 2);
    c.sh(stand_in + 2, f & !EQUIPPED);
}

fn ensure_default(c: &mut Cpu) {
    with_stand_in(c, &ENSURE_PREV);
}

fn validate_exclusive(c: &mut Cpu) {
    with_stand_in(c, &VALIDATE_PREV);
}

/// Every loaded profile rider: (base, char).
fn riders(c: &mut Cpu) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for p in 0..3 {
        for r in 0..RIDERS {
            let base = PROFILES + p * PROFILE + r * RIDER;
            if c.lw(base + 0x288) == 0 {
                continue;
            }
            let char = char_of(c, base);
            if char < 30 {
                out.push((base, char));
            }
        }
    }
    out
}

/// The slot of the rider's first own board (the one that stands in).
fn first_own_board_slot(c: &mut Cpu, base: u32, char: u32) -> u32 {
    let (start, count, entries) = char_entries(c, char);
    let first = first_custom().unwrap_or(u32::MAX);
    for i in start..start + count {
        let e = entries + i * ENTRY;
        let id = c.lhu(e + 4) as u32;
        if id < first && is_board(c, e) {
            return slot(c, base, id);
        }
    }
    0
}

fn set_flags(c: &mut Cpu, at: u32, on: u64, off: u64) {
    let f = c.lhu(at + 2);
    c.sh(at + 2, (f | on) & !off);
}

/// Saving: the card gets an own board equipped in place of a custom one, so
/// it loads in the game without this plugin; marks let it be swapped back.
fn build_profile_save(c: &mut Cpu) {
    let Some(first) = first_custom() else {
        BUILD_PREV.call(c);
        return;
    };
    let mut swapped = Vec::new();
    for (base, char) in riders(c) {
        for id in custom_boards(c, char, first) {
            let at = slot(c, base, id);
            if at == 0 || c.lhu(at + 2) & EQUIPPED == 0 {
                continue;
            }
            let own = first_own_board_slot(c, base, char);
            if own == 0 {
                continue;
            }
            set_flags(c, at, MARK_CUSTOM, EQUIPPED | SAVED_EQUIPPED);
            set_flags(c, own, EQUIPPED | SAVED_EQUIPPED | MARK_STAND_IN, 0);
            swapped.push((at, own));
        }
    }
    BUILD_PREV.call(c);
    for (at, own) in swapped {
        set_flags(c, at, EQUIPPED | SAVED_EQUIPPED, MARK_CUSTOM);
        set_flags(c, own, 0, EQUIPPED | SAVED_EQUIPPED | MARK_STAND_IN);
    }
}

/// Loading: a custom board that was equipped is equipped again, unless the
/// stand-in was changed in the meantime (in the game without this plugin).
fn load_profile_save(c: &mut Cpu) {
    LOAD_PREV.call(c);
    let Some(first) = first_custom() else { return };
    for (base, char) in riders(c) {
        let own = first_own_board_slot(c, base, char);
        let stand_in_kept = own != 0 && {
            let f = c.lhu(own + 2);
            f & MARK_STAND_IN != 0 && f & EQUIPPED != 0
        };
        for id in custom_boards(c, char, first) {
            let at = slot(c, base, id);
            if at == 0 || c.lhu(at + 2) & MARK_CUSTOM == 0 {
                continue;
            }
            if stand_in_kept {
                set_flags(c, at, EQUIPPED | SAVED_EQUIPPED, MARK_CUSTOM);
                set_flags(c, own, 0, EQUIPPED | SAVED_EQUIPPED);
                if log_on() {
                    eprintln!("[custom-boards] board {id} equipped again from the card");
                }
            } else {
                set_flags(c, at, 0, MARK_CUSTOM);
            }
        }
        if own != 0 {
            set_flags(c, own, 0, MARK_STAND_IN);
        }
    }
}

fn count_available(c: &mut Cpu) {
    ensure_slots(c);
    COUNT_PREV.call(c);
}

fn get_available(c: &mut Cpu) {
    ensure_slots(c);
    GET_PREV.call(c);
}

fn collect_by_group(c: &mut Cpu) {
    ensure_slots(c);
    COLLECT_PREV.call(c);
}

fn dispatch_category(c: &mut Cpu) {
    ensure_slots(c);
    DISPATCH_PREV.call(c);
}

struct CustomBoards;

impl Plugin for CustomBoards {
    fn id(&self) -> &str {
        "custom-boards"
    }

    fn install(&self, hooks: &mut Hooks<'_>) -> Result<(), HookError> {
        let Some(first) = first_custom() else {
            eprintln!("[custom-boards] no boards.txt: off");
            return Ok(());
        };
        eprintln!("[custom-boards] custom boards from id {first}");
        hooks.chain(COUNT_AVAILABLE, count_available, &COUNT_PREV)?;
        hooks.chain(GET_AVAILABLE, get_available, &GET_PREV)?;
        hooks.chain(COLLECT_BY_GROUP, collect_by_group, &COLLECT_PREV)?;
        hooks.chain(DISPATCH_CATEGORY, dispatch_category, &DISPATCH_PREV)?;
        hooks.chain(SET_PROFILE_EQUIPPED, set_profile_equipped, &EQUIP_PREV)?;
        hooks.chain(ENSURE_DEFAULT, ensure_default, &ENSURE_PREV)?;
        hooks.chain(VALIDATE_EXCLUSIVE, validate_exclusive, &VALIDATE_PREV)?;
        hooks.chain(BUILD_PROFILE_SAVE, build_profile_save, &BUILD_PREV)?;
        hooks.chain(LOAD_PROFILE_SAVE, load_profile_save, &LOAD_PREV)
    }
}

/// What `ssx3 plugins build` links in.
pub fn plugin() -> Box<dyn Plugin> {
    Box::new(CustomBoards)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_id_comes_from_the_content_file() {
        assert_eq!(parse_first("# custom boards\nfirst=910\n"), Some(910));
        assert_eq!(parse_first("first = x"), None);
        assert_eq!(parse_first(""), None);
    }
}
