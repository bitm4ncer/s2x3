//! SSX Tricky's HUD in SSX 3: the boost meter (a pole of fourteen discs
//! that light up yellow, orange and red from the bottom, a ball on top) with
//! the TRICKY letters in an arc above it, in place of SSX 3's spring meter.
//!
//! The pictures come from the user's SSX Tricky disc: the importer paints
//! them into the game's own HUD texture (`hude` of `DATA/UI/OV_1.SSH`), over
//! the spring meter's pictures, and writes where they are to `TRHUD.MAP`.
//! Here the game's four meter bars (`HUD_DrawMeterBar` for the layout
//! elements 4..7 of the race HUD) are drawn see-through, and with the last
//! of them our sprites are drawn through the game's `HUD_DrawSprite`.
//!
//! Three parts, each on its own switch: `SSX3_TRICKY_HUD_PARTS` names the
//! ones that are on by a letter each (`mlf`, all of them when it is not set).
//!
//! - `m`, the meter: the boost meter, the TRICKY letters, the ball and the
//!   pill behind a trick's points.
//! - `l`, the layout: the speed in one line with the time below it, and
//!   (with the font) the place in Tricky's yellow and proportions.
//! - `f`, the font: Tricky's font in the HUD and the menus, and the HUD's
//!   lettering ("FINISH!", "STYLE BONUS", the place's digits) written in it.
//!
//! Meter and font change the game's HUD texture, the font the two font
//! files as well. The importer writes each of them once per choice
//! (`files/` beside the overlay folder), and the chosen ones are served in
//! the game's files' place (`native_files::register_generator`).
//!
//! Without the importer's output only the layout's speed and time change.
//! `SSX3_TRICKY_HUD_LOG=1` logs every distinct meter
//! and sprite call (how this was found out), `SSX3_TRICKY_HUD_FILL=0.6`
//! `SSX3_TRICKY_HUD_LEVEL=6` and `SSX3_TRICKY_HUD_TIMER=12` write that boost,
//! that Uber level and that Uber time to the rider, to look at the meter.
//!
//! The letters follow SSX 3's Uber level, read from the rider the HUD is
//! drawn for (`uberLevel` at +0x2f4: 1 when Uber time starts, one more with
//! each Uber trick up to 10, which is "SUPER UBER" spelled out). SSX 3 spells
//! nine letters, Tricky six, and the meter has three colours: nine Uber
//! tricks are three passes over the word, two letters a trick, first yellow,
//! then orange, then red (the order of the discs, bottom to top). The whole
//! word is red exactly when SSX 3 has spelled SUPER UBER.
//!
//! The ball does what SSX Tricky's does (its HUD code at 0x1a2ff0), with
//! SSX 3's Uber timer (`uberTimer` at +0x2f0) for the Tricky timer. Without
//! Uber time it is silver and still. In Uber time it is red, and it and the
//! letters stand higher: they rise in the first 0.7 s and sink as the time
//! runs out (`lift_for`). It turns the faster the less time is left: not
//! at all with the full 20 s, fastest at the end (`turn_step`). So a ball
//! that is silver and still says: no Uber tricks now.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use ssx3_game::call::{call_ptr, Flow};
use ssx3_plugin::reg::{A0, A1, A2, A3, GP, RA, SP, T0, T1};
use ssx3_plugin::{Cpu, HookError, Hooks, Plugin, Prev};

/// `HUD_DrawMeterBar(hud, elems, elem, style, seg, colour, flags, rect_out;
/// f12 fill, f13 sx, f14 sy)`.
pub const DRAW_METER_BAR: u32 = 0x0021_d1a0;
/// `HUD_DrawSprite(a0, sprite, pos[2], size[2], scale[2] (t0), colour[4] (t1))`.
/// A sprite is `{texture handle, 1.0, 1.0, top, left, right, bottom, ..}`
/// (0x20 bytes, the edges as fractions of the texture); a colour is alpha,
/// red, green, blue with 1.0 as the picture's own.
pub const DRAW_SPRITE: u32 = 0x001f_1190;
/// The layout elements of the race HUD's meter: spring, rod, boost fill and
/// the fill's core.
const METER_ELEMS: std::ops::RangeInclusive<i8> = 4..=7;
/// The element whose fill is the rider's boost.
const BOOST_ELEM: i8 = 6;
/// `HUD_GetElemPos(elem, float out[2])`: an element's position, on a wide
/// screen slid to the edge.
const GET_ELEM_POS: u32 = 0x001e_91f8;
/// The return addresses in `cOVStateHUD1P_Render` of the meter's last bar
/// and of the sprite that is the meter's ball (drawn from the game's HUD
/// texture, the one our pictures are in).
const LAST_BAR_RA: u32 = 0x001f_0044;
/// The bar styles that are a glow over the meter.
const GLOW_STYLES: [u32; 2] = [3, 4];
const BALL_RA: u32 = 0x001e_fdb4;

/// `HUD_DrawPositionPanel`, hookable. For all its name it draws one letter
/// of "UBER" / "SUPER": the nine dim ones (mode 0), each lit one on its white
/// card (mode 2), and with the last one the red glow that pulses over the
/// meter. Tricky's letters say all of that now, so none of it is drawn.
const DRAW_POSITION_PANEL: u32 = 0x0021_ed48;
/// `HUD_DrawStretchedPanel`, and the part of the HUD's render pass (the
/// meter) that calls it.
const DRAW_STRETCHED_PANEL: u32 = 0x0021_e7e0;
const METER_GLOW_RA: (u32, u32) = (0x001e_f78c, 0x001f_019c);
/// `Rider_HandleBoostInput(rider, held, pressed)`.
const HANDLE_BOOST_INPUT: u32 = 0x0011_4130;
/// `Rider_IsHuman(rider)`: not zero for a rider a player rides.
const RIDER_IS_HUMAN: u32 = 0x0014_0bc0;
/// The rider's Uber level (an int) and boost (a float, 0..1).
const RIDER_UBER_TIMER: u32 = 0x2f0;
const RIDER_UBER_LEVEL: u32 = 0x2f4;
const RIDER_BOOST: u32 = 0x2f8;

/// A picture's place in the texture, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// `TRHUD.MAP`: the texture's size and the pictures in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas {
    size: (f32, f32),
    disc: Rect,
    ball: Rect,
    pole: Rect,
    /// The six letters unlit (silver), T to Y.
    letters: [Rect; 6],
    /// The six letters lit: Tricky's bolder pictures, grey to be coloured.
    lit: [Rect; 6],
    /// The right end of the pill behind a trick's points (not in older imports).
    pill: Option<Rect>,
}

impl Atlas {
    pub fn parse(text: &str) -> Option<Atlas> {
        let mut size = None;
        let mut found = std::collections::HashMap::new();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let Some(name) = words.next() else { continue };
            let n: Vec<f32> = words.map(|w| w.parse().ok()).collect::<Option<_>>()?;
            match (name, n.as_slice()) {
                ("atlas", [w, h]) if *w > 0.0 && *h > 0.0 => size = Some((*w, *h)),
                (_, [x, y, w, h]) => {
                    found.insert(name.to_string(), Rect { x: *x, y: *y, w: *w, h: *h });
                }
                _ => return None,
            }
        }
        let get = |name: &str| found.get(name).copied();
        Some(Atlas {
            size: size?,
            disc: get("disc")?,
            ball: get("ball")?,
            pole: get("pole")?,
            letters: [get("t")?, get("r")?, get("i")?, get("c")?, get("k")?, get("y")?],
            lit: [get("lt")?, get("lr")?, get("li")?, get("lc")?, get("lk")?, get("ly")?],
            pill: get("pill"),
        })
    }
}

/// One sprite to draw: a part of the texture at a place on the 640 wide HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub src: Rect,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    /// alpha, red, green, blue
    pub colour: [f32; 4],
}

/// The pictures are silver; these colours (alpha, red, green, blue; 1.0 is
/// the picture's own, 2.0 the most) make them Tricky's.
const SILVER: [f32; 4] = [0.85, 1.0, 1.0, 1.0];
const YELLOW: [f32; 4] = [1.0, 1.9, 1.6, 0.1];
const ORANGE: [f32; 4] = [1.0, 1.9, 0.9, 0.1];
const RED: [f32; 4] = [1.0, 1.9, 0.25, 0.2];
const DIM: [f32; 4] = [1.0, 1.05, 0.14, 0.11];

