"""SSX 3's menu layouts (`DATA/UI/*.LUI`) and their colours.

A LUI file is `IYF\\0`, a header, a table of screens (id, offset from the
table), the screens, each RefPack compressed, and two tables after them
whose places the header gives (at 16 and 20).

A screen holds lists of tagged values: (id u16, value u16) pairs, in its
layout records and in the state lists after them (what a row looks like
selected, unselected, disabled). A colour is four ids in a row: alpha,
red, green, blue, each 0..255. A simple element has one colour at id 0x0d;
the others have theirs from id 0x1a on, every nine ids (one per corner or
part of the element).
"""
from __future__ import annotations

import colorsys
import struct


class FormatError(ValueError):
    pass


def refpack_decode(data: bytes) -> bytes:
    if len(data) < 5 or data[1] != 0xFB or data[0] & 0xFE not in (0x10, 0x90):
        raise FormatError("not RefPack data")
    wide = 4 if data[0] & 0x80 else 3
    pos = 2 + (wide if data[0] & 1 else 0)
    size = int.from_bytes(data[pos:pos + wide], "big")
    pos += wide
    out = bytearray()

    def copy(literal: int, length: int, offset: int) -> None:
        nonlocal pos
        out.extend(data[pos:pos + literal])
        pos += literal
        if offset > len(out):
            raise FormatError("RefPack reference before the start")
        for _ in range(length):
            out.append(out[-offset])

    try:
        while True:
            b0 = data[pos]
            if b0 < 0x80:
                b1 = data[pos + 1]
                pos += 2
                copy(b0 & 3, ((b0 & 0x1C) >> 2) + 3, ((b0 & 0x60) << 3) + b1 + 1)
            elif b0 < 0xC0:
                b1, b2 = data[pos + 1], data[pos + 2]
                pos += 3
                copy(b1 >> 6, (b0 & 0x3F) + 4, ((b1 & 0x3F) << 8) + b2 + 1)
            elif b0 < 0xE0:
                b1, b2, b3 = data[pos + 1], data[pos + 2], data[pos + 3]
                pos += 4
                copy(b0 & 3, ((b0 & 0x0C) << 6) + b3 + 5, ((b0 & 0x10) << 12) + (b1 << 8) + b2 + 1)
            elif b0 < 0xFC:
                pos += 1
                copy(((b0 & 0x1F) + 1) * 4, 0, 0)
            else:
                pos += 1
                copy(b0 & 3, 0, 0)
                break
    except IndexError:
        raise FormatError("RefPack data ends early") from None
    if len(out) != size:
        raise FormatError(f"RefPack data is {len(out)} bytes, its header says {size}")
    return bytes(out)


