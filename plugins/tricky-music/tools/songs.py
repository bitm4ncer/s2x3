"""The song lists (`DATA/CONFIG/MUSIC.INF`) and SSX Tricky's songs per course
(`DATA/CONFIG/MUSICMAP.INF`)."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

#: SSX 3's music player holds 64 songs (a 64-bit enable mask).
SONG_LIMIT = 64
#: Tricky's front-end music: not a course song.
MENU_SONGS = {"menu", "quadmenu"}
#: Fields of a Tricky song that mean the same in SSX 3's list.
KEPT = {"BPM", "DELAYCOUNT", "DELAYTIME", "DELAYFEEDBACK", "DELAYLEVEL", "PATHLEVEL", "ASYNCLEVEL",
        "WHOLE", "QUARTER", "EIGHTH", "SIXTEENTH"}


#: Who performs each song, by the stem of its files. The disc names no
#: artists; these are the credits of a fan's listing of the in-game
#: soundtrack (archive.org, "SSX Tricky - In-game soundtrack (2001)").
#: A song that is not here gets the album's name as its artist.
ALBUM = "SSX Tricky"
ARTISTS = {
    "bassinvader": "John Morgan",
    "shakemomma": "Skank",
    "ginandsin": "John Morgan",
    "systemover": "DJ Huda Hudia",
    "kingbeat": "Aphrodite",
    "reality": "The Forth",
    "smartbomb": "BT",
    "adamsrev": "John Morgan",
    "peaktime": "Rasmus",
    "bburner": "Mix Master Mike",
    "downtime": "John Morgan",
    "hiphop": "BT & Tsunami One",
    "moveit": "Plump DJs",
    "topbomb": "John Morgan",
    "finsym": "Hybrid",
    "songfordot": "Space Raiders",
    "superwoman": "Rasmus",
    "slayboarder": "Mix Master Mike",
    "slaybreak": "Mix Master Mike",
}


@dataclass
class Song:
    name: str
    fields: list[tuple[str, str | None]] = field(default_factory=list)   # key, value (None: a switch)

    def get(self, key: str) -> str | None:
        return next((v for k, v in self.fields if k.upper() == key), None)

    @property
    def stem(self) -> str:
        """`systemover` for `PATHDATA = "systemover.mpf"`."""
        path = self.get("PATHDATA") or ""
        return path.strip('"').rsplit(".", 1)[0].lower()


def parse(text: str) -> list[Song]:
    """The sections of an INF file, in order ([GLOBAL] included)."""
    songs: list[Song] = []
    for raw in text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        header = re.fullmatch(r"\[(.+)\]", line)
        if header:
            songs.append(Song(header.group(1)))
        elif songs:
            key, eq, value = line.partition("=")
            songs[-1].fields.append((key.strip(), value.strip() if eq else None))
    return songs


def course_songs(text: str) -> dict[str, list[str]]:
    """MUSICMAP.INF: course code -> the song name prefixes listed for it."""
    return {s.name.upper(): [v.strip('"') for k, v in s.fields if k.upper() == "SONG" and v]
            for s in parse(text)}


def resolve(prefix: str, songs: list[Song]) -> int | None:
    """The song a MUSICMAP prefix names (`Board` -> `Boardburner`)."""
    wanted = prefix.lower()
    exact = [i for i, s in enumerate(songs) if s.name.lower() == wanted]
    if exact:
        return exact[0]
    return next((i for i, s in enumerate(songs) if s.name.lower().startswith(wanted)), None)


#: The music player keeps 10 characters of a song's section name.
NAME_LENGTH = 10


def section_name(song: Song, prefix: str) -> str:
    return (prefix + song.stem)[:NAME_LENGTH]


def entry(song: Song, prefix: str) -> str:
    """A Tricky song as a section of SSX 3's list. It is offered in the
    front end's playlist (`ADDTOFE = 1`); behind the game's own songs, so
    the saved playlist bits keep their songs. The plugin's code makes it
    owned and keeps its tick out of the save (`src/playlist.rs`)."""
    lines = [f"[{section_name(song, prefix)}]", "    ADDTOFE = 1", f'    TITLE = "{song.name}"',
             f'    ARTIST = "{ARTISTS.get(song.stem, ALBUM)}"', f'    ALBUM = "{ALBUM}"',
             f'    PATHDATA = "{prefix}{song.stem}.mpf"', f'    MUSDATA = "{prefix}{song.stem}.mus"']
    for key, value in song.fields:
        if key.upper() in KEPT:
            lines.append(f"    {key} = {value}" if value is not None else f"    {key}")
    lines += ["    LOWPASS = 36000", "    SONGBIG = 2"]
    return "\r\n".join(lines) + "\r\n"