/// The discs of the meter, bottom to top: four yellow, five orange, five red.
pub const DISCS: usize = 14;
/// The meter's middle on the 640 wide HUD, and the middle of each disc from
/// the top one down (measured on a picture of SSX Tricky's HUD, then drawn
/// a little closer together to stand between SSX 3's "SUPER UBER" and its
/// icon below the meter).
const CENTRE_X: f32 = 572.0;
const DISC_Y: [f32; DISCS] = [
    172.0, 186.5, 201.0, 215.5, 230.0, 252.0, 266.5, 281.0, 295.5, 310.0, 331.0, 346.7, 362.3, 378.0,
];
const BALL_Y: f32 = 144.0;
/// The ball is seen from the side: narrow.
const BALL_SIZE: [f32; 2] = [11.7, 26.8];
/// The middles of the six letters, T to Y, against the ball. The letters'
/// pictures are already turned in the texture; on Tricky's HUD they stand
/// at the discs' scale and touch their neighbours. Each lit picture was
/// fitted onto a screenshot of SSX Tricky by overlap, with the scale free:
/// it came out at the discs' own (1.64 pixels a texel, the top disc 1.63).
const LIT_AT: [[f32; 2]; 6] =
    [[529.7, 129.2], [545.4, 122.2], [559.9, 117.0], [573.9, 117.6], [590.8, 117.6], [608.2, 129.2]];
/// The silver letters are pictures of their own, a texel off here and there.
const LETTER_AT: [[f32; 2]; 6] =
    [[528.7, 128.4], [546.3, 121.1], [560.0, 116.9], [573.0, 117.6], [591.9, 117.6], [607.8, 130.0]];
const LETTER_SCALE: f32 = 0.95;
const DISC_SCALE: [f32; 2] = [0.95, 0.95];

fn centred(src: Rect, middle: [f32; 2], size: [f32; 2], colour: [f32; 4]) -> Quad {
    Quad { src, pos: [middle[0] - size[0] / 2.0, middle[1] - size[1] / 2.0], size, colour }
}

/// The colour of disc `i` (0 at the top) when it is lit.
fn disc_colour(i: usize) -> [f32; 4] {
    match i {
        0..=4 => RED,
        5..=9 => ORANGE,
        _ => YELLOW,
    }
}

/// The meter and its letters with `discs` discs and `lit` letters lit,
/// everything moved `slide` to the right (the wide screen's edge).
pub fn layout(atlas: &Atlas, discs: usize, lit: [Letter; 6], slide: f32, ball: Ball) -> Vec<Quad> {
    let x = CENTRE_X + slide;
    let lift = match ball {
        Ball::Still => 0.0,
        Ball::Turning(_, lift) => lift,
    };
    let mut out = Vec::new();
    // The pole, from the ball down to the lowest disc.
    let (top, bottom) = (BALL_Y - lift, DISC_Y[DISCS - 1]);
    out.push(Quad { src: atlas.pole, pos: [x - 1.5, top], size: [3.0, bottom - top], colour: SILVER });
    let size = [atlas.disc.w * DISC_SCALE[0], atlas.disc.h * DISC_SCALE[1]];
    // Bottom up, so that a disc's stem covers the one below it.
    for i in (0..DISCS).rev() {
        let colour = if DISCS - i <= discs { disc_colour(i) } else { SILVER };
        out.push(centred(atlas.disc, [x, DISC_Y[i]], size, colour));
    }
    out.extend(ball_quads(atlas.ball, [x, BALL_Y - lift], ball));
    for i in 0..6 {
        let (picture, at) = match lit[i] {
            Letter::Silver => (atlas.letters[i], LETTER_AT[i]),
            _ => (atlas.lit[i], LIT_AT[i]),
        };
        let size = [picture.w * LETTER_SCALE, picture.h * LETTER_SCALE];
        out.push(centred(picture, [at[0] + slide, at[1] - lift], size, lit[i].colour()));
    }
    out
}

/// The ball is a disc on the pole. Without Uber time it stands edge-on
/// (`BALL_SIZE`, as on Tricky's HUD at rest), silver. In Uber time it is
/// red and turns about the pole like a coin: from its full round face
/// (`BALL_FACE` wide) to edge-on and back, the picture mirrored on every
/// other half turn (the far side), darker the more it is turned away.
const BALL_FACE: f32 = 24.0;
const BALL_EDGE: f32 = 2.5;

fn ball_quads(picture: Rect, middle: [f32; 2], ball: Ball) -> Vec<Quad> {
    let [w, h] = BALL_SIZE;
    let (colour, angle) = match ball {
        Ball::Still => return vec![centred(picture, middle, [w, h], SILVER)],
        Ball::Turning(angle, _) => (RED, angle),
    };
    let facing = angle.cos();
    let width = BALL_EDGE + (BALL_FACE - BALL_EDGE) * facing.abs();
    let src = if facing >= 0.0 {
        picture
    } else {
        Rect { x: picture.x + picture.w, w: -picture.w, ..picture }
    };
    let shade = 0.6 + 0.4 * facing.abs();
    let colour = [colour[0], colour[1] * shade, colour[2] * shade, colour[3] * shade];
    vec![centred(src, middle, [width, h], colour)]
}

/// How many discs a boost of `fill` (0..1) lights.
pub fn discs_for(fill: f32) -> usize {
    (fill.clamp(0.0, 1.0) * DISCS as f32 + 0.001).floor() as usize
}

/// What a letter (or the ball) shows: the meter's colours, bottom to top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letter {
    Silver,
    Yellow,
    Orange,
    Red,
    /// A darker red: the whole word blinks between this and red.
    Dim,
}

impl Letter {
    fn colour(self) -> [f32; 4] {
        match self {
            Letter::Silver => SILVER,
            Letter::Yellow => YELLOW,
            Letter::Orange => ORANGE,
            Letter::Red => RED,
            Letter::Dim => DIM,
        }
    }
}

/// How many Uber tricks SSX 3 has spelled at an Uber level (0..=9).
fn spelled(level: u32) -> usize {
    level.saturating_sub(1).min(9) as usize
}

/// Tricky's six letters for an Uber level. SSX 3 spells nine letters
/// (SUPER UBER, levels 2..10), Tricky six: the T takes the first three
/// tricks (yellow, orange, red), then every trick adds a red letter. The
/// ninth has no letter left: the whole word blinks (see `flash`).
pub fn letters_for(level: u32) -> [Letter; 6] {
    let spelled = spelled(level);
    let t = match spelled {
        0 => Letter::Silver,
        1 => Letter::Yellow,
        2 => Letter::Orange,
        _ => Letter::Red,
    };
    std::array::from_fn(|i| match i {
        0 => t,
        _ if spelled >= i + 3 => Letter::Red,
        _ => Letter::Silver,
    })
}

/// At the last Uber level the spelled word blinks: on this frame, dim?
pub fn flash(level: u32, frame: u32) -> bool {
    spelled(level) >= 9 && (frame / 10) % 2 == 0
}

/// How the ball stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ball {
    /// No Uber time: silver, still, on the pole.
    Still,
    /// Uber time: red, at this angle of its turn, this much above its rest.
    Turning(f32, f32),
}

/// SSX Tricky's numbers (HUD code at 0x1a3040): the Tricky time, how long
/// the rise takes, how far it goes, and the largest step of the turn in a
/// frame, in quarter turns.
const UBER_TIME: f32 = 20.0;
const RISE_TIME: f32 = 0.7;
const LIFT: f32 = 40.0;
const TURN_STEP: f32 = 0.15;
/// SSX 3's layout is closer together than Tricky's: the rise is scaled.
const LIFT_SCALE: f32 = 0.45;

/// How far ball and letters stand above their rest with `timer` seconds of
/// Uber time left, of `LIFT`: up within the first 0.7 s, then down with the
/// time that is left.
pub fn lift_for(timer: f32) -> f32 {
    if !(timer > 0.0) {
        return 0.0;
    }
    let gone = UBER_TIME - timer;
    let lift = if gone < RISE_TIME { gone / RISE_TIME * LIFT } else { timer / (UBER_TIME - RISE_TIME) * LIFT };
    lift.clamp(0.0, LIFT)
}

/// How far the ball turns in a frame (radians): nothing at the top of its
/// rise, the most when it is down again.
pub fn turn_step(lift: f32) -> f32 {
    (1.0 - lift / LIFT) * TURN_STEP * std::f32::consts::FRAC_PI_2
}

/// The ball for a rider with `timer` seconds of Uber time left, turned
/// `turn` so far. `complete`: SUPER UBER is spelled, the time no longer
/// counts (SSX 3 stops the timer there): the ball stays up.
pub fn ball_for(timer: f32, complete: bool, turn: f32) -> Ball {
    if complete {
        return Ball::Turning(turn, LIFT * LIFT_SCALE);
    }
    if !(timer > 0.0) {
        return Ball::Still;
    }
    Ball::Turning(turn, lift_for(timer) * LIFT_SCALE)
}

