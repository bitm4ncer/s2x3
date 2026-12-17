# tricky-records

Best times and high scores for plugin courses in SSX 3, as a plugin of
[ssx3-decomp](https://github.com/andersfischernielsen/ssx3-decomp).

A plugin event (a Tricky course, say) runs on one of the game's own events,
and the engine keeps its results off the memory card: otherwise a run on
Garibaldi would land in Snow Jam's record table. So nothing remembers them.
This plugin does. It works for the events of any plugin, not only Tricky's.

It keeps the game's own events the same way, as `ssx3/<course code>:<event>`
(`ssx3/ARA1:0` is Snow Jam's race). The game has its records on the memory
card, but nothing outside the game reads them there; this file is where a
launcher finds them. Only runs finished with the plugin loaded are in it.

## What it keeps

When a player finishes an event, one line per event and rider in a file
beside the memory card in use, `<card>.tricky-records.tsv`:

| column | |
| --- | --- |
| event | `<plugin>/<event>` |
| kind | `race` or `freestyle` |
| name | the event's name |
| time_ms | the best race time in milliseconds (races only) |
| score | the highest score |
| place | the best place, 1 for first |
| runs | how many finished runs |
| last | when the last one finished (seconds since 1970) |
| discipline | "Race", "Big Air", "Slopestyle", "Super Pipe", "Backcountry race", "Backcountry freestyle" for the game's own events; empty for a plugin's |
| rider | the first player's character ("Kaori"); empty in lines from before riders were kept |

An event's record is the best of its lines. A medal is not kept: whoever
shows the file can read it from the best place.

Time and score improve each on their own: a slower run with more points
keeps the old time and takes the new score. The memory card itself is never
written. With no memory card file (`SSX3_MEMCARD=none`) nothing is kept.

The game does not show these records. The s2X3 launcher lists them with the
card's profile.

## How

`src/lib.rs` wraps two game functions the engine's career guard also wraps,
`BEScoreInt_SubmitRaceResult` (0x154ab8) and `BEScoreInt_SubmitPlacement`
(0x154ee8). The game calls them for a normal race, not for a replay. From
the rider's race stats it reads the clock (+0x6c, 60 a second from the start
of the countdown), the countdown's length (+0x60, milliseconds) and the
score (+0x9c).

The race time is the clock less the countdown. Measured on Snow Jam: 14145
at the finish, 3333.33 of countdown, 3:52.41; the results screen shows
03:52. The game shows whole seconds only, so the hundredths are this
plugin's reading and not checked against anything the game shows.

`SSX3_TRICKY_RECORDS_LOG=1` prints what the two functions were handed.

## Tests

`src/records.rs` (the file and what counts as better) knows nothing of the
game:

    rustc --edition 2021 --test src/records.rs -o /tmp/records-test && /tmp/records-test

## Not done

- No progression: no medals, nothing to unlock.
- Two players: both results go to the first player's character.
- The game's free ride and career challenges are not kept (no event type of
  the event select tables).
- Checked for the game's own events: Snow Jam's race (as Psymon, 4:02.65)
  and Crow's Nest's big air (as Kaori), each booted with `SSX3_EVENT`. Not
  checked: events started from the menus or in the career, the backcountry.
- Nothing in the game shows a record.
- A freestyle event's time is not kept.
