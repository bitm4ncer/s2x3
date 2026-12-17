"""The file formats a custom board touches, in plain Python (no third-party
modules): SSX 3's gear database, the BIGF archives that hold the riders'
textures, and the 8-bit board textures (SHPS) inside them.

Everything here was worked out from the user's own disc and checked in the
game (see the plugin README); no game data is stored with the plugin.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass, field


class FormatError(ValueError):
    pass


# ── gear database (DATA/CHAR/BOLTPS2.DAT) ───────────────────────────────────

ENTRY = 0x38
#: Parent id of the "Board" group and the category byte of a board.
BOARD_PARENT = 190
BOARD_CATEGORY = 4
#: The main riders (0..9); entries of other numbers are not riders one plays.
RIDERS = range(10)
#: Gear slots a rider has on the memory card (the save's fixed block).
CARD_SLOTS = 525


@dataclass
class Database:
    ids: int                      # w0: one more than the highest id
    entries: list[bytes]          # 0x38 bytes each
    rows: list[bytes]             # 0xc bytes each (dependency rows)
    middle: bytes                 # tables 3 and 4, kept as they are
    strings: bytearray            # the string pool (offsets are 1-based)

    @classmethod
    def parse(cls, data: bytes) -> "Database":
        try:
            ids, count = struct.unpack_from("<II", data, 0)
            end_a = 8 + ENTRY * count
            rows_n, = struct.unpack_from("<I", data, end_a)
            end_rows = end_a + 4 + 0xC * rows_n
            n3, = struct.unpack_from("<I", data, end_rows)
            end3 = end_rows + 4 + 8 * n3
            n4, = struct.unpack_from("<I", data, end3)
            end4 = end3 + 4 + 8 * n4
            size, = struct.unpack_from("<I", data, end4)
        except struct.error as e:
            raise FormatError("the gear database is shorter than its tables") from e
        # The pool's size word is smaller than the pool on the disc; the game
        # takes the whole tail (tested), and `build` writes the tail's length.
        if not (100 < ids < 10_000 and 1000 < count < 20_000 and end4 + 4 + size <= len(data)):
            raise FormatError("the gear database does not have the expected layout")
        return cls(
            ids=ids,
            entries=[data[8 + ENTRY * i:8 + ENTRY * (i + 1)] for i in range(count)],
            rows=[data[end_a + 4 + 0xC * i:end_a + 4 + 0xC * (i + 1)] for i in range(rows_n)],
            middle=data[end_rows:end4],
            strings=bytearray(data[end4 + 4:]),
        )

    def build(self) -> bytes:
        out = bytearray(struct.pack("<II", self.ids, len(self.entries)))
        for e in self.entries:
            out += e
        out += struct.pack("<I", len(self.rows))
        for r in self.rows:
            out += r
        out += self.middle
        out += struct.pack("<I", len(self.strings)) + self.strings
        return bytes(out)

    def string(self, offset: int) -> str:
        if offset <= 0 or offset > len(self.strings):
            return ""
        start = offset - 1
        end = self.strings.index(0, start)
        return self.strings[start:end].decode("latin-1")

    def add_string(self, text: str) -> int:
        offset = len(self.strings) + 1
        self.strings += text.encode("latin-1") + b"\0"
        return offset

    @staticmethod
    def rider(entry: bytes) -> int:
        return entry[0]

    @staticmethod
    def ident(entry: bytes) -> int:
        return struct.unpack_from("<H", entry, 4)[0]

    @staticmethod
    def is_board(entry: bytes) -> bool:
        return entry[3] == BOARD_CATEGORY and struct.unpack_from("<h", entry, 6)[0] == BOARD_PARENT

    def texture(self, entry: bytes) -> str:
        return self.string(struct.unpack_from("<I", entry, 0x2C)[0])

    def count(self, rider: int) -> int:
        return sum(1 for e in self.entries if e[0] == rider)

    def free_slots(self, rider: int) -> int:
        return CARD_SLOTS - self.count(rider)

    def boards(self, rider: int) -> list[bytes]:
        return [e for e in self.entries if e[0] == rider and self.is_board(e)]

    def template(self, rider: int) -> bytes:
        """The entry a custom board is copied from: the rider's second
        standard board (one that is bought, not the starter), else the first."""
        boards = self.boards(rider)
        if not boards:
            raise FormatError(f"rider {rider} has no boards in the gear database")
        bought = [e for e in boards if self.ident(e) == 203]
        return bought[0] if bought else boards[0]

    def starter_texture(self, rider: int) -> str:
        """`data/char/<archive>.big|<name>.ssh` of the rider's first board."""
        return self.texture(self.boards(rider)[0])

    def letter(self, entry: bytes) -> str:
        """The shape letter of a board's texture (`<rider>_bord_<L>NN.ssh`)."""
        member = self.texture(entry).rsplit("|", 1)[-1].lower()
        return member.split("_bord_", 1)[1][:1].upper() if "_bord_" in member else ""

    def _links(self, rider: int, ident: int) -> list[int]:
        """The ids a rider's entry depends on (its rows' last field), in order."""
        return [struct.unpack_from("<H", r, 10)[0] for r in self.rows
                if r[0] == rider and struct.unpack_from("<H", r, 2)[0] == ident]

    def _entry(self, rider: int, ident: int) -> bytes | None:
        return next((e for e in self.entries if e[0] == rider and self.ident(e) == ident), None)

    def _model(self, rider: int, ident: int) -> str:
        e = self._entry(rider, ident)
        path = self.string(struct.unpack_from("<I", e, 0x28)[0]) if e else ""
        return path if path.lower().endswith(".mpf") else ""

    def is_plain(self, rider: int, board: bytes) -> bool:
        """A board whose one row names a model group straight away (not a
        "smart" board that picks its model by other gear, with effects)."""
        links = self._links(rider, self.ident(board))
        return len(links) == 1 and bool(self._model(rider, links[0]))

    def shape_board(self, rider: int, letter: str) -> bytes | None:
        """The board a custom board of this shape is copied from: a plain
        board of the rider with that texture letter, for the standard shape
        the usual template if it is plain. Its rows give the copy the
        shape's model."""
        own = [e for e in self.boards(rider) if self.letter(e) == letter]
        plain = [e for e in own if self.is_plain(rider, e)]
        if letter == "A":
            # Psymon's standard boards all pick their model by his outfit:
            # then the usual template, as before shapes existed.
            t = self.template(rider)
            return t if t in plain or not plain else plain[0]
        return (plain or own or [None])[0]

    def model_files(self, rider: int, board: bytes) -> list[str]:
        """`data/char/mdlps2.big|<model>.mpf` of a board's models, following
        its rows: the board names a group (the bindings, or the whole board
        for special shapes), the group the flexing deck."""
        out: list[str] = []
        todo, seen = self._links(rider, self.ident(board))[:1], set()
        while todo:
            ident = todo.pop(0)
            if ident in seen:
                continue
            seen.add(ident)
            path = self._model(rider, ident)
            if path and path not in out:
                out.append(path)
            todo += self._links(rider, ident)[:1]
        if len(out) != 2:
            raise FormatError(f"board {self.ident(board)} of rider {rider}: expected two models, found {len(out)}")
        return out

    def append_board(self, rider: int, ident: int, name: str, texture: str, src: bytes | None = None) -> None:
        """A new board for `rider`, after the rider's last entry, so every
        entry the memory card knows keeps its place."""
        src = src or self.template(rider)
        entry = bytearray(src)
        struct.pack_into("<H", entry, 4, ident)
        struct.pack_into("<I", entry, 0x14, self.add_string(name))
        struct.pack_into("<I", entry, 0x2C, self.add_string(texture))
        last = max(i for i, e in enumerate(self.entries) if e[0] == rider)
        self.entries.insert(last + 1, bytes(entry))
        # The rows come in one run per rider, by id; the game indexes those
        # runs (Bolts_BuildChildTables), so a row outside its rider's run is
        # never found and the board falls back to the standard model.
        src_id = self.ident(src)
        new_rows = []
        for row in [r for r in self.rows if r[0] == rider and struct.unpack_from("<H", r, 2)[0] == src_id]:
            new = bytearray(row)
            struct.pack_into("<H", new, 2, ident)
            new_rows.append(bytes(new))
        ids = [struct.unpack_from("<H", r, 2)[0] for r in self.rows]
        mine = [i for i, r in enumerate(self.rows) if r[0] == rider]
        at = max((i for i in mine if ids[i] <= ident), default=mine[-1] if mine else len(self.rows) - 1) + 1
        self.rows[at:at] = new_rows
        self.ids = max(self.ids, ident + 1)