/// What the hooks have seen of the HUD.
#[derive(Clone, Copy)]
struct Seen {
    /// `HUD_DrawSprite`'s first argument.
    ctx: u32,
    /// The texture handle of the game's HUD texture.
    texture: u32,
    fill: f32,
    /// The rider the HUD is drawn for.
    rider: u32,
    /// Frames drawn, for the word's blinking.
    frame: u32,
    /// How far the ball has turned in this Uber time.
    turn: f32,
}

static PREV_BAR: Prev = Prev::new();
static PREV_SPRITE: Prev = Prev::new();
static PREV_POS: Prev = Prev::new();
static HUD: Mutex<Seen> = Mutex::new(Seen { ctx: 0, texture: 0, fill: 0.0, rider: 0, frame: 0, turn: 0.0 });
static PREV_BOOST: Prev = Prev::new();
static PREV_PANEL: Prev = Prev::new();
static PREV_PANEL_S: Prev = Prev::new();
/// `SSX3_TRICKY_HUD_LEVEL=<0..10>`: write this Uber level to the rider, to look at it.
static TEST_LEVEL: Mutex<Option<u32>> = Mutex::new(None);
/// `SSX3_TRICKY_HUD_TIMER=<seconds>`: write this Uber time to the rider, every frame.
static TEST_TIMER: Mutex<Option<f32>> = Mutex::new(None);
static ATLAS: Mutex<Option<Atlas>> = Mutex::new(None);
static LOG: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static LOGGING: AtomicBool = AtomicBool::new(false);
/// `SSX3_TRICKY_HUD_KEEP_BARS=1`: the game's bars stay visible under ours (to
/// see what they draw).
static KEEP_BARS: AtomicBool = AtomicBool::new(false);
/// The parts that are on (`SSX3_TRICKY_HUD_PARTS`): the layout and the font.
/// The meter is on when [`ATLAS`] holds its pictures.
static LAYOUT: AtomicBool = AtomicBool::new(true);
static FONT: AtomicBool = AtomicBool::new(true);

/// The parts a setting names (meter, layout, font): a letter each of `mlf`,
/// all of them without a setting.
pub fn parts(setting: Option<&str>) -> [bool; 3] {
    match setting {
        None => [true; 3],
        Some(v) => ['m', 'l', 'f'].map(|part| v.contains(part)),
    }
}

/// The importer's texture for the meter and font that are on, if either is.
pub fn texture_file(meter: bool, font: bool) -> Option<&'static str> {
    match (meter, font) {
        (true, true) => Some("OV_1.mf.SSH"),
        (true, false) => Some("OV_1.m.SSH"),
        (false, true) => Some("OV_1.f.SSH"),
        (false, false) => None,
    }
}

fn layout_on() -> bool {
    LAYOUT.load(Ordering::Relaxed)
}

/// Serve the importer's `file` in place of the game's `path`.
fn serve(path: &str, file: std::path::PathBuf) {
    ssx3_game::native_files::register_generator(
        path,
        Box::new(move |_| match std::fs::read(&file) {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                eprintln!("[tricky-hud] {}: {e}; run `ssx3 plugins prepare tricky-hud`", file.display());
                None
            }
        }),
    );
}
/// `SSX3_TRICKY_HUD_FILL=<0..1>`: draw the bar this full, to look at it.
static TEST_FILL: Mutex<Option<f32>> = Mutex::new(None);

fn log_once(line: String) {
    if let Some(seen) = LOG.lock().unwrap().as_mut() {
        // What changes every frame comes after the bar: the key leaves it out.
        if seen.insert(line.split(" | ").next().unwrap_or("").to_string()) {
            eprintln!("[tricky-hud] {line}");
        }
    }
}

fn f(c: &mut Cpu, at: u32) -> f32 {
    f32::from_bits(c.lw(at) as u32)
}

/// Layout elements of the race HUD that stand elsewhere in SSX Tricky: the
/// element, where SSX 3 has it, where it goes (x, y on the 640x480 HUD) and,
/// if it changes, how it is aligned to that place (-1 left, 0 middle).
/// The race time moves from the top middle to the bottom left, under the
/// speed and starting where the speed starts.
const MOVED: [(u32, [i16; 2], [i16; 2], Option<i8>); 3] = [
    (0x0047_6c58, [320, 20], [20, 440], Some(-1)),
    (0x0047_6c34, [20, 460], [20, 456], None),
    (0x0047_7120, [20, 460], [20, 456], None),
];

/// The place (top left) is yellow in SSX Tricky. SSX 3 draws its white
/// place digits teal (yellow only for the first place), from these two
/// places in its code: the digit and the "st/nd/rd/th" beside it.
const PLACE_DIGIT_RA: u32 = 0x0021_e5cc;
/// The "/" and the number of riders behind it.
const PLACE_SLASH_RA: u32 = 0x0021_e490;
const PLACE_TOTAL_RA: u32 = 0x0021_e500;
/// How much wider the digits are drawn than their pictures hold them, and
/// the height of "/" and the number of riders (SSX 3: 20).
const PLACE_WIDEN: f32 = 1.0 / 0.85;
const PLACE_SMALL: f32 = 23.5;
/// The ending's size against SSX 3's.
const PLACE_ENDING: f32 = 0.75;
const PLACE_SUFFIX_RA: u32 = 0x0021_e624;
/// Tricky's yellow (alpha, red, green, blue).
const PLACE_YELLOW: [f32; 4] = [1.0, 1.0, 0.82, 0.08];

/// Put the moved elements in their Tricky places (once: after that they no
/// longer hold SSX 3's positions).
fn move_elements(c: &mut Cpu) {
    // `SSX3_TRICKY_HUD_MOVE=<hex element>:<x>:<y>[:<h align>],..` (with
    // logging): try places without a rebuild.
    if LOGGING.load(Ordering::Relaxed) {
        if let Ok(moves) = std::env::var("SSX3_TRICKY_HUD_MOVE") {
            for m in moves.split(',') {
                let w: Vec<&str> = m.split(':').collect();
                let (Some(e), Some(x), Some(y)) = (
                    w.first().and_then(|a| u32::from_str_radix(a, 16).ok()),
                    w.get(1).and_then(|a| a.parse::<i16>().ok()),
                    w.get(2).and_then(|a| a.parse::<i16>().ok()),
                ) else {
                    continue;
                };
                c.sh(e, x as u16 as u64);
                c.sh(e + 2, y as u16 as u64);
                if let Some(h) = w.get(3).and_then(|a| a.parse::<i8>().ok()) {
                    c.sb(e + 0x20, h as u8 as u64);
                }
            }
            return;
        }
    }
    for (elem, from, to, align) in MOVED {
        if [c.lh(elem) as i16, c.lh(elem + 2) as i16] == from {
            c.sh(elem, to[0] as u16 as u64);
            c.sh(elem + 2, to[1] as u16 as u64);
            if let Some(align) = align {
                c.sb(elem + 0x20, align as u8 as u64);
            }
        }
    }
}

/// One `HUD_DrawSprite`, its arguments in scratch memory below the stack.
fn draw(c: &mut Cpu, seen: Seen, atlas: &Atlas, quad: &Quad) -> Flow {
    let sp = c.g[SP][0];
    let base = (sp as u32).wrapping_sub(0x80);
    c.g[SP][0] = ssx3_ee_rt_sx(base);
    let s = quad.src;
    let sprite = [
        f32::from_bits(seen.texture),
        1.0,
        1.0,
        s.y / atlas.size.1,
        s.x / atlas.size.0,
        (s.x + s.w) / atlas.size.0,
        (s.y + s.h) / atlas.size.1,
        0.0,
    ];
    let args = quad.pos.iter().chain(&quad.size).chain(&[1.0, 1.0]).chain(&quad.colour);
    for (i, v) in sprite.iter().chain(args).enumerate() {
        c.sw(base + 0x10 + 4 * i as u32, u64::from(v.to_bits()));
    }
    c.g[A0][0] = u64::from(seen.ctx);
    c.g[A1][0] = u64::from(base + 0x10);
    c.g[A2][0] = u64::from(base + 0x30);
    c.g[A3][0] = u64::from(base + 0x38);
    c.g[T0][0] = u64::from(base + 0x40);
    c.g[T1][0] = u64::from(base + 0x48);
    let ret = c.g[RA][0] as u32;
    call_ptr(c, DRAW_SPRITE, ret)?;
    c.g[SP][0] = sp;
    Ok(())
}

