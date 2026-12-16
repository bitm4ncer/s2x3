# Plugin events: their own course figures on the loading screen [local]

## Symptom

On a plugin event (SSX Tricky courses), the loading screen showed the
template event's figures: every Tricky race said "Difficulty: Beginner,
Vertical drop: 6946 feet, Course length: 11155 feet" (Snow Jam's).

## Cause

`cGameLoadState_SetupQPWidget` (0x2464e8) reads both figures from two tables
of 17 words in feet, one entry per track (course lengths at 0x47bae0, vertical
drops at 0x47bb28), and the difficulty from `0x144d18(iface, track)`
(0 beginner, 1 intermediate, 2 expert). A plugin event runs on its template's
track, so it gets the template's entries.

## Change (engine checkout, uncommitted)

- `ssx3-plugin` manifest: `[[event]]` takes optional `length_m`,
  `vertical_drop_m` (metres) and `difficulty` (`beginner` | `intermediate` |
  `expert`); the catalog carries them as `CourseStats`.
- `pluginmenu.rs`: around `SetupQPWidget`, the plugin event's figures are
  written into both tables (all 17 entries, in feet) and put back afterwards;
  `0x144d18` answers the plugin's difficulty only during that call.
- `event_boot::Loading` carries the figures.
- `plugins/tricky/plugin.toml`: Tricky's own figures from its English text
  (`DATA/LANG/AMERICAN.LOC`), Super Expert shown as Expert.

## Checked

- Headless boots into Elysium Alps (Intermediate, 8219 ft, 22635 ft),
  Snowdream (Beginner, 2710 ft, 9383 ft), Untracked and Snow Jam (unchanged:
  6946 ft, 11155 ft).
- `ssx3-plugin` tests (32, one new) and the `ssx3-game` plugin menu tests.

## Open

- Untracked has no length in Tricky ("Unknown"); it shows the template's.
- Alaska's figures (3400 m, 2105 m) are matched by order in the text file
  only.
