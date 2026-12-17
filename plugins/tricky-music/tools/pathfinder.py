"""EA Pathfinder maps (.mpf): SSX Tricky writes version 3.1, SSX 3 reads version 4.

A map is a graph of nodes. A node plays one sample of the song's stream (.mus)
and names the nodes that may follow, each for a range of the "intensity" the
game sets (0..127). Both versions share that part: the sample numbers (from 1;
0 is silence, 0xffff the end of a section) and the branch records
`low, high, node` are the same bytes.

They differ in everything around it:

| | 3.1 | 4 |
| --- | --- | --- |
| node table | at 0x24 | at 0x20 |
| node header | 12 bytes, branch count in byte 11 | 16 bytes, branch count in bits 20..23 of the big-endian word at 4 |
| events | a byte matrix events x tracks x sections of router numbers, then routers (`?, section, node`) and variables | one record per event with 16-byte actions |
| samples | offset in units of 4 bytes | offset in units of 0x80 bytes |

The sample length (milliseconds) is the same in both.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass

MAGIC = b"xDFP"
#: Action of a version 4 event: continue at a node (`node` is the u16 at 12).
ACTION_GOTO = bytes.fromhex("010000f1 00000000 00040000")


class FormatError(ValueError):
    pass


@dataclass
class Node:
    sample: int                      # 0: none, 0xffff: end of a section, else 1-based
    branches: list[tuple[int, int, int]]   # intensity low, high, next node


@dataclass
class Map:
    nodes: list[Node]
    samples: list[tuple[int, int]]   # byte offset in the .mus, milliseconds
    sections: int
    #: 3.1 only: per event the node its router continues at (None: no node).
    event_nodes: list[int | None]


def _branches(data: bytes, pos: int, count: int) -> list[tuple[int, int, int]]:
    return [struct.unpack_from("<BBH", data, pos + 4 * i) for i in range(count)]


def parse3(data: bytes) -> Map:
    if data[:4] != MAGIC or data[4:6] != b"\x03\x01":
        raise FormatError("not a Pathfinder 3.1 map")
    tracks, sections, events, routers, variables = data[0x0d:0x12]
    count, = struct.unpack_from("<H", data, 0x12)
    if tracks != 1:
        raise FormatError(f"{tracks} tracks: only single-track maps are known")
    nodes, pos = [], 0
    for i in range(count):
        pos = struct.unpack_from("<H", data, 0x24 + 2 * i)[0] * 4
        sample, = struct.unpack_from("<H", data, pos)
        branches = data[pos + 11]
        nodes.append(Node(sample, _branches(data, pos + 12, branches)))
        pos += 12 + 4 * branches
    cells = events * tracks * sections
    matrix = data[pos:pos + cells]
    pos += cells + -cells % 4
    router = [struct.unpack_from("<BBH", data, pos + 4 * i) for i in range(routers)]
    pos += 4 * (routers + variables)
    table = struct.unpack_from("<I", data, pos)[0] * 4
    start = struct.unpack_from("<I", data, table)[0] * 4
    if (len(data) - start) % 8:
        raise FormatError("sample table is not a whole number of records")
    samples = [(o * 4, ms) for o, ms in struct.iter_unpack("<II", data[start:])]
    event_nodes: list[int | None] = []
    for e in range(events):
        r = matrix[e * tracks * sections]
        node = router[r][2] if r < routers else 0xFFFF
        event_nodes.append(None if node == 0xFFFF else node)
    used = {n.sample for n in nodes} - {0, 0xFFFF}
    if used and max(used) > len(samples):
        raise FormatError("a node names a sample that is not in the table")
    for n in nodes:
        if any(dst != 0xFFFF and dst >= count for _, _, dst in n.branches):
            raise FormatError("a branch leaves the node table")
    return Map(nodes, samples, sections, event_nodes)


def parse4(data: bytes) -> Map:
    """Read back a version 4 map (what [`build4`] writes, and SSX 3's own)."""
    if data[:4] != MAGIC or data[4] != 4:
        raise FormatError("not a Pathfinder 4 map")
    tracks, sections, events, routers, _ = data[0x0d:0x12]
    count, = struct.unpack_from("<H", data, 0x12)
    nodes, pos = [], 0x20
    for i in range(count):
        pos = struct.unpack_from("<H", data, 0x20 + 2 * i)[0] * 4
        sample, = struct.unpack_from("<H", data, pos)
        branches = (struct.unpack_from(">I", data, pos + 4)[0] >> 20) & 0xF
        nodes.append(Node(sample, _branches(data, pos + 16, branches)))
        pos += 16 + 4 * branches
    event_table = pos
    pos = event_table + 2 * events
    pos += -pos % 4
    event_nodes: list[int | None] = []
    for i in range(events):
        pos = struct.unpack_from("<H", data, event_table + 2 * i)[0] * 4
        actions = (struct.unpack_from(">I", data, pos + 12)[0] >> 8) & 0x3F
        node = None
        for a in range(actions):
            act = data[pos + 16 + 16 * a:pos + 32 + 16 * a]
            if act[:12] == ACTION_GOTO and act[14] == 0xFF:
                node = struct.unpack_from("<H", act, 12)[0]
        event_nodes.append(node)
        pos += 16 + 16 * actions
    pos += 4 * routers
    table = struct.unpack_from("<I", data, pos)[0] * 4
    bounds = [struct.unpack_from("<I", data, table + 4 * i)[0] * 4 for i in range(tracks + 1)]
    samples = [(o * 0x80, ms) for o, ms in struct.iter_unpack("<II", data[bounds[0]:bounds[1]])]
    return Map(nodes, samples, sections, event_nodes)


def _table(start: int, records: list[bytes]) -> bytes:
    """A table of u16 offsets (in words) followed by the records it points at."""
    body_at = start + 2 * len(records)
    body_at += -body_at % 4
    offsets, body = b"", b""
    for record in records:
        offsets += struct.pack("<H", (body_at + len(body)) // 4)
        body += record
    return offsets + bytes(body_at - start - len(offsets)) + body


def build4(song: Map, events: int, start_node: int = 0) -> bytes:
    """Write `song` as a version 4 map with `events` events.

    Event 0 starts the song at `start_node`; the other events do nothing, so
    the song runs on through its own branches whatever the game posts.
    """
    if not 1 <= events <= 255 or len(song.nodes) > 0xFFFF:
        raise FormatError("too many events or nodes")
    records = []
    for node in song.nodes:
        count = len(node.branches)
        if count > 15:
            raise FormatError("more than 15 branches on a node")
        if node.sample == 0:           # silent: a section's entry
            head = bytes([0, 0, 0x20, 0, 0, count << 4, 0x10, 0x01]) + bytes(8)
        elif node.sample == 0xFFFF:    # a section's end
            head = bytes([0xFF, 0xFF, 0x20, 0, 0, count << 4, 0x10, 0x01, 0, 0, 0x10, 0]) + bytes(4)
        else:
            head = struct.pack("<H", node.sample) + bytes([0x20, 0, 0, count << 4, 0x10, 0x04, 0x40, 0, 0, 0]) + bytes(4)
        records.append(head + b"".join(struct.pack("<BBH", *b) for b in node.branches))
    out = MAGIC + b"\x04\x00\xb0\x08" + bytes(4) + bytes([0, 1, 2, events, 0, 0])
    out += struct.pack("<H", len(records)) + bytes(12)
    out += _table(len(out), records)
    actions = [[ACTION_GOTO + struct.pack("<H", start_node) + b"\xff\x00"]] + [[] for _ in range(events - 1)]
    out += _table(len(out), [bytes(12) + bytes([i, 0, len(a), 0]) + b"".join(a) for i, a in enumerate(actions)])
    table = len(out) + 4
    samples = b""
    for offset, ms in song.samples:
        if offset % 0x80:
            raise FormatError("a sample does not start on a 0x80 boundary")
        samples += struct.pack("<II", offset // 0x80, ms)
    out += struct.pack("<III", table // 4, (table + 8) // 4, (table + 8 + len(samples)) // 4)
    return out + samples


def convert(data: bytes, events: int = 46) -> bytes:
    """A Pathfinder 3.1 map as version 4, starting where its first event starts."""
    song = parse3(data)
    start = song.event_nodes[0] if song.event_nodes else None
    return build4(song, events, start or 0)