/// How far the game moves the meter's element to the right on this screen:
/// its position as `HUD_GetElemPos` gives it, less the stored one.
fn slide(c: &mut Cpu, elem: u32) -> Result<f32, ssx3_game::call::Unwound> {
    let sp = c.g[SP][0];
    let base = (sp as u32).wrapping_sub(0x40);
    c.g[SP][0] = ssx3_ee_rt_sx(base);
    c.g[A0][0] = u64::from(elem);
    c.g[A1][0] = u64::from(base + 0x10);
    let ret = c.g[RA][0] as u32;
    call_ptr(c, GET_ELEM_POS, ret)?;
    c.g[SP][0] = sp;
    Ok(f(c, base + 0x10) - f32::from(c.lh(elem) as i16))
}

/// A 32-bit address as the game keeps it in a register.
fn ssx3_ee_rt_sx(v: u32) -> u64 {
    v as i32 as i64 as u64
}

fn meter_bar(c: &mut Cpu) {
    let (elems, elem) = (c.g[A1][0] as u32, c.g[A2][0] as i8);
    let colour = c.g[T1][0] as u32;
    let fill = f32::from_bits(c.f[12]);
    let ra = c.g[RA][0] as u32;
    if LOGGING.load(Ordering::Relaxed) {
        let e = elems.wrapping_add((elem as i32 as u32).wrapping_mul(0x24));
        let (x, y, w, h) = (c.lh(e) as i16, c.lh(e + 2) as i16, c.lh(e + 4) as i16, c.lh(e + 6) as i16);
        let line = format!(
            "bar ra {ra:#x} elems {elems:#x} elem {elem} style {} out {:#x} | colour {:.2} {:.2} {:.2} {:.2} fill {fill:.2} elem xywh {x} {y} {w} {h}",
            c.g[A3][0] as u32, c.g[11][0] as u32, f(c, colour), f(c, colour + 4), f(c, colour + 8), f(c, colour + 12),
        );
        log_once(line);
    }
    // Once a frame, with the meter's last bar, whichever parts are on.
    if ra == LAST_BAR_RA && METER_ELEMS.contains(&elem) {
        {
            let mut hud = HUD.lock().unwrap();
            hud.frame = hud.frame.wrapping_add(1);
        }
        if layout_on() {
            move_elements(c);
        }
    }
    let atlas = ATLAS.lock().unwrap().clone();
    let Some(atlas) = atlas.filter(|_| METER_ELEMS.contains(&elem)) else {
        PREV_BAR.call(c);
        return;
    };
    let seen = {
        let mut hud = HUD.lock().unwrap();
        if elem == BOOST_ELEM {
            if LOGGING.load(Ordering::Relaxed) && (hud.fill - fill).abs() > 0.2 {
                eprintln!("[tricky-hud] the game's boost bar goes from {:.2} to {fill:.2}", hud.fill);
            }
            hud.fill = fill;
        }
        *hud
    };
    // Ours, once, with the meter's last bar. What the caller set up for the
    // game's own bar is put back before that runs.
    if ra == LAST_BAR_RA && seen.ctx != 0 && seen.texture != 0 {
        let saved: Vec<u64> = (0..32).map(|i| c.g[i][0]).collect();
        let saved_f = c.f;
        let Ok(slide) = slide(c, elems.wrapping_add(BOOST_ELEM as u32 * 0x24)) else {
            return; // unwound: nothing more may run here
        };
        // The rider's own numbers when the rider is known; the bar's fill else.
        let (mut fill, mut level, mut timer) = (seen.fill, 0, 0.0);
        if seen.rider != 0 {
            if let Some(test) = *TEST_FILL.lock().unwrap() {
                c.sw(seen.rider + RIDER_BOOST, u64::from(test.to_bits()));
            }
            if let Some(test) = *TEST_LEVEL.lock().unwrap() {
                c.sw(seen.rider + RIDER_UBER_LEVEL, u64::from(test));
            }
            if let Some(test) = *TEST_TIMER.lock().unwrap() {
                c.sw(seen.rider + RIDER_UBER_TIMER, u64::from(test.to_bits()));
            }
            fill = f(c, seen.rider + RIDER_BOOST);
            level = c.lw(seen.rider + RIDER_UBER_LEVEL) as u32;
            timer = f(c, seen.rider + RIDER_UBER_TIMER);
        }
        let complete = level >= 10;
        let ball = ball_for(timer, complete, seen.turn);
        {
            // The turn goes on from frame to frame and starts anew with the next Uber time.
            let mut hud = HUD.lock().unwrap();
            hud.turn = match ball {
                Ball::Still => 0.0,
                Ball::Turning(..) if complete => hud.turn + turn_step(LIFT * 0.5),
                Ball::Turning(..) => hud.turn + turn_step(lift_for(timer)),
            };
        }
        let mut lit = letters_for(level);
        if flash(level, seen.frame) {
            lit = [Letter::Dim; 6];
        }
        for quad in layout(&atlas, discs_for(fill), lit, slide, ball) {
            if draw(c, seen, &atlas, &quad).is_err() {
                return; // unwound: nothing more may run here
            }
        }
        for (i, v) in saved.iter().enumerate() {
            c.g[i][0] = *v;
        }
        c.f = saved_f;
    }
    // The game's bar, see-through (its out rectangle is still written). The
    // colour copy lives in a stack slot of our own: the bar's own frame would
    // overwrite anything below the stack pointer.
    if KEEP_BARS.load(Ordering::Relaxed) {
        PREV_BAR.call(c);
        return;
    }
    // The glow SSX 3 lays over its meter (boosting, and at the top Uber
    // level) is not tinted by the colour: those bars are not drawn at all.
    if GLOW_STYLES.contains(&(c.g[A3][0] as u32)) {
        ssx3_game::abi::ret(c);
        return;
    }
    let (sp, ra) = (c.g[SP][0], c.g[RA][0] as u32);
    let base = (sp as u32).wrapping_sub(0x10);
    c.sw(base, 0);
    for i in 1..4 {
        let v = c.lw(colour + 4 * i);
        c.sw(base + 4 * i, v);
    }
    c.g[SP][0] = ssx3_ee_rt_sx(base);
    c.g[T1][0] = u64::from(base);
    PREV_BAR.call(c);
    if c.pc == ra {
        c.g[SP][0] = sp;
    }
}

/// `Rider_HandleBoostInput(rider, held, pressed)` runs for every rider each
/// frame: the one the HUD is drawn for is the human one.
fn boost_input(c: &mut Cpu) {
    let rider = c.g[A0][0] as u32;
    // Ask the game, with everything the caller set up put back afterwards.
    let saved: Vec<u64> = (0..32).map(|i| c.g[i][0]).collect();
    let ra = saved[RA] as u32;
    if call_ptr(c, RIDER_IS_HUMAN, ra).is_err() {
        return; // unwound: nothing more may run here
    }
    let local = c.g[2][0] as u32 != 0;
    for (i, v) in saved.iter().enumerate() {
        c.g[i][0] = *v;
    }
    if local {
        HUD.lock().unwrap().rider = rider;
    }
    if LOGGING.load(Ordering::Relaxed) {
        let (level, boost) = (c.lw(rider + RIDER_UBER_LEVEL) as u32, f(c, rider + RIDER_BOOST));
        log_once(format!("rider {rider:#x} local {local} | level {level} boost {boost:.2}"));
    }
    PREV_BOOST.call(c);
}

/// `HUD_DrawPositionPanel`: SSX 3's own Uber letters stay away.
fn position_panel(c: &mut Cpu) {
    let ra = c.g[RA][0] as u32;
    if LOGGING.load(Ordering::Relaxed) {
        let sp = c.g[SP][0] as u32;
        log_once(format!(
            "panel ra {ra:#x} mode {} a2 {:#x} a3 {} t0 {} row {}",
            c.g[11][0] as u32, c.g[A2][0] as u32, c.g[A3][0] as i32, c.g[T0][0] as i32, c.lw(sp) as i32
        ));
    }
    if ATLAS.lock().unwrap().is_some() && !KEEP_BARS.load(Ordering::Relaxed) {
        ssx3_game::abi::ret(c);
        return;
    }
    PREV_PANEL.call(c);
}

