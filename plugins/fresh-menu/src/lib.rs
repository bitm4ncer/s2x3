//! The part of the fresher menu colours that is not in a layout file.
//!
//! The pause menu colours its rows in code: its screen
//! (`OVScreenPauseFreeride`, 0x1f8168..0x1f9150, shared by all pause
//! modes) calls `UIObject_SetColor` (0x3a4af8, `*(self + 0x1c) = *colour`)
//! with black for a row and white for the selected one. A colour is 16
//! bytes: alpha, red, green, blue as floats, 0..1.
//!
//! Here the rows are white and the selected one is orange: after the
//! game's call, when it came from the pause screen, black is replaced by
//! white and white by orange.
//!
//! `SSX3_FRESH_MENU_ROWS=0` leaves the rows alone. `SSX3_FRESH_MENU_LOG=1`
//! prints each such call, `=all` every colour the game sets on an object.
//!
//! The layouts' colours are files (prepare/prepare.py writes one set per
//! choice of parts); which set is served is chosen outside, with
//! `SSX3_DATA_OVERLAY_DIR=<cache>/variants/<name>`. The rows of the pause
//! menu's own lists (Audio, Options, ...) are in those files too: the `r`
//! in a variant's name.

use ssx3_plugin::{Cpu, HookError, Hooks, Plugin, Prev};

const UI_OBJECT_SET_COLOR: u32 = 0x003a_4af8;
/// Where `UIObject_SetColor` keeps the colour in the object.
const OBJECT_COLOUR: u32 = 0x1c;
/// The pause screen's code: `OVScreenPauseFreeride_Init` up to the next class.
const PAUSE_SCREEN: std::ops::Range<u32> = 0x001f_8168..0x001f_9150;

/// Alpha, red, green, blue.
pub type Colour = [f32; 4];
pub const ROW: Colour = [1.0, 1.0, 1.0, 1.0];
pub const SELECTED: Colour = [1.0, 1.0, 0.48, 0.0];

static PREV: Prev = Prev::new();

/// What a pause menu row gets in place of the game's colour: the game's
/// black (a row) and white (the selected row) are replaced, anything else
/// (a greyed-out row, say) is left.
pub fn row_colour(game: Colour) -> Option<Colour> {
    let [_, r, g, b] = game;
    if r == 0.0 && g == 0.0 && b == 0.0 {
        Some([game[0], ROW[1], ROW[2], ROW[3]])
    } else if r == 1.0 && g == 1.0 && b == 1.0 {
        Some([game[0], SELECTED[1], SELECTED[2], SELECTED[3]])
    } else {
        None
    }
}

/// `SSX3_FRESH_MENU_ROWS=0` (or `off`) leaves the rows as the game has them.
pub fn rows_wanted(setting: Option<&str>) -> bool {
    !matches!(setting.map(str::trim), Some("0" | "off" | "false"))
}

fn read(c: &mut Cpu, at: u32) -> Colour {
    [0, 4, 8, 12].map(|o| f32::from_bits(c.lw(at + o) as u32))
}

fn write(c: &mut Cpu, at: u32, colour: Colour) {
    for (i, v) in colour.iter().enumerate() {
        c.sw(at + 4 * i as u32, u64::from(v.to_bits()));
    }
}

fn set_colour(c: &mut Cpu) {
    let (object, from) = (c.g[4][0] as u32, c.g[31][0] as u32);
    PREV.call(c);
    if std::env::var("SSX3_FRESH_MENU_LOG").as_deref() == Ok("all") {
        let game = read(c, object + OBJECT_COLOUR);
        eprintln!("[fresh-menu] set colour from {from:#x}: {game:?}");
    }
    if !PAUSE_SCREEN.contains(&from) {
        return;
    }
    let game = read(c, object + OBJECT_COLOUR);
    let new = row_colour(game);
    if std::env::var_os("SSX3_FRESH_MENU_LOG").is_some() {
        eprintln!("[fresh-menu] pause row {object:#x} from {from:#x}: {game:?} -> {new:?}");
    }
    if let Some(new) = new {
        write(c, object + OBJECT_COLOUR, new);
    }
}

struct FreshMenu;

impl Plugin for FreshMenu {
    fn id(&self) -> &str {
        "fresh-menu"
    }

    fn install(&self, hooks: &mut Hooks<'_>) -> Result<(), HookError> {
        if !rows_wanted(std::env::var("SSX3_FRESH_MENU_ROWS").ok().as_deref()) {
            return Ok(());
        }
        hooks.chain(UI_OBJECT_SET_COLOR, set_colour, &PREV)
    }
}

/// What `ssx3 plugins build` links in.
pub fn plugin() -> Box<dyn Plugin> {
    Box::new(FreshMenu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_turn_white_and_the_selected_one_orange() {
        assert_eq!(row_colour([1.0, 0.0, 0.0, 0.0]), Some([1.0, 1.0, 1.0, 1.0]));
        assert_eq!(row_colour([1.0, 1.0, 1.0, 1.0]), Some(SELECTED));
        // the game's alpha is kept, other colours are left alone
        assert_eq!(row_colour([0.5, 0.0, 0.0, 0.0]), Some([0.5, 1.0, 1.0, 1.0]));
        assert_eq!(row_colour([1.0, 0.5, 0.5, 0.5]), None);
        assert!(rows_wanted(None) && rows_wanted(Some("1")) && rows_wanted(Some("")));
        assert!(!rows_wanted(Some("0")) && !rows_wanted(Some(" off ")));
    }
}
