# Plugins cannot play sound of their own

Date: 2026-12-14
Engine: `ssx3-decomp`, checkout on `s2x3/local-play` (uncommitted change)
Status: `[local]` - not proposed upstream, no PR

## Symptom

A plugin has no way to play a sound the game has no bank for. The plugin
API offers hooks, event listeners, file overlays and read replacement, but
nothing that reaches the audio output.

The case that needs it: `tricky-music` (`plugins/tricky-music` in s2X3) rebuilds
what SSX Tricky plays while the rider is Tricky: the three samples of
`tricky.bnk` and the beat loop from the song's loop bank. SSX 3 has neither
bank. Appending the patches to one of SSX 3's banks would mean replacing a
file inside `AUDIO.BIG`, which the SSX Tricky courses plugin already
replaces (`mtn.bnk`); two plugins cannot both own that archive.

## Change (local)

`crates/ssx3-iop/src/voices.rs` (new), wired into `Sink::push` in
`audio.rs`: extra PCM voices mixed into every block the SPU2 hands to the
sink. `play`, `queue`, `left`, `playing`, `set_gain`, `stop`, `stop_all`;
a clip is stereo at its own rate, resampled to 48 kHz. The voices run on
emulated time (they pause with the machine) and are part of an `SSX3_WAV`
recording. With no voice playing the sink does what it did before.

## Checked

- `cargo test -p ssx3-iop`: the five new unit tests of `voices` pass.
- Headless race with `tricky-music`, meter filled by its test switch,
  `SSX3_WAV` recording searched by correlation: the loop, the warn sample
  and the end sample are in the recording at the logged moments (warn and
  end 2.70 s apart) at level 0.85; in a second run the letter sample.

## Not checked

- The real audio device (only the WAV path was looked at).
- The engine's differential tests and RAM gate were not run.

## Launcher

The launcher does not depend on this. `tricky-music` looks for
`crates/ssx3-iop/src/voices.rs` at build time (`build.rs`) and builds
without the samples on an engine that lacks it: the songs still play.