/// `HUD_DrawStretchedPanel`: the HUD's render pass draws three of them,
/// all over its meter: the soft glow while boosting and the red one that
/// pulses at the top Uber level. They do not go with Tricky's meter.
fn stretched_panel(c: &mut Cpu) {
    let ra = c.g[RA][0] as u32;
    if LOGGING.load(Ordering::Relaxed) {
        log_once(format!("stretched panel ra {ra:#x}"));
    }
    if (METER_GLOW_RA.0..METER_GLOW_RA.1).contains(&ra) && ATLAS.lock().unwrap().is_some() && !KEEP_BARS.load(Ordering::Relaxed) {
        ssx3_game::abi::ret(c);
        return;
    }
    PREV_PANEL_S.call(c);
}

/// The speed in one line, as SSX Tricky writes it ("79 km/h"): SSX 3 draws
/// the unit at the speedometer's element and the number centred above it.
/// Here the number ends at a fixed place and the unit follows it on its line.
const FONT_DRAW_TEXT: u32 = 0x0039_1cb0;
const FONT_DRAW_TEXT_CENTERED: u32 = 0x0039_2908;
const FONT_DRAW_TEXT_RIGHT: u32 = 0x0039_2a60;
/// Where the speedometer calls them from: the unit, then the number.
const SPEED_UNIT_RA: u32 = 0x0022_0364;
const SPEED_NUMBER_RA: u32 = 0x0022_043c;
/// The number's right edge from where its middle was, and the unit's move
/// (x, y) from where it was. `SSX3_TRICKY_HUD_SPEED=<a>:<b>:<c>` to try others.
static SPEED: Mutex<[f32; 3]> = Mutex::new([26.0, 60.0, -22.0]);
static PREV_TEXT: Prev = Prev::new();
static PREV_TEXT_C: Prev = Prev::new();

/// SSX Tricky shows a trick's points on a yellow pill (top middle). SSX 3
/// writes them as plain text there while the trick runs: one of the texts of
/// `HUD_DrawTextElem(ctx, font, defs, idx, str, ..)`, which ends in a
/// `Font_DrawText` call. Here the pill is drawn behind that text, at
/// Tricky's place, and the text is lifted onto it: the pill's width, height
/// and middle (x, y), and how far the text moves up.
/// `SSX3_TRICKY_HUD_PILL=<w>:<h>:<x>:<y>:<text up>` to try others.
const DRAW_TEXT_ELEM: u32 = 0x001f_1b30;
/// Where `HUD_DrawTextElem` writes its text from.
const TEXT_ELEM_RA: u32 = 0x001f_1d9c;
/// The points' element: its index in the HUD's table (`idx`).
const POINTS_ELEM: u32 = 18;
static PILL: Mutex<[f32; 5]> = Mutex::new([232.0, 47.0, 320.0, 90.0, 10.0]);
static PREV_ELEM: Prev = Prev::new();
/// The element `HUD_DrawTextElem` is writing right now (`u32::MAX`: none).
static TEXT_ELEM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
const PILL_YELLOW: [f32; 4] = [1.0, 1.1, 1.0, 0.12];
/// SSX 3 draws stars under a trick's points and colours them by what the
/// trick is worth. Tricky has no stars: they are not drawn, and the pill
/// takes their colour. The star's picture in the HUD texture (u, v of its
/// middle) and where on the HUD the game draws these stars (x, y).
const STAR_UV: [std::ops::Range<f32>; 2] = [0.62..0.80, 0.33..0.50];
const STAR_AT: [std::ops::Range<f32>; 2] = [150.0..490.0, 50.0..180.0];
/// The last stars' colour (red, green, blue) and the frame they were drawn in.
static STARS: Mutex<Option<(u32, [f32; 3])>> = Mutex::new(None);

/// The pill's colour for the stars' colour: the same colour on the pill's
/// light grey; stars without a colour of their own leave it yellow.
pub fn pill_colour(stars: Option<[f32; 3]>) -> [f32; 4] {
    match stars {
        Some([r, g, b]) if r.max(g).max(b) - r.min(g).min(b) > 0.25 => [1.0, r * 1.27, g * 1.27, b * 1.27],
        _ => PILL_YELLOW,
    }
}

/// The pill's three parts: the left end is the right one turned around.
pub fn pill(end: Rect, middle: [f32; 2], size: [f32; 2], colour: [f32; 4]) -> [Quad; 3] {
    let cap = end.w * size[1] / end.h;
    let (left, top) = (middle[0] - size[0] / 2.0, middle[1] - size[1] / 2.0);
    // Half a texel in from the open side: no clear pixel shows in the seam.
    let end = Rect { x: end.x + 0.5, w: end.w - 0.5, ..end };
    let turned = Rect { x: end.x + end.w, y: end.y + end.h, w: -end.w, h: -end.h };
    // One texel's middle, away from the clear pixels left of the picture.
    let column = Rect { x: end.x + 2.4, y: end.y, w: 0.2, h: end.h };
    let quad = |src, x, w| Quad { src, pos: [x, top], size: [w, size[1]], colour };
    [
        quad(turned, left, cap),
        quad(column, left + cap, size[0] - 2.0 * cap),
        quad(end, left + size[0] - cap, cap),
    ]
}

/// The text a font call writes (ASCII or 16 bit), for the log.
fn text_at(c: &mut Cpu, at: u32) -> String {
    let wide = c.lb(at) as u8 != 0 && c.lb(at + 1) as u8 == 0;
    let step = if wide { 2 } else { 1 };
    (0..24)
        .map(|i| c.lb(at + i * step) as u8)
        .take_while(|b| *b != 0)
        .map(|b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '?' })
        .collect()
}

/// Before any text of the HUD: log it, and draw the pill behind the points.
fn before_text(c: &mut Cpu, kind: &str) {
    let ra = c.g[RA][0] as u32;
    let (x, y) = (f32::from_bits(c.f[12]), f32::from_bits(c.f[13]));
    if LOGGING.load(Ordering::Relaxed) {
        let at = c.g[A1][0] as u32;
        let text = text_at(c, at);
        log_once(format!("text {kind} ra {ra:#x} at {:.0} {:.0}: {text:?}", x, (y / 8.0).round() * 8.0));
    }
}

/// The layer the pill is drawn in: sprites are sorted by layer, and the
/// points' shadow must come out above the pill. The layer is five bits of
/// a word of the render state (`*(*(gp - 0x854) + 0xe84) + 8`).
/// `SSX3_TRICKY_HUD_PILL_LAYER=<n>` to try another.
static PILL_LAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(17);

fn layer_word(c: &mut Cpu) -> u32 {
    let globals = c.lw((c.g[GP][0] as u32).wrapping_sub(0x854)) as u32;
    (c.lw(globals.wrapping_add(0xe84)) as u32).wrapping_add(8)
}

/// The running points of a trick are a text element: the pill is drawn
/// before the game writes it (once a frame).
fn text_elem(c: &mut Cpu) {
    let idx = c.g[A3][0] as u32;
    TEXT_ELEM.store(idx, Ordering::Relaxed);
    if idx == POINTS_ELEM {
        draw_pill(c);
    }
    PREV_ELEM.call(c);
    TEXT_ELEM.store(u32::MAX, Ordering::Relaxed);
}

static PILL_FRAME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

fn draw_pill(c: &mut Cpu) {
    let [w, h, px, py, _] = *PILL.lock().unwrap();
    let seen = *HUD.lock().unwrap();
    let Some(atlas) = ATLAS.lock().unwrap().clone() else { return };
    let Some(end) = atlas.pill else { return };
    if seen.ctx == 0 || PILL_FRAME.swap(seen.frame, Ordering::Relaxed) == seen.frame {
        return;
    }
    let stars = (*STARS.lock().unwrap()).filter(|(frame, _)| seen.frame.wrapping_sub(*frame) <= 1).map(|(_, rgb)| rgb);
    let at = layer_word(c);
    let word = c.lw(at) as u32;
    if LOGGING.load(Ordering::Relaxed) {
        log_once(format!("pill, stars {stars:.1?}, the layer before it {}", (word >> 5) & 0x1f));
    }
    let layer = PILL_LAYER.load(Ordering::Relaxed);
    c.sw(at, u64::from((word & !0x3e0) | ((layer << 5) & 0x3e0)));
    let (g, f) = (c.g, c.f);
    for quad in pill(end, [px, py], [w, h], pill_colour(stars)) {
        if draw(c, seen, &atlas, &quad).is_err() {
            break;
        }
    }
    c.g = g;
    c.f = f;
    c.sw(at, u64::from(word));
}

/// A font's colour (alpha, red, green, blue), which the game sets before
/// each text; its white comes out light grey.
const FONT_COLOUR: u32 = 0x40;
/// The points on the pill: brighter than the game's white (1.25 is the most; above it the colour wraps to black).
const POINTS_WHITE: f32 = 1.2;