# ── BIGF archives ───────────────────────────────────────────────────────────

SECTOR = 2048


@dataclass
class Archive:
    members: list[tuple[str, bytes]] = field(default_factory=list)
    trailer: bytes = b""

    @classmethod
    def parse(cls, data: bytes) -> "Archive":
        if data[:4] != b"BIGF":
            raise FormatError("not a BIGF archive")
        count, header = struct.unpack_from(">II", data, 8)
        pos, members = 16, []
        for _ in range(count):
            off, size = struct.unpack_from(">II", data, pos)
            pos += 8
            end = data.index(b"\0", pos)
            name = data[pos:end].decode("latin-1")
            pos = end + 1
            if off + size > len(data):
                raise FormatError(f"{name}: outside the archive")
            members.append((name, data[off:off + size]))
        trailer = data[pos:header + 8] if header + 8 > pos else b""
        return cls(members, trailer)

    def names(self) -> list[str]:
        return [n for n, _ in self.members]

    def get(self, name: str) -> bytes:
        low = name.lower()
        for n, d in self.members:
            if n.lower() == low:
                return d
        raise FormatError(f"{name}: not in the archive")

    def add(self, name: str, data: bytes) -> None:
        low = name.lower()
        self.members = [(n, d) for n, d in self.members if n.lower() != low]
        self.members.append((name, data))

    def build(self) -> bytes:
        table = b"".join(struct.pack(">II", 0, 0) + n.encode("latin-1") + b"\0" for n, _ in self.members)
        head_len = 16 + len(table) + len(self.trailer)
        pos = -(-head_len // SECTOR) * SECTOR
        offsets = []
        for _, d in self.members:
            offsets.append(pos)
            pos = -(-(pos + len(d)) // SECTOR) * SECTOR
        out = bytearray(b"BIGF" + bytes(12))
        for (n, d), off in zip(self.members, offsets):
            out += struct.pack(">II", off, len(d)) + n.encode("latin-1") + b"\0"
        out += self.trailer
        for (_, d), off in zip(self.members, offsets):
            out += bytes(off - len(out)) + d
        struct.pack_into("<I", out, 4, len(out))
        struct.pack_into(">II", out, 8, len(self.members), head_len - 8)
        return bytes(out)


# ── RefPack (EA's compression; some textures are stored packed) ──────────────

def refpack_decode(data: bytes) -> bytes:
    if len(data) < 5 or data[1] != 0xFB or data[0] & 0xFE not in (0x10, 0x90):
        raise FormatError("not RefPack data")
    wide = 4 if data[0] & 0x80 else 3
    pos = 2 + (wide if data[0] & 1 else 0)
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
    except IndexError as e:
        raise FormatError("RefPack data is truncated") from e
    return bytes(out)


def unpacked(data: bytes) -> bytes:
    return refpack_decode(data) if len(data) > 2 and data[1] == 0xFB else data


# ── board textures (SHPS, one 8-bit image) ───────────────────────────────────

SIZE = 128
#: The faces' place in a standard board texture: x from, width. The base is
#: seen mirrored from below; the bindings use the rest (x 96..127).
#: The first format's faces: 48 texels wide (the standard board's).
FACE_W = 48


def swizzle_index(x: int, y: int, width: int) -> int:
    """Where texel (x, y) of a PS2-swizzled 8-bit image is stored."""
    block = (y & ~0xF) * width + (x & ~0xF) * 2
    swap = (((y + 2) >> 2) & 1) * 4
    row = (((y & ~3) >> 1) + (y & 1)) & 7
    column = row * width * 2 + ((x + swap) & 7) * 4
    byte = ((y >> 1) & 1) + ((x >> 2) & 2)
    return block + column + byte


def clut_slot(index: int) -> int:
    """PSMT8 palettes swap bits 3 and 4 of the index."""
    return (index & ~0x18) | ((index & 8) << 1) | ((index & 16) >> 1)


@dataclass
class Texture:
    """A board texture: RGBA texels as the game shows them, and its file.

    The PS2 stores colours at half range (128 is full): the texels here are
    doubled to 0..255, and written back halved."""
    width: int
    height: int
    rgba: list[tuple[int, int, int, int]]
    source: bytes

    @classmethod
    def parse(cls, data: bytes) -> "Texture":
        data = unpacked(data)
        if data[:4] != b"SHPS" or struct.unpack_from("<I", data, 8)[0] != 1:
            raise FormatError("not a single-image SHPS texture")
        off = struct.unpack_from("<I", data, 20)[0]
        if data[off] != 2:
            raise FormatError("not an 8-bit texture")
        nxt = struct.unpack_from("<I", data, off)[0] >> 8
        width, height = struct.unpack_from("<HH", data, off + 4)
        if (width, height) != (SIZE, SIZE) or nxt != 16 + width * height:
            raise FormatError(f"unexpected texture size {width}x{height}")
        flags = struct.unpack_from("<I", data, off + 12)[0]
        raw = data[off + 16:off + 16 + width * height]
        pal_at = off + nxt
        if data[pal_at] != 0x21:
            raise FormatError("the texture has no 32-bit palette")
        pal_flags = struct.unpack_from("<I", data, pal_at + 12)[0]
        colours = data[pal_at + 16:pal_at + 16 + 1024]
        pal = [tuple(colours[4 * i:4 * i + 4]) for i in range(256)]
        if pal_flags & 0x2000:
            pal = [pal[clut_slot(i)] for i in range(256)]
        if flags & 0x2000:
            idx = [raw[swizzle_index(x, y, width)] for y in range(height) for x in range(width)]
        else:
            idx = list(raw)
        rgba = [tuple(min(255, v * 2) for v in p) for p in (pal[i] for i in idx)]
        return cls(width, height, rgba, bytes(data))

    def with_texels(self, palette: list[tuple], indices: list[int]) -> bytes:
        """The source file with these texels (palette indices, row by row)."""
        if len(palette) > 256 or len(indices) != self.width * self.height:
            raise FormatError("a board texture has 256 colours and 128x128 texels")
        data = bytearray(self.source)
        off = struct.unpack_from("<I", data, 20)[0]
        nxt = struct.unpack_from("<I", data, off)[0] >> 8
        flags = struct.unpack_from("<I", data, off + 12)[0]
        pal_at = off + nxt
        pal_flags = struct.unpack_from("<I", data, pal_at + 12)[0]
        colours = bytearray(1024)
        for i, (r, g, b, a) in enumerate(palette):
            slot = clut_slot(i) if pal_flags & 0x2000 else i
            colours[4 * slot:4 * slot + 4] = bytes(((r + 1) // 2, (g + 1) // 2, (b + 1) // 2, (a + 1) // 2))
        width = self.width
        if flags & 0x2000:
            raw = bytearray(width * self.height)
            for y in range(self.height):
                for x in range(width):
                    raw[swizzle_index(x, y, width)] = indices[y * width + x]
        else:
            raw = bytes(indices)
        data[off + 16:off + 16 + width * self.height] = raw
        data[pal_at + 16:pal_at + 16 + 1024] = colours
        return bytes(data)


def _histogram(colours) -> dict[tuple, int]:
    hist: dict[tuple, int] = {}
    for c in colours:
        hist[c] = hist.get(c, 0) + 1
    return hist


def median_cut(hist: dict[tuple, int], count: int) -> tuple[list[tuple], dict[tuple, int]]:
    """At most `count` colours for a histogram, and each colour's index."""
    if not hist or count <= 0:
        return [], {}
    boxes = [list(hist.items())]

    def spread(box):
        ranges = [max(c[0][k] for c in box) - min(c[0][k] for c in box) for k in range(len(box[0][0]))]
        axis = max(range(len(ranges)), key=lambda k: ranges[k])
        return ranges[axis] * sum(n for _, n in box), axis

    while len(boxes) < count:
        scored = [(spread(b), i) for i, b in enumerate(boxes) if len(b) > 1]
        if not scored:
            break
        (score, axis), i = max(scored)
        if score == 0:
            break
        box = sorted(boxes.pop(i), key=lambda c: c[0][axis])
        total, run, cut = sum(n for _, n in box), 0, 1
        for j, (_, n) in enumerate(box):
            run += n
            if run >= total / 2:
                cut = min(max(j + 1, 1), len(box) - 1)
                break
        boxes += [box[:cut], box[cut:]]
    palette, assign = [], {}
    for i, box in enumerate(boxes):
        total = sum(n for _, n in box)
        palette.append(tuple(round(sum(c[k] * n for c, n in box) / total) for k in range(len(box[0][0]))))
        for c, _ in box:
            assign[c] = i
    return palette, assign


#: Colours the faces get; the rest of the palette is for the rest of the
#: texture (bindings, rims the design does not reach).
FACE_COLOURS = 160


# ── names ────────────────────────────────────────────────────────────────────

NAME_MAX = 20
NAME_CHARS = set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 '!&.-")


def check_name(name: str) -> str:
    name = name.strip()
    if not name:
        raise FormatError("a board needs a name")
    if len(name) > NAME_MAX:
        raise FormatError(f"“{name}”: at most {NAME_MAX} characters")
    bad = sorted(set(name) - NAME_CHARS)
    if bad:
        raise FormatError(f"“{name}”: the game cannot draw {' '.join(bad)}")
    return name
