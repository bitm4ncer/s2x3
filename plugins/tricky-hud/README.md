# tricky-hud

SSX Tricky's race HUD in SSX 3: the boost meter in place of the spring meter
on the right (the pole of fourteen discs that light up yellow, orange and red
from the bottom, the ball on top and the TRICKY letters in an arc above), the
trick points on Tricky's yellow pill, Tricky's layout of speed, time and
place, and Tricky's font in the HUD and the menus. A plugin of
[ssx3-decomp](https://github.com/andersfischernielsen/ssx3-decomp).

In use: played by the owner in races and freestyle events. What is not done
yet is listed under "Not done".

## How it works

- `prepare/prepare.py` reads `DATA/TEXTURES/HUDGAME.SSH` from your SSX Tricky
  disc and `DATA/UI/OV_1.SSH` from your SSX 3 disc, and paints Tricky's
  silver disc, ball, pole and six letters into SSX 3's HUD texture, where the
  spring meter's pictures are.
- `src/lib.rs` draws the game's four meter bars see-through, leaves out the
  ball, and draws the Tricky pictures through the game's own sprite function,
  coloured as Tricky colours them. On a wide screen the meter moves to the
  edge with the rest of the HUD.

## Use

Link this folder to `plugins/tricky-hud` in the ssx3-decomp checkout, then

    ssx3 plugins prepare tricky-hud
    ssx3 plugins build

Three parts are chosen on their own with `SSX3_TRICKY_HUD_PARTS`, a letter
each (all of them when it is not set): `m` the meter (discs, ball, TRICKY
letters, the pill behind a trick's points), `l` the layout (speed in one
line with the time below it; with the font, the place in Tricky's yellow),
`f` the font (HUD and menu fonts, the HUD's lettering). The importer writes
the HUD texture once per choice of meter and font under `files/`, and the
plugin's code serves the chosen one. To play without any of it, leave the
plugin out (`SSX3_PLUGINS`). The s2X3 launcher sets both from the HUD card
in its Tricky tab (switches "Tricky meter", "Layout", "Font").

## Layout

The race time moves from the top middle to the bottom left, under the speed,
as in SSX Tricky (the plugin rewrites the positions in the game's HUD layout
records). Place, score and the progress pole already stand where Tricky has
them.

## The letters

SSX 3 spells nine letters (UBER, then SUPER), SSX Tricky six. The T takes
the first three Uber tricks, in the meter's colours from the bottom (yellow,
orange, red); after that every trick adds one red letter. The meter reads
the rider's Uber level:

| Uber level | SSX 3 shows | Here |
| --- | --- | --- |
| 0 | nothing | silver letters, silver ball |
| 1 (Uber time starts) | dim letters | the ball turns, yellow |
| 2, 3, 4 | U, B, E | the T yellow, orange, red |
| 5, 6, 7, 8, 9 | R, S, U, P, E | R, I, C, K, Y turn red, one a trick |
| 10 | R (SUPER UBER) | the whole word blinks between red and dark red |

The ball has the T's colour and turns faster once Super Uber tricks are open
(level 5). At rest it stands edge-on, as on Tricky's HUD; turning, it goes
like a coin from its full round face to its edge and back, mirrored on every
other half turn. SSX 3's "S" under the meter (lit while the
rider rides switch) is gone: the importer clears its picture. SSX 3's own letters, the
white cards under them and the glow over the meter are not drawn.

Unlit letters are Tricky's silver pictures. Lit letters are Tricky's own
lit pictures (bolder, with a shadow; the T lies), turned grey by the
importer so that the code can colour them. Their places and size come from
fitting each picture onto a screenshot of SSX Tricky.

## Other elements

- Everything SSX 3 writes is in SSX Tricky's slanted font, in the HUD and in
  the menus: the importer writes Tricky's `TITLE.SFN` in the place of SSX 3's
  `HUDFONT.SFN` and `FEFONT.SFN` (`tools/sfn.py` reads and writes the font
  files). Tricky's font has no "?", no accents and a few other characters
  less; those glyphs come from the font it replaces, brought to its size,
  slanted and a little bolder.
- SSX 3 keeps some lettering as pictures: the place's digits and endings,
  "GO!", "FINISH!", "CHECKPOINT", "TIME BONUS", "TIME'S UP", "KNOCKDOWN",
  "BIG CHALLENGE", "STYLE BONUS", "OFF LIMITS" and "MONSTER TRICK". The
  importer writes each again in Tricky's font, in the old picture's colours
  and place (`LETTERING` in `prepare/prepare.py`). "STYLE BONUS" gets a
  shadow down and to the right and no line around it, like the "+900" of the
  font that stands above it.
  Each lettering stays inside the part of the picture the game cuts out for
  it (`DRAWN`, `CUT_OUTS`; read from the HUD table in a RAM dump), so no
  letter is cut off at its edge; `tools/test_lettering.py` checks that.
- The place (top left) is Tricky's: a yellow digit with a dark rim, a small
  "st"/"nd"/"rd"/"th" beside it, "/6" in white. SSX 3 draws "/" and the
  number of riders small and a box apart; the plugin draws them at Tricky's
  proportions (measured on a picture of its HUD): a good half of the digit's
  height, on the digit's line, touching, with the ending above them.
- While the radio's box is at the bottom left, the race time is not drawn
  (SSX 3 takes its speed away there itself; the time would show under the
  box).
- The speed is one line ("47 mph"): the number ends at a fixed place and the
  unit follows it, instead of the unit under the number.
- The race time sits bottom left under the speed, starting where it starts.
- A trick's running points (top middle) stand on Tricky's yellow pill: the
  pill's end comes from Tricky's texture, the code turns it around for the
  other end and stretches one column between them. SSX 3 writes the points
  as a text element (index 18 of the HUD's table); the pill is drawn before
  the game starts that text, in a layer below it (sprites are sorted by
  layer, and the text's shadow must stay above the pill), and the text is
  lifted onto it and written in full white (the game's white is light grey).
- SSX 3 draws stars under the points and colours them by what the trick is
  worth. They are not drawn; the pill takes their colour instead. Found by
  the star's picture in the HUD texture and its place on the HUD, not by its
  caller. Not seen working: a scripted run does not reach the points at
  which the stars appear.
- Money in the career (top right) is the score's text element and so written
  in Tricky's font; nothing else is changed there.

## Not done

- The points a landed trick earns still rise from the rider and burst the
  way SSX 3 does it (`HUD_DrawWobbleText`), without a pill.
- The points on the pill are SSX 3's size; Tricky's are larger.
- The progress pole on the left is SSX 3's.
- Pictures that are not lettering (logos, signs in the world) are untouched.
- Only the single-player HUD.

## Checked

A race (Snow Jam) headless at 1440x1080 and 1920x1080. Boost and Uber level
were written to the rider with `SSX3_TRICKY_HUD_FILL` and
`SSX3_TRICKY_HUD_LEVEL`: the discs, letters and
ball take the colours in the table above (levels 0, 2, 4, 6, 9, 10), SSX 3's letters and its glow at
level 10 are gone, the place is yellow, the texts are in Tricky's font, the
speed is one line with the time under it (also at 4:3).
Without the two switches the meter shows the rider's own boost (empty at the
start).

Not checked: boost and Uber tricks earned by playing (a scripted run cannot
do tricks), the glow while boosting below the top level, a whole race, other
modes than a race, the unit tests in `src/lib.rs` (the engine crate does not
build for a standalone test run).

Test switches: `SSX3_TRICKY_HUD_LOG=1` (what the HUD draws),
`SSX3_TRICKY_HUD_FILL`, `SSX3_TRICKY_HUD_LEVEL`,
`SSX3_TRICKY_HUD_KEEP_BARS=1` (SSX 3's meter stays under Tricky's), and with
logging `SSX3_TRICKY_HUD_STUB=<hex address>` (a game function does nothing).
- Big air (`ABA1`) with scripted jumps and grabs, 16:9 and 4:3: the pill with
  the running points on it while the rider is in the air, no pill otherwise.
- Career freeride, 16:9: money and the collectible count in Tricky's font.
- With the fonts and lettering (16:9, and the race start also at 4:3): race
  start with the radio's box, countdown and "GO!", the place from 1st to 6th,
  a crash ("RECOVER"), big air with tricks, the pause menu, the main menu,
  Select Character, the career's freeride HUD and its Transport screens. No
  text in SSX 3's font was left in these, and nothing was missing.
- Uber levels 1, 2, 3, 4, 5, 9, 10 written to the rider: the letters as in
  the table; at level 5 the ball goes from full face to edge over twelve frames.
- `tools/test_sfn.py`: 12 tests of the font reader and writer, on fonts made
  up in the tests.

Not seen: trick names and bonus messages of a landed trick (scripted runs
crash their landings; they are written with one of the two fonts), "FINISH!"
and the other lettering pictures except "GO!" and the place in a game, and
menus other than the ones named.