/// The points' text is lifted onto the pill and written in full white.
/// Gives back the font and its colour, to be put back after the text.
fn points_pill(c: &mut Cpu) -> Option<(u32, [u64; 3])> {
    if c.g[RA][0] as u32 != TEXT_ELEM_RA || TEXT_ELEM.load(Ordering::Relaxed) != POINTS_ELEM {
        return None;
    }
    if !ATLAS.lock().unwrap().as_ref().is_some_and(|a| a.pill.is_some()) {
        return None;
    }
    let up = PILL.lock().unwrap()[4];
    c.f[13] = (f32::from_bits(c.f[13]) - up).to_bits();
    let font = c.g[A0][0] as u32;
    let was = [1u32, 2, 3].map(|i| c.lw(font + FONT_COLOUR + 4 * i));
    for i in 1..4 {
        c.sw(font + FONT_COLOUR + 4 * i, u64::from(POINTS_WHITE.to_bits()));
    }
    Some((font, was))
}

/// `HUD_DrawFadingText(hud, elems, fromSide)`: the box that slides in at the
/// bottom left with the radio's song. SSX 3 takes its speed away while the
/// box is there; the race time, which Tricky's layout has under the speed,
/// goes with it.
const DRAW_FADING_TEXT: u32 = 0x0022_04a0;
/// How far the box is in (0..1), in the HUD.
const HUD_BOX_FADE: u32 = 0x194;
/// The three parts of the race time, written by `HUD_DrawTime`.
const TIME_RAS: [u32; 3] = [0x001f_1a5c, 0x001f_1a84, 0x001f_1ac8];
static PREV_FADING: Prev = Prev::new();
/// The frame the box was last drawn in.
static BOX_FRAME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX - 8);

fn fading_text(c: &mut Cpu) {
    let fade = f(c, (c.g[A0][0] as u32).wrapping_add(HUD_BOX_FADE));
    if LOGGING.load(Ordering::Relaxed) {
        log_once(format!("box fade {:.1}", fade));
    }
    if fade > 0.0 {
        BOX_FRAME.store(HUD.lock().unwrap().frame, Ordering::Relaxed);
    }
    PREV_FADING.call(c);
}

/// Is the box at the bottom left there (drawn this frame or the last)?
fn box_shown() -> bool {
    HUD.lock().unwrap().frame.wrapping_sub(BOX_FRAME.load(Ordering::Relaxed)) <= 1
}

fn speed_unit(c: &mut Cpu) {
    before_text(c, "left");
    if TIME_RAS.contains(&(c.g[RA][0] as u32)) && layout_on() && box_shown() {
        ssx3_game::abi::ret(c);
        return;
    }
    if let Some((font, was)) = points_pill(c) {
        let ra = c.g[RA][0] as u32;
        PREV_TEXT.call(c);
        if c.pc == ra {
            for (i, v) in was.into_iter().enumerate() {
                c.sw(font + FONT_COLOUR + 4 * (i as u32 + 1), v);
            }
        }
        return;
    }
    if c.g[RA][0] as u32 == SPEED_UNIT_RA && layout_on() {
        let [_, dx, dy] = *SPEED.lock().unwrap();
        c.f[12] = (f32::from_bits(c.f[12]) + dx).to_bits();
        c.f[13] = (f32::from_bits(c.f[13]) + dy).to_bits();
    }
    PREV_TEXT.call(c);
}

fn speed_number(c: &mut Cpu) {
    before_text(c, "centred");
    let ra = c.g[RA][0] as u32;
    if ra == SPEED_NUMBER_RA && layout_on() {
        let [edge, ..] = *SPEED.lock().unwrap();
        c.f[12] = (f32::from_bits(c.f[12]) + edge).to_bits();
        // The same text, ending at that place.
        let _ = call_ptr(c, FONT_DRAW_TEXT_RIGHT, ra);
        return;
    }
    PREV_TEXT_C.call(c);
}

/// `SSX3_TRICKY_HUD_STUB=<hex address>[,..]` (with logging): these game
/// functions do nothing, to find out what draws a thing.
fn stub(c: &mut Cpu) {
    ssx3_game::abi::ret(c);
}
static PREV_STUB: [Prev; 4] = [Prev::new(), Prev::new(), Prev::new(), Prev::new()];

/// `HUD_GetElemPos`, logged: which layout elements the HUD asks for, from where.
fn elem_pos(c: &mut Cpu) {
    if LOGGING.load(Ordering::Relaxed) {
        let (e, ra) = (c.g[A0][0] as u32, c.g[RA][0] as u32);
        let (x, y, w, h) = (c.lh(e) as i16, c.lh(e + 2) as i16, c.lh(e + 4) as i16, c.lh(e + 6) as i16);
        let colour = [f(c, e + 0x10), f(c, e + 0x14), f(c, e + 0x18), f(c, e + 0x1c)];
        let align = (c.lb(e + 0x20) as i8, c.lb(e + 0x21) as i8, c.lb(e + 0x22) as i8);
        log_once(format!("elem ra {ra:#x} at {e:#x} | xywh {x} {y} {w} {h} colour {colour:?} align {align:?}"));
    }
    PREV_POS.call(c);
}

fn sprite(c: &mut Cpu) {
    let (tex, ra) = (c.g[A1][0] as u32, c.g[RA][0] as u32);
    {
        let mut hud = HUD.lock().unwrap();
        hud.ctx = c.g[A0][0] as u32;
        if ra == BALL_RA {
            hud.texture = c.lw(tex) as u32;
        }
    }
    if LOGGING.load(Ordering::Relaxed) {
        let (pos, size, colour) = (c.g[A2][0] as u32, c.g[A3][0] as u32, c.g[T1][0] as u32);
        let words: Vec<String> = (0..8).map(|i| format!("{:08x}", c.lw(tex + 4 * i) as u32)).collect();
        let line = format!(
            "sprite ra {ra:#x} sprite {tex:#x} | pos {:.1} {:.1} size {:.1} {:.1} colour {:.2} {:.2} {:.2} {:.2} words {}",
            f(c, pos), f(c, pos + 4), f(c, size), f(c, size + 4),
            f(c, colour), f(c, colour + 4), f(c, colour + 8), f(c, colour + 12), words.join(" "),
        );
        log_once(line);
    }
    if LOGGING.load(Ordering::Relaxed) {
        let (rec, pos, size, col) = (c.g[A1][0] as u32, c.g[A2][0] as u32, c.g[A3][0] as u32, c.g[T1][0] as u32);
        let edges = [f(c, rec + 0xc), f(c, rec + 0x10), f(c, rec + 0x14), f(c, rec + 0x18)];
        let colour = if col != 0 { [f(c, col), f(c, col + 4), f(c, col + 8), f(c, col + 12)] } else { [0.0; 4] };
        log_once(format!(
            "sprite ra {ra:#x} tex {:#x} edges {edges:.3?} pos {:.0} {:.0} size {:.0} {:.0} colour {colour:.2?}",
            c.lw(rec) as u32, f(c, pos), f(c, pos + 4), f(c, size), f(c, size + 4)
        ));
    }
    let ours = ATLAS.lock().unwrap().is_some();
    // The stars under a trick's points: their colour goes to the pill.
    if ours && c.g[T1][0] as u32 != 0 {
        let (rec, pos, col) = (tex, c.g[A2][0] as u32, c.g[T1][0] as u32);
        let seen = *HUD.lock().unwrap();
        let (u, v) = ((f(c, rec + 0x10) + f(c, rec + 0x14)) / 2.0, (f(c, rec + 0xc) + f(c, rec + 0x18)) / 2.0);
        let (x, y) = (f(c, pos), f(c, pos + 4));
        if c.lw(rec) as u32 == seen.texture && STAR_UV[0].contains(&u) && STAR_UV[1].contains(&v) && STAR_AT[0].contains(&x) && STAR_AT[1].contains(&y) {
            *STARS.lock().unwrap() = Some((seen.frame, [f(c, col + 4), f(c, col + 8), f(c, col + 12)]));
            ssx3_game::abi::ret(c);
            return;
        }
    }
    // The ball rides on the spring, which is gone.
    if ra == BALL_RA && ours {
        ssx3_game::abi::ret(c);
        return;
    }
    // The place at Tricky's proportions: SSX 3 draws "/" and the number of
    // riders in 20 x 20 each, a box apart. On Tricky's HUD they are a good
    // half of the digit's height, stand on its line and touch.
    // It goes with Tricky's digits: without the font the place stays SSX 3's.
    let place = layout_on() && FONT.load(Ordering::Relaxed);
    let mut restore: Vec<(u32, u64)> = Vec::new();
    if place && [PLACE_DIGIT_RA, PLACE_SUFFIX_RA, PLACE_SLASH_RA, PLACE_TOTAL_RA].contains(&ra) {
        let (pos, size) = (c.g[A2][0] as u32, c.g[A3][0] as u32);
        let was = [f(c, pos), f(c, pos + 4), f(c, size), f(c, size + 4)];
        let now = place_box(ra, was);
        for (at, value) in [(pos, now[0]), (pos + 4, now[1]), (size, now[2]), (size + 4, now[3])] {
            restore.push((at, c.lw(at)));
            c.sw(at, u64::from(value.to_bits()));
        }
    }
    if !restore.is_empty() && (ra == PLACE_SLASH_RA || ra == PLACE_TOTAL_RA) {
        PREV_SPRITE.call(c);
        if c.pc == ra {
            for (at, value) in restore {
                c.sw(at, value);
            }
        }
        return;
    }
    // The place in Tricky's yellow: the colour from a stack slot of our own.
    if place && (ra == PLACE_DIGIT_RA || ra == PLACE_SUFFIX_RA) {
        let sp = c.g[SP][0];
        let base = (sp as u32).wrapping_sub(0x10);
        let alpha = c.lw(c.g[T1][0] as u32);
        c.sw(base, alpha);
        for i in 1..4 {
            c.sw(base + 4 * i, u64::from(PLACE_YELLOW[i as usize].to_bits()));
        }
        c.g[SP][0] = ssx3_ee_rt_sx(base);
        c.g[T1][0] = u64::from(base);
        PREV_SPRITE.call(c);
        if c.pc == ra {
            c.g[SP][0] = sp;
            for (at, value) in restore {
                c.sw(at, value);
            }
        }
        return;
    }
    PREV_SPRITE.call(c);
}

