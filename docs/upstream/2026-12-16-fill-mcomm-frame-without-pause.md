# Fill leaves the MCOMM frame uncropped when the game is not paused

Status: fixed locally `[local]`, engine branch `s2x3/local-play` (uncommitted).
No PR yet.

## Symptom

With "Menu aspect: Fill" (the default) on a 16:10 window, after a career
race the results' Quit asks "Save progress before quitting?" in the MCOMM
frame. That screen is shown as the squeezed 4:3 layer over the whole course:
a strip of the course on the left, the bottom bar overhanging, the right
side not covered. Every other menu fills the window.

## Cause

`ssx3-engine::render::menu_present` crops only `Screen::FrontEnd` and
`Screen::Paused`. `ssx3_core::view::screen` returns `Paused` only while the
game's pause flag (`gp-0x6a0` bit 0) is set. The pause menu sets it, so its
pages and popups were cropped; the screens after a race open the same MCOMM
frame (the PDA template, UI state `0x29`) over the course without that
flag, so they were presented as `Race` and not cropped.

## Fix

- `ssx3_core::view`: `mark_course_overlay()` / `course_overlay()`, a mark
  that lasts while the frame is drawn (two rendered frames, counted down in
  `layout_frame`), and `Screen::over_course(overlay)`, which turns `Race`
  into `Paused` while it is up.
- `ssx3-game::menu_layout::state`: marks the overlay when state `0x29` is
  drawn and the screen is not the front end (every aspect).
- `ssx3-engine::render::game_screen`: applies `over_course`. The race HUD
  placement (`ui::hud_slide_x`) and the Dynamic layout still read the raw
  screen.
- Headless: `SSX3_SHOT_PRESENT=1` logs the crop a window would apply per
  picture (`[present] <frame> <crop> <aspect>`), so Fill can be checked
  without a window.

Tests: `view::a_frame_over_the_race_is_shown_as_the_pause_menu`,
`view::a_course_overlay_lasts_while_drawn_and_one_frame_after`,
`render::fill_crops_the_mcomm_frame_over_a_race_without_a_pause`.

## Checked (headless, 1920x1200, Fill, plugins off)

- Riding on the mountain: no crop.
- Career pause menu and its pages (Transport, Session Menu, Message Center,
  Audio, Options), Quit Game, Save progress before quitting?, Transport
  from a station: cropped. All of these already had the pause flag.
- Direct-boot superpipe (`BHP1`): results, Records, Save Records and Quit
  Game after the run are drawn without the MCOMM frame over the course and
  stay uncropped, as before.

Not reproduced: the exact career path (finish a race, then Quit). Starting a
career event takes riding into its start gate, which scripted input does
not reach reliably. That screen draws the same state `0x29` the checked
popups mark (`overlay` set in the run), and only lacks the pause flag.
