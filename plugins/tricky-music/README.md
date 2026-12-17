# tricky-music

SSX Tricky's course music in SSX 3. On a course of the SSX Tricky courses
plugin, the game plays the songs SSX Tricky plays there, with the changes of
intensity the songs were written with. Everything else keeps SSX 3's music.

## What it does

- **Importer** (`prepare/prepare.py`): reads both discs and writes, to the
  plugin's cache folder,
  - SSX 3's second music archive with 19 Tricky songs added,
  - SSX 3's song list with those songs at the end,
  - a table of which song belongs to which course (from Tricky's own list).
- **Code** (`src/lib.rs`): one hook on the music player. While a Tricky course
  is played, the playlist's turn goes to one of that course's songs.

The songs' audio is used as it is on the disc. Their control files (EA
Pathfinder maps) are version 3.1 in SSX Tricky and version 4 in SSX 3; the
importer rewrites them (`tools/pathfinder.py` describes both).

## Options

| Variable | |
| --- | --- |
| `SSX3_TRICKY_MUSIC=<COURSE>` | Play that course's songs on every event, also on SSX 3's own (`GARI`, `SNOW`, `ELYSIUM`, `MESA`, `MERQUERY`, `MEGAPLEX`, `ALOHA`, `ALASKA`, `UNTRACKED`, `PIPE`, `TRICK`) |
| `SSX3_TRICKY_MUSIC=all` | Only the added songs on every event; a Tricky course keeps its own |
| `SSX3_TRICKY_MUSIC=mix` | The added songs share the turns with the songs of SSX 3's playlist |
| `SSX3_TRICKY_MUSIC=off` | no Tricky songs anywhere: the game's own music |
| `SSX3_TRICKY_MUSIC_LOG=1` | Log every song start |

## Limits

- **Disk:** the game opens songs only inside its two music archives, so the
  importer writes a full copy of one with the songs added: about 0.9 GB.
- **64 songs:** SSX 3's player holds 64 songs and has 45. 19 of Tricky's 21
  fit; its two menu songs are left out.
- **Events:** only "start" is carried over. A song runs through its sections
  and follows the game's intensity; what SSX Tricky did on a crash, at the
  finish or for the tutorial is not mapped to SSX 3's events yet.
- **Trick loops:** Tricky's loop banks are not used; a Tricky song has no loops.
- **Front end:** the songs are not offered in the playlist menu.

## Checked

Scripted runs of the engine with the read log and the recorded sound:

- `tricky/garibaldi` and `tricky/snowdream-freestyle` start one of their
  course's songs and stream it;
- an SSX 3 race with the plugin loaded plays the song it played without it;
- the menus read and sound the same as without the plugin;
- a converted song plays at its tempo (138.6 BPM for System Overload).

Not checked: starting a course from the Select Peak screen, a whole song to
its end, a saved game after playing with the plugin.

## Tests

```sh
python3 -m unittest discover -s tools    # maps, song list, archive: no disc needed
cargo test                               # with the folder inside ssx3-decomp/plugins/
```

## The Tricky samples and loop

While one of the added songs plays, the plugin also plays what SSX Tricky
plays over its music while the rider is Tricky, rebuilt from SSX Tricky's
code (`src/cues.rs` has the rules and where they come from):

- the three samples of `tricky.bnk`: an Uber trick during Uber time, the
  time running out (below 2.7 s), the time over;
- the song's loop: one phrase of its loop bank, on the song's beat, twice
  through, when Uber time starts.

SSX 3's Uber time stands in for SSX Tricky's Tricky time (same 20 s timer),
the Uber level for the letters.

This part needs an engine with extra voices (`crates/ssx3-iop/src/voices.rs`,
a local change so far). On an engine without it the plugin builds without
this part.

Not rebuilt: the loop going on during SSX Tricky's big-air effect, the
other phrases of the loop banks (SSX Tricky plays them outside Tricky
time), the announcer's line. "Finished Symphony" has no loop (its bank has
no fourth phrase).

## The added songs in the game's playlist

The added songs are part of SSX 3's own song list (`ADDTOFE = 1`): owned
without buying, and ticked for the playlist like any other song. With the
radio set to the playlist the game plays the ticked ones on its own.

Nothing of this is written to the save. The save keeps the game's songs and
ticks; the ticks of the added songs are kept in
`<memory card>.tricky-playlist` beside the card (`src/playlist.rs`).

Checked headless only: with the added songs ticked (test switch
`SSX3_TRICKY_MUSIC_TEST=playlist`) three SSX 3 events each started one of
them by the game's own choice. The Request Line screen itself has not been
looked at with the longer list.