/// Where a part of the place is drawn (x, y, width, height), from where SSX 3
/// draws it. Measured on a picture of SSX Tricky's HUD: "/6" is 0.53 of the
/// digit's height and stands on the digit's line, right behind it.
pub fn place_box(ra: u32, was: [f32; 4]) -> [f32; 4] {
    let [x, y, w, h] = was;
    match ra {
        // The importer writes the digits narrower to fit SSX 3's boxes
        // (`SQUEEZE` in prepare.py): wide again here, from the right edge.
        PLACE_DIGIT_RA => [x - w * (PLACE_WIDEN - 1.0), y, w * PLACE_WIDEN, h],
        // "st", "nd", "rd", "th": a third of the digit's height on Tricky's
        // HUD, from the digit's top.
        PLACE_SUFFIX_RA => [x + 2.0, y, w * PLACE_ENDING, h * PLACE_ENDING],
        // Its picture is 22 x 39; SSX 3 draws it square.
        PLACE_SLASH_RA => [x + 2.0, y + h - PLACE_SMALL, PLACE_SMALL * 22.0 / 39.0, PLACE_SMALL],
        // A digit's picture (43 x 40, the digit at its right edge), a box
        // behind the "/": moved up to it.
        PLACE_TOTAL_RA => {
            let width = PLACE_SMALL * 43.0 / 40.0 * PLACE_WIDEN;
            [x - w + 2.0 + PLACE_SMALL * 22.0 / 39.0 - 1.0 - width * 0.34, y + h - PLACE_SMALL, width, PLACE_SMALL]
        }
        _ => was,
    }
}

/// Our overlay folder, if the importer has run.
fn overlay() -> Option<std::path::PathBuf> {
    ssx3_game::plugin_host::overlays()
        .iter()
        .find(|p| p.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "tricky-hud"))
        .cloned()
}

struct TrickyHud;

impl Plugin for TrickyHud {
    fn id(&self) -> &str {
        "tricky-hud"
    }

    fn install(&self, hooks: &mut Hooks<'_>) -> Result<(), HookError> {
        let [meter, layout, font] = parts(std::env::var("SSX3_TRICKY_HUD_PARTS").ok().as_deref());
        let atlas = overlay()
            .and_then(|root| std::fs::read_to_string(root.join("DATA/UI/TRHUD.MAP")).ok())
            .and_then(|text| Atlas::parse(&text));
        if atlas.is_none() && (meter || font) {
            eprintln!("[tricky-hud] no pictures: run `ssx3 plugins prepare tricky-hud`");
        }
        // The importer's files stand beside the overlay folder.
        let files = overlay().and_then(|root| root.parent().map(|content| content.join("files")));
        let (meter, font) = (meter && atlas.is_some(), font && files.is_some());
        if let Some(files) = files {
            if let Some(texture) = texture_file(meter, font) {
                serve("DATA/UI/OV_1.SSH", files.join(texture));
            }
            if font {
                for name in ["HUDFONT.SFN", "FEFONT.SFN"] {
                    serve(&format!("DATA/FONTS/{name}"), files.join(name));
                }
            }
        }
        *ATLAS.lock().unwrap() = atlas.filter(|_| meter);
        LAYOUT.store(layout, Ordering::Relaxed);
        FONT.store(font, Ordering::Relaxed);
        eprintln!("[tricky-hud] meter {meter}, layout {layout}, font {font}");
        if std::env::var("SSX3_TRICKY_HUD_LOG").is_ok_and(|v| v != "0" && !v.is_empty()) {
            *LOG.lock().unwrap() = Some(HashSet::new());
            LOGGING.store(true, Ordering::Relaxed);
        }
        *TEST_FILL.lock().unwrap() = std::env::var("SSX3_TRICKY_HUD_FILL").ok().and_then(|v| v.parse().ok());
        KEEP_BARS.store(std::env::var("SSX3_TRICKY_HUD_KEEP_BARS").is_ok_and(|v| v == "1"), Ordering::Relaxed);
        *TEST_LEVEL.lock().unwrap() = std::env::var("SSX3_TRICKY_HUD_LEVEL").ok().and_then(|v| v.parse().ok());
        *TEST_TIMER.lock().unwrap() = std::env::var("SSX3_TRICKY_HUD_TIMER").ok().and_then(|v| v.parse().ok());
        hooks.chain(HANDLE_BOOST_INPUT, boost_input, &PREV_BOOST)?;
        hooks.chain(DRAW_POSITION_PANEL, position_panel, &PREV_PANEL)?;
        hooks.chain(DRAW_METER_BAR, meter_bar, &PREV_BAR)?;
        hooks.chain(DRAW_STRETCHED_PANEL, stretched_panel, &PREV_PANEL_S)?;
        hooks.chain(FONT_DRAW_TEXT, speed_unit, &PREV_TEXT)?;
        hooks.chain(FONT_DRAW_TEXT_CENTERED, speed_number, &PREV_TEXT_C)?;
        hooks.chain(DRAW_FADING_TEXT, fading_text, &PREV_FADING)?;
        hooks.chain(DRAW_TEXT_ELEM, text_elem, &PREV_ELEM)?;
        if let Ok(v) = std::env::var("SSX3_TRICKY_HUD_PILL") {
            let n: Vec<f32> = v.split(':').filter_map(|a| a.parse().ok()).collect();
            if let [a, b, c, d, e] = n[..] {
                *PILL.lock().unwrap() = [a, b, c, d, e];
            }
        }
        if let Some(n) = std::env::var("SSX3_TRICKY_HUD_PILL_LAYER").ok().and_then(|v| v.parse().ok()) {
            PILL_LAYER.store(n, Ordering::Relaxed);
        }
        if let Ok(v) = std::env::var("SSX3_TRICKY_HUD_SPEED") {
            let n: Vec<f32> = v.split(':').filter_map(|a| a.parse().ok()).collect();
            if let [a, b, c] = n[..] {
                *SPEED.lock().unwrap() = [a, b, c];
            }
        }
        if LOGGING.load(Ordering::Relaxed) {
            let stubs = std::env::var("SSX3_TRICKY_HUD_STUB").unwrap_or_default();
            for (i, a) in stubs.split(',').filter_map(|a| u32::from_str_radix(a.trim().trim_start_matches("0x"), 16).ok()).take(4).enumerate() {
                hooks.chain(a, stub, &PREV_STUB[i])?;
                eprintln!("[tricky-hud] stubbed {a:#x}");
            }
            hooks.chain(GET_ELEM_POS, elem_pos, &PREV_POS)?;
        }
        hooks.chain(DRAW_SPRITE, sprite, &PREV_SPRITE)
    }
}