def refpack_encode(data: bytes) -> bytes:
    """`data` as RefPack literals: no smaller, and read by the game as is."""
    if len(data) > 0xFFFFFF:
        raise FormatError("too large for RefPack")
    out = bytearray(b"\x10\xfb") + len(data).to_bytes(3, "big")
    pos = 0
    while len(data) - pos >= 4:
        count = min(112, (len(data) - pos) & ~3)
        out.append(0xE0 + count // 4 - 1)
        out += data[pos:pos + count]
        pos += count
    out.append(0xFC + len(data) - pos)
    out += data[pos:]
    return bytes(out)


SINGLE_COLOUR, FIRST_COLOUR, COLOUR_STEP, LAST_COLOUR = 0x0D, 0x1A, 9, 0x400
#: A colour value is 0..255, or `FULL` in text this tool has changed.


def _is_colour_id(first: int) -> bool:
    return first == SINGLE_COLOUR or (FIRST_COLOUR <= first <= LAST_COLOUR and (first - FIRST_COLOUR) % COLOUR_STEP == 0)


def colours(screen: bytes) -> dict[tuple[int, int, int], int]:
    """The colours of a screen and how often each stands in it."""
    found: dict[tuple[int, int, int], int] = {}
    for pos in _colour_places(screen):
        rgb = tuple(struct.unpack_from("<H", screen, pos + 6 + 4 * i)[0] for i in range(3))
        found[rgb] = found.get(rgb, 0) + 1
    return found


def _colour_places(screen: bytes) -> list[int]:
    """Where a colour's four tagged values start. Lists are not aligned the
    same everywhere: both even offsets are looked at."""
    places = []
    for pos in range(0, len(screen) - 15, 2):
        first = struct.unpack_from("<H", screen, pos)[0]
        if not _is_colour_id(first):
            continue
        ids = struct.unpack_from("<HxxHxxHxxH", screen, pos)
        values = struct.unpack_from("<xxHxxHxxHxxH", screen, pos)
        if ids == (first, first + 1, first + 2, first + 3) and all(v <= 255 or v == FULL for v in values):
            places.append(pos)
    return places


def _rgb(screen: bytes, pos: int) -> tuple[int, int, int]:
    return tuple(struct.unpack_from("<H", screen, pos + 6 + 4 * i)[0] for i in range(3))


#: The front end draws text at four fifths of its colour: white text comes
#: out light grey (204). A value above 255 is taken as it is, so this one
#: is white on screen. Only text, and only in the front end (FE.LUI): a
#: picture's colour, and text in the in-game menus, wraps and turns dark.
FULL = 318

#: A menu row's text as the game has it (black, the selected row white) and
#: as the rows part makes it; consecutive simple colours of one state are
#: this far apart.
BLACK, WHITE, ROW, SELECTED = (0, 0, 0), (255, 255, 255), (255, 255, 255), (255, 122, 0)
ROW_STEP = 68

#: A screen is a header (its id, at +8 where the layout table starts, at
#: +16 the number of widgets), the widget records (class, size, name hash,
#: ...), a 16 byte header (at +14 the number of records) and a layout
#: record per widget: class 33, size, the widget's name hash and tagged
#: values (0 x, 1 y, 6 width, 7 height, 9 and 10 scale in percent, 13..16
#: a simple colour). What follows, the screen's states, holds more layout
#: records of the same widgets. A text widget's class:
TEXT, LAYOUT_RECORD = 23, 33
#: The classes a list's row is written with: text, and the value beside it
#: that the player changes (Options: "Full", "On").
ROW_TEXT = (TEXT, 18)
#: Where a simple colour stands in a layout record of `ROW_STEP` bytes.
SIMPLE_AT = 52


def widget_classes(screen: bytes) -> dict[int, int]:
    """Name hash -> class of a screen's widgets; empty if the screen is not
    laid out as expected."""
    try:
        second, = struct.unpack_from("<I", screen, 8)
        count, = struct.unpack_from("<I", screen, 16)
        pos, found = 20, {}
        for _ in range(count):
            cls, size = struct.unpack_from("<HH", screen, pos)
            if size < 4 or pos + size > len(screen):
                return {}
            if size >= 8:
                found[struct.unpack_from("<I", screen, pos + 4)[0]] = cls
            pos += size
        return found if pos == second else {}
    except struct.error:
        return {}


def text_places(screen: bytes, classes_wanted: tuple[int, ...] = (TEXT,)) -> list[int]:
    """Where the simple colours of text widgets stand, in the layout table
    and in the states."""
    classes = widget_classes(screen)
    places = []
    for pos in _colour_places(screen):
        start = pos - SIMPLE_AT
        if start < 0 or struct.unpack_from("<H", screen, pos)[0] != SINGLE_COLOUR:
            continue
        if struct.unpack_from("<HH", screen, start) != (LAYOUT_RECORD, ROW_STEP):
            continue
        if classes.get(struct.unpack_from("<I", screen, start + 4)[0]) in classes_wanted:
            places.append(pos)
    return places


def row_places(screen: bytes) -> list[int]:
    """Where the text colours of a list's rows stand, state by state.

    A screen with a list of rows has a state per selected row; each state
    gives every text's colour: black, and white for the selected row (its
    label, and its value where it has one). In the file a state is a run of
    simple colours, and a list is several runs of one length. A place in
    them is a row's when it is black in some states and white in others,
    white in no more than half of them. Places that never change (titles,
    hints) and runs that stand alone are something else and are left, and
    so are pictures that change with the selection."""
    text = set(text_places(screen, ROW_TEXT))
    runs: list[list[int]] = []
    for pos in (p for p in _colour_places(screen) if struct.unpack_from("<H", screen, p)[0] == SINGLE_COLOUR):
        if runs and pos - runs[-1][-1] == ROW_STEP:
            runs[-1].append(pos)
        else:
            runs.append([pos])
    lists: dict[int, list[list[int]]] = {}
    for run in runs:
        if len(run) >= 2:
            lists.setdefault(len(run), []).append(run)
    places = []
    for length, same in lists.items():
        if len(same) < 2:
            continue
        for at in range(length):
            seen = [_rgb(screen, run[at]) for run in same]
            whites = seen.count(WHITE)
            if 0 < whites <= max(1, len(same) // 2) and whites + seen.count(BLACK) == len(same):
                places += [run[at] for run in same if run[at] in text]
    return sorted(places)


#: The picture frame of the event select screen has a tab on its left that
#: the selected row's bar runs into: a four cornered shape, its left side
#: shorter than its right by a slant at each end (its first corner in tags
#: 21 and 22, the second in 30 and 31). The first row's bar meets it on the
#: upper slant. Raised by this much the slant is above the first row and
#: every bar meets the straight side.
TAB, TAB_CORNERS, TAB_RAISE = 0x05A2A931, ((0x15, 0x16, (4, 25)), (0x1E, 0x1F, (24, 3))), 24


def raised_tab(screen: bytes) -> bytes:
    """`screen` with the frame's tab reaching `TAB_RAISE` further up, where
    it has that tab as the game made it."""
    out = bytearray(screen)
    key, at = struct.pack("<I", TAB), screen.find(struct.pack("<I", TAB))
    while at >= 4:
        start = at - 4
        cls, size = struct.unpack_from("<HH", screen, start)
        if cls == LAYOUT_RECORD and 8 < size <= len(screen) - start:
            tags = {struct.unpack_from("<H", screen, p)[0]: p for p in range(start + 8, start + size - 3, 4)}
            value = lambda tag: struct.unpack_from("<h", screen, tags[tag] + 2)[0]  # noqa: E731
            if all(x in tags and y in tags and (value(x), value(y)) == corner for x, y, corner in TAB_CORNERS):
                for _, y, corner in TAB_CORNERS:
                    struct.pack_into("<h", out, tags[y] + 2, corner[1] - TAB_RAISE)
        at = screen.find(key, at + 1)
    return bytes(out)


def recolour(screen: bytes, change, rows: bool = False, white: bool = False, tab: bool = False) -> bytes:
    """`screen` with every colour `rgb` replaced by `change(rgb)`; with
    `rows`, list rows white and the selected one orange (`row_places`);
    with `white`, white text white on screen (`FULL`); with `tab`, the
    frame's tab raised (`raised_tab`)."""
    out = bytearray(raised_tab(screen) if tab else screen)

    def put(pos: int, rgb: tuple[int, int, int]) -> None:
        for i, value in enumerate(rgb):
            struct.pack_into("<H", out, pos + 6 + 4 * i, value)

    for pos in _colour_places(screen):
        put(pos, change(_rgb(screen, pos)))
    for pos in text_places(screen) if white else []:
        if _rgb(screen, pos) == WHITE:
            put(pos, (FULL, FULL, FULL))
    for pos in row_places(screen) if rows else []:
        put(pos, SELECTED if _rgb(screen, pos) == WHITE else ROW)
    return bytes(out)


#: Colours set by hand: the selected row's brown becomes a clear orange.
FIXED = {(155, 62, 0): (238, 98, 0), (155, 62, 1): (238, 98, 0)}
#: Set by hand with the colours: the filled squares of a rider's stat bars
#: are a dull orange that the general change leaves brownish. They get the
#: selection's orange.
BARS = {(188, 87, 9): (238, 98, 0)}


#: Below this brightness a colour is "dark"; the hues that count as blue;
#: how much brighter a dark blue panel becomes.
DARK, BLUE, PANEL_LIFT = 0.32, (0.45, 0.72), 1.9


#: The changes to a layout's colours, each on its own switch, and the letter
#: each has in a variant's name ("cpsr": all). The first three change
#: colours by their value (`fresher`), `rows` the text: white text white on
#: screen, and the rows of the in-game lists.
PARTS = {"colours": "c", "panels": "p", "selection": "s", "rows": "r"}


def fresher(rgb: tuple[int, int, int], colours: bool = True, panels: bool = True, selection: bool = True,
            saturation: float = 1.3, brightness: float = 1.08) -> tuple[int, int, int]:
    """`rgb` as the chosen parts change it, its hue kept.

    `selection`: the selected row's brown becomes a clear orange.
    `panels`: dark blues, the see-through panels behind text, are lifted.
    `colours`: every other colour is more saturated and a little brighter.
    Greys, white, black and the dark text colours always stay."""
    if rgb in FIXED:
        return FIXED[rgb] if selection else rgb
    if rgb in BARS and colours:
        return BARS[rgb]
    h, s, v = colorsys.rgb_to_hsv(*(c / 255 for c in rgb))
    if s < 0.12:
        return rgb
    if v < DARK:
        # Other dark colours are text and stay.
        if not panels or not BLUE[0] <= h <= BLUE[1]:
            return rgb
        v = min(DARK * 1.6, v * PANEL_LIFT)
        if not colours:
            saturation = brightness = 1.0
    elif not colours:
        return rgb
    r, g, b = colorsys.hsv_to_rgb(h, min(1.0, s * saturation), min(1.0, v * brightness))
    return round(r * 255), round(g * 255), round(b * 255)


def variants() -> list[str]:
    """The names of all variants with at least one part: "c", "p", "cp", ..."""
    letters = list(PARTS.values())
    return ["".join(l for i, l in enumerate(letters) if bits >> i & 1) for bits in range(1, 1 << len(letters))]


def change_for(variant: str):
    """The colour change of a variant name (its `rows` part is not one)."""
    chosen = {name: letter in variant for name, letter in PARTS.items() if name != "rows"}
    return lambda rgb: fresher(rgb, **chosen)


def screens(data: bytes) -> list[tuple[int, int, int]]:
    """(id, start, end) of each screen of a LUI file, in file order."""
    if len(data) < 24 or data[:4] != b"IYF\0":
        raise FormatError("not a LUI file")
    table, objects, third = struct.unpack_from("<III", data, 12)
    count, = struct.unpack_from("<I", data, table)
    if count > 4096:
        raise FormatError("LUI screen table too large")
    entries = [struct.unpack_from("<II", data, table + 4 + 8 * i) for i in range(count)]
    starts = sorted({table + o for _, o in entries})
    bounds = starts + [b for b in (objects, third, len(data)) if b > starts[-1]]
    ends = {s: min(b for b in bounds if b > s) for s in starts}
    return sorted(((sid, table + o, ends[table + o]) for sid, o in entries), key=lambda e: e[1])


def recoloured(data: bytes, change=fresher, rows: bool = False, white: bool = False,
               tab: bool = False) -> tuple[bytes, int]:
    """A LUI file with its screens' colours changed (`recolour`), and how
    many screens changed. Screens that do not change keep their bytes."""
    table, objects, third = struct.unpack_from("<III", data, 12)
    listed = screens(data)
    out = bytearray(data[:listed[0][1]])
    moved: dict[int, int] = {}
    changed = 0
    for start in sorted({s for _, s, _ in listed}):
        end = next(e for _, s, e in listed if s == start)
        blob = data[start:end]
        try:
            old = refpack_decode(blob)
        except FormatError:
            old = None  # not a screen: kept
        if old is not None:
            new = recolour(old, change, rows, white, tab)
            if new != old:
                packed = bytearray(refpack_encode(new))
                # The game's loads are word aligned: what follows keeps its alignment.
                packed += b"\0" * ((len(blob) - len(packed)) % 16)
                blob, changed = bytes(packed), changed + 1
        moved[start] = len(out)
        out += blob
    after = max(e for _, _, e in listed)
    delta = len(out) - after
    out += data[after:]
    struct.pack_into("<I", out, 16, objects + (delta if objects >= after else 0))
    struct.pack_into("<I", out, 20, third + (delta if third >= after else 0))
    count, = struct.unpack_from("<I", data, table)
    for i in range(count):
        offset, = struct.unpack_from("<I", data, table + 8 + 8 * i)
        struct.pack_into("<I", out, table + 8 + 8 * i, moved[table + offset] - table)
    return bytes(out), changed
