#!/usr/bin/env python3
"""Make SSX Tricky's course music playable in SSX 3, from the user's two discs.

Run by `ssx3 plugins prepare tricky-music` (docs/plugins.md of ssx3-decomp):
`SSX3_PLUGIN_DISC` is the SSX Tricky image, `SSX3_BASE_DISC` the SSX 3 image,
`SSX3_PLUGIN_OUT` where to write. Everything written is derived from those
discs and stays in the cache.

Written under `overlay/`:

- `DATA/AUDIO/MUSIC2.BIG`: SSX 3's second music archive with the Tricky songs
  added. The game only opens songs inside its two archives, so the whole
  archive is copied (about 0.9 GB with the songs).
- `DATA/CONFIG/MUSIC.INF`: SSX 3's song list with the Tricky songs at the end.
- `DATA/CONFIG/TRMUSIC.MAP`: which of those songs belong to which course, for
  the plugin's code (`<course> <song index>...` per line).

Written under `sounds/`, for the plugin's code to play (`src/sounds.rs`; SSX 3
has no sound bank for either):

- the samples SSX Tricky plays over its music while the rider is Tricky,
  decoded (`tricky-<patch>.pcm`, and `trickyut-<patch>.pcm` for Untracked);
- `loop-<song index>.pcm`: the phrase of a song's loop bank (`LOOPDATA`) that
  SSX Tricky plays when the rider becomes Tricky, beat by beat, as it plays
  it: twice through, at the song's `AsyncLevel`.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))

import bank  # noqa: E402
import disc  # noqa: E402
import pathfinder  # noqa: E402
import songs  # noqa: E402

PREFIX = "tr_"
ARCHIVE = "DATA/AUDIO/MUSIC2.BIG"


SOUND_ARCHIVE = "DATA/AUDIO/AUDIO.BIG"
SOUND_BANKS = ("tricky", "trickyut")


def prepare_sounds(tricky_iso: Path, out: Path) -> int:
    """Decode the Tricky samples to `out/sounds`. How many were written."""
    sounds = out / "sounds"
    sounds.mkdir(parents=True, exist_ok=True)
    for old in sounds.glob("*.pcm"):
        old.unlink()
    written = 0
    with tricky_iso.open("rb") as image:
        archive = disc.Big(image, *disc.locate(image, SOUND_ARCHIVE))
        for name in SOUND_BANKS:
            offset, size = archive.find(f"{name}.bnk")
            image.seek(offset)
            data = image.read(size)
            for patch, fields in bank.patches(data).items():
                rate, frames = bank.sample(data, fields)
                (sounds / f"{name}-{patch}.pcm").write_bytes(bank.pcm(rate, frames))
                written += 1
    return written


def number(song: songs.Song, key: str, default: float) -> float:
    try:
        return float((song.get(key) or "").strip('"') or default)
    except ValueError:
        return default


# SSX Tricky plays the Tricky phrase twice, then the loop ends by itself.
LOOP_PASSES = 2


def prepare_loops(tricky_iso: Path, out: Path, tricky: list[songs.Song], first: int) -> int:
    """Render each song's Tricky phrase to `out/sounds/loop-<index>.pcm`.

    A loop bank holds `PhrasesPerBank` phrases of `BeatsPerPhrase` one-beat
    slices, `PhraseAlign` slots apart (and further ones after them). With
    the rider Tricky the game plays the last of those phrases."""
    sounds = out / "sounds"
    written = 0
    with tricky_iso.open("rb") as image:
        archives = [disc.Big(image, *disc.locate(image, path)) for path in (SOUND_ARCHIVE, "DATA/AUDIO/MUSIC.BIG")]
        for index, song in enumerate(tricky, first):
            name = (song.get("LOOPDATA") or "").strip('"')
            bpm = number(song, "BPM", 120.0)
            phrase = int(number(song, "PHRASESPERBANK", 4)) - 1
            beats = int(number(song, "BEATSPERPHRASE", 8))
            align = int(number(song, "PHRASEALIGN", 16))
            level = number(song, "ASYNCLEVEL", 100.0) / 100.0
            if not name or bpm <= 0 or phrase < 0 or beats <= 0:
                continue
            found = None
            for archive in archives:
                try:
                    found = archive.find(name)
                    break
                except disc.FormatError:
                    continue
            if found is None:
                print(f"[tricky-music] {song.name}: {name} is not on the disc, no loop", file=sys.stderr)
                continue
            image.seek(found[0])
            data = image.read(found[1])
            slots = bank.patches(data)
            wanted = [phrase * align + beat for beat in range(beats)]
            if any(slot not in slots for slot in wanted):
                print(f"[tricky-music] {song.name}: {name} has no phrase {phrase}, no loop", file=sys.stderr)
                continue
            decoded = [bank.sample(data, slots[slot]) for slot in wanted]
            rate = decoded[0][0]
            frames = bank.render([frames for _, frames in decoded], rate, bpm, LOOP_PASSES, level)
            (sounds / f"loop-{index}.pcm").write_bytes(bank.pcm(rate, frames))
            written += 1
    return written


def prepare(tricky_iso: Path, ssx3_iso: Path, out: Path) -> None:
    overlay = out / "overlay"
    ready = out / "ready"
    ready.unlink(missing_ok=True)
    samples = prepare_sounds(tricky_iso, out)

    base_text = disc.read_file(ssx3_iso, "DATA/CONFIG/MUSIC.INF").decode("latin-1")
    base = [s for s in songs.parse(base_text) if s.name.upper() != "GLOBAL"]
    tricky = [s for s in songs.parse(disc.read_file(tricky_iso, "DATA/CONFIG/MUSIC.INF").decode("latin-1"))
              if s.name.upper() != "GLOBAL" and s.name.lower() not in songs.MENU_SONGS]
    room = songs.SONG_LIMIT - len(base)
    if len(tricky) > room:
        print(f"[tricky-music] the game holds {songs.SONG_LIMIT} songs: {len(tricky) - room} left out", file=sys.stderr)
        tricky = tricky[:room]
    names = [songs.section_name(s, PREFIX).lower() for s in tricky]
    if len(set(names)) != len(names) or set(names) & {s.name[:songs.NAME_LENGTH].lower() for s in base}:
        raise disc.FormatError("two songs would share a name in the game's song table")
    courses = songs.course_songs(disc.read_file(tricky_iso, "DATA/CONFIG/MUSICMAP.INF").decode("latin-1"))

    loops = prepare_loops(tricky_iso, out, tricky, len(base))

    (overlay / "DATA/AUDIO").mkdir(parents=True, exist_ok=True)
    (overlay / "DATA/CONFIG").mkdir(parents=True, exist_ok=True)

    with tricky_iso.open("rb") as tricky_image, ssx3_iso.open("rb") as ssx3_image:
        source = disc.Big(tricky_image, *disc.locate(tricky_image, "DATA/AUDIO/MUSIC.BIG"))
        target = disc.Big(ssx3_image, *disc.locate(ssx3_image, ARCHIVE))
        added: list[tuple[str, object]] = []
        for song in tricky:
            offset, size = source.find(f"{song.stem}.mpf")
            tricky_image.seek(offset)
            added.append((f"data\\audio\\{PREFIX}{song.stem}.mpf", pathfinder.convert(tricky_image.read(size))))
        for song in tricky:
            offset, size = source.find(f"{song.stem}.mus")
            added.append((f"data\\audio\\{PREFIX}{song.stem}.mus", (tricky_image, offset, size)))
        partial = overlay / (ARCHIVE + ".part")
        with partial.open("w+b") as archive:
            disc.extend_big(ssx3_image, target, archive, added)
        partial.replace(overlay / ARCHIVE)

    text = base_text.rstrip("\r\n\x1a") + "\r\n\r\n" + "\r\n".join(songs.entry(s, PREFIX) for s in tricky)
    (overlay / "DATA/CONFIG/MUSIC.INF").write_bytes(text.encode("latin-1"))

    lines = []
    for course, prefixes in courses.items():
        picks = [songs.resolve(p, tricky) for p in prefixes]
        indices = [len(base) + i for i in picks if i is not None]
        if indices:
            lines.append(f"{course} {' '.join(map(str, indices))}")
    (overlay / "DATA/CONFIG/TRMUSIC.MAP").write_text(f"songs {len(base)} {len(tricky)}\n" + "\n".join(lines) + "\n")

    ready.touch()
    print(f"[tricky-music] {len(tricky)} songs for {len(lines)} courses, {samples} Tricky samples, {loops} loops")


def main() -> int:
    try:
        prepare(Path(os.environ["SSX3_PLUGIN_DISC"]), Path(os.environ["SSX3_BASE_DISC"]),
                Path(os.environ["SSX3_PLUGIN_OUT"]))
    except KeyError as missing:
        print(f"[tricky-music] {missing} is not set: run `ssx3 plugins prepare tricky-music`", file=sys.stderr)
        return 2
    except (bank.FormatError, disc.FormatError, pathfinder.FormatError, OSError) as error:
        print(f"[tricky-music] {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