/// What `ssx3 plugins build` links in.
pub fn plugin() -> Box<dyn Plugin> {
    Box::new(TrickyHud)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = "atlas 256 256\ndisc 0 0 49 12\nball 50 0 35 32\npole 86 0 1 31\nt 0 33 34 25\n\
                       r 35 33 19 26\ni 55 33 17 31\nc 73 33 18 22\nk 0 65 25 34\ny 26 65 30 30\n\
                       lk 57 65 26 34\nli 0 100 17 31\nlt 18 100 35 24\nlr 54 100 19 27\nlc 74 100 18 22\nly 146 50 30 30\n";

    #[test]
    fn the_parts_are_named_by_letters_and_all_are_on_without_a_setting() {
        assert_eq!(parts(None), [true; 3]);
        assert_eq!(parts(Some("")), [false; 3]);
        assert_eq!(parts(Some("lf")), [false, true, true]);
        assert_eq!(parts(Some("m")), [true, false, false]);
        assert_eq!(texture_file(true, true), Some("OV_1.mf.SSH"));
        assert_eq!(texture_file(false, true), Some("OV_1.f.SSH"));
        assert_eq!(texture_file(true, false), Some("OV_1.m.SSH"));
        assert_eq!(texture_file(false, false), None);
    }

    #[test]
    fn the_map_is_read() {
        let a = Atlas::parse(MAP).unwrap();
        assert_eq!(a.disc, Rect { x: 0.0, y: 0.0, w: 49.0, h: 12.0 });
        assert_eq!(a.letters[5].x, 26.0);
    }

    #[test]
    fn a_map_with_a_picture_missing_is_refused() {
        assert_eq!(Atlas::parse(&MAP.replace("k 0 65 25 34\n", "")), None);
        assert_eq!(Atlas::parse(&MAP.replace("atlas 256 256\n", "")), None);
        assert_eq!(Atlas::parse(&MAP.replace("ball 50 0 35 32", "ball 50 0 35")), None);
    }

    #[test]
    fn discs_light_from_the_bottom_in_tricky_s_colours() {
        let a = Atlas::parse(MAP).unwrap();
        // pole, fourteen discs (drawn bottom up), ball, six letters
        let quads = layout(&a, 5, letters_for(0), 0.0, Ball::Still);
        assert_eq!(quads.len(), 1 + DISCS + 1 + 6);
        let discs: Vec<[f32; 4]> = quads[1..=DISCS].iter().map(|q| q.colour).collect();
        assert_eq!(&discs[..5], &[YELLOW, YELLOW, YELLOW, YELLOW, ORANGE]);
        assert!(discs[5..].iter().all(|c| *c == SILVER));
        assert_eq!(quads[DISCS + 1].colour, SILVER);
        let full = layout(&a, DISCS, letters_for(10), 0.0, Ball::Still);
        assert_eq!(full[DISCS].colour, RED);
        assert!(full[DISCS + 2..].iter().all(|q| q.colour == RED));
        assert_eq!((discs_for(0.0), discs_for(0.5), discs_for(1.0)), (0, 7, 14));
    }

    #[test]
    fn six_letters_tell_nine_uber_tricks() {
        use Letter::{Orange as O, Red as R, Silver as S, Yellow as Y};
        // no Uber time, and Uber time before the first Uber trick
        assert_eq!(letters_for(0), [S; 6]);
        assert_eq!(letters_for(1), [S; 6]);
        // the T takes three tricks
        assert_eq!(letters_for(2), [Y, S, S, S, S, S]);
        assert_eq!(letters_for(3), [O, S, S, S, S, S]);
        assert_eq!(letters_for(4), [R, S, S, S, S, S]);
        // then a red letter a trick
        assert_eq!(letters_for(5), [R, R, S, S, S, S]);
        assert_eq!(letters_for(8), [R, R, R, R, R, S]);
        assert_eq!(letters_for(9), [R; 6]);
        // the ninth trick has no letter: the word flashes
        assert_eq!(letters_for(10), [R; 6]);
        assert!(!flash(9, 0) && flash(10, 0) && !flash(10, 10));
    }

    #[test]
    fn the_ball_is_red_and_up_only_in_uber_time() {
        // No time left: silver and still, whatever the level (after a fall
        // SSX 3 keeps the level and zeroes the timer).
        assert_eq!(ball_for(0.0, false, 3.0), Ball::Still);
        assert_eq!(ball_for(-1.0, false, 3.0), Ball::Still);
        assert_eq!(ball_for(f32::NAN, false, 3.0), Ball::Still);
        assert!(matches!(ball_for(12.0, false, 3.0), Ball::Turning(a, _) if a == 3.0));
        assert_eq!(ball_for(0.0, true, 1.0), Ball::Turning(1.0, LIFT * LIFT_SCALE), "SUPER UBER spelled");
        // Up within 0.7 s, then down with the time.
        assert_eq!(lift_for(20.0), 0.0);
        assert!((lift_for(19.65) - 20.0).abs() < 0.01);
        assert!((lift_for(19.3) - 40.0).abs() < 0.01);
        assert!((lift_for(9.65) - 20.0).abs() < 0.01);
        assert!(lift_for(0.1) < 0.3 && lift_for(0.0) == 0.0);
        // It turns the faster the lower it stands.
        assert_eq!(turn_step(LIFT), 0.0);
        assert!(turn_step(10.0) > turn_step(30.0));
        assert!((turn_step(0.0) - TURN_STEP * std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let a = Atlas::parse(MAP).unwrap();
        // At rest it is edge-on; turning it goes from its full face to
        // its edge and comes back mirrored.
        let one = |b| ball_quads(a.ball, [100.0, 50.0], b)[0];
        assert_eq!(one(Ball::Still).size, BALL_SIZE);
        assert_eq!(one(Ball::Still).colour, SILVER);
        let quarter = std::f32::consts::FRAC_PI_2;
        assert_eq!(one(Ball::Turning(0.0, 0.0)).size[0], BALL_FACE);
        assert!((one(Ball::Turning(quarter, 0.0)).size[0] - BALL_EDGE).abs() < 0.01);
        assert_eq!(one(Ball::Turning(0.0, 0.0)).colour, RED);
        assert!(one(Ball::Turning(0.5, 0.0)).src.w > 0.0 && one(Ball::Turning(2.5, 0.0)).src.w < 0.0);
        // Ball, letters and the pole's top go up together.
        let rest = layout(&a, 5, letters_for(3), 0.0, Ball::Still);
        let up = layout(&a, 5, letters_for(3), 0.0, Ball::Turning(0.0, 10.0));
        assert_eq!(rest[0].pos[1] - up[0].pos[1], 10.0);
        assert_eq!(up[0].size[1] - rest[0].size[1], 10.0);
        let last = rest.len() - 1;
        assert_eq!(rest[last].pos[1] - up[last].pos[1], 10.0);
        assert_eq!(rest[5].pos, up[5].pos, "the discs stay");
    }

    #[test]
    fn the_riders_stand_on_the_digit_s_line_behind_the_slash() {
        let slash = place_box(PLACE_SLASH_RA, [60.0, 42.0, 20.0, 20.0]);
        let total = place_box(PLACE_TOTAL_RA, [80.0, 42.0, 20.0, 20.0]);
        // both end where SSX 3's ended: on the digit's line
        assert_eq!((slash[1] + slash[3], total[1] + total[3]), (62.0, 62.0));
        assert!(slash[3] > 20.0 && total[3] == slash[3]);
        // the number begins before the slash's box ends: they touch
        assert!(total[0] < slash[0] + slash[2] && total[0] > slash[0]);
        // the digit grows to the left only
        let digit = place_box(PLACE_DIGIT_RA, [20.0, 20.0, 40.0, 42.0]);
        assert_eq!(digit[0] + digit[2], 60.0);
        assert!(digit[2] > 40.0);
        // the ending is smaller and ends above the "/"
        let ending = place_box(PLACE_SUFFIX_RA, [60.0, 20.0, 40.0, 22.0]);
        assert!(ending[1] == 20.0 && ending[1] + ending[3] < slash[1]);
        assert_eq!(place_box(0, [1.0, 2.0, 3.0, 4.0]), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn everything_slides_together() {
        let a = Atlas::parse(MAP).unwrap();
        let moved = layout(&a, 0, letters_for(3), 40.0, Ball::Still);
        let still = layout(&a, 0, letters_for(3), 0.0, Ball::Still);
        assert!(moved.iter().zip(&still).all(|(m, s)| m.pos[0] == s.pos[0] + 40.0 && m.pos[1] == s.pos[1]));
    }
}
