"""EA sound banks (`BNKl` version 5) as PCM: the samples SSX Tricky plays on
top of its music while the rider is Tricky (`tricky.bnk`).

A bank is a table of patch offsets, the patches (tagged fields: channels,
sample rate, sample count, where each channel's data starts, the codec) and
the sample data. SSX Tricky's banks use EA-XA version 2 (codec 10): 15-byte
frames of 28 samples, a predictor and a shift in the first byte; a frame that
starts with 0xEE carries the history it leaves behind and 28 samples as they are.
Each channel is coded on its own.
"""

from __future__ import annotations

import struct

MAGIC = b"BNKl\x05\x00"
PATCH = b"PT\x05\x00"
# Field tags of a patch.
CHANNELS, RATE, SAMPLES, DATA, CODEC = 0x82, 0x84, 0x85, 0x88, 0xA0
EA_XA_2 = 10
DEFAULT_RATE = 22050
# Predictor coefficients, in 1/256.
COEF1 = (0, 240, 460, 392)
COEF2 = (0, 0, -208, -220)
RAW_FRAME = 0xEE
FRAME_SAMPLES = 28

PCM_MAGIC = b"TRPCM1\x00\x00"


class FormatError(ValueError):
    pass


def patches(data: bytes) -> dict[int, dict[int, int]]:
    """The first sample of every used slot: field tag -> value."""
    if len(data) < 20 or data[:6] != MAGIC:
        raise FormatError("not a version 5 sound bank")
    count = struct.unpack_from("<H", data, 6)[0]
    header = struct.unpack_from("<I", data, 8)[0]
    if 20 + count * 4 > header or header > len(data):
        raise FormatError("the sound bank's header is cut short")
    found = {}
    for slot in range(count):
        entry = 20 + slot * 4
        offset = struct.unpack_from("<I", data, entry)[0]
        if not offset:
            continue
        at = entry + offset
        if data[at:at + 4] != PATCH:
            raise FormatError(f"slot {slot} of the sound bank is not a patch")
        at += 4
        fields: dict[int, int] = {}
        while at < header:
            tag = data[at]
            at += 1
            if tag in (0xFE, 0xFF):
                break
            if tag in (0xFC, 0xFD):
                continue
            size = data[at]
            fields[tag] = int.from_bytes(data[at + 1:at + 1 + size], "big")
            at += 1 + size
        found[slot] = fields
    return found


def decode(data: bytes, at: int, samples: int) -> list[int]:
    """One channel of EA-XA version 2, `samples` long, from offset `at`."""
    out: list[int] = []
    older = old = 0
    while len(out) < samples:
        if at >= len(data):
            raise FormatError("a sample runs past the end of the sound bank")
        info = data[at]
        if info == RAW_FRAME:
            if at + 61 > len(data):
                raise FormatError("a sample runs past the end of the sound bank")
            old, older = struct.unpack_from(">hh", data, at + 1)
            out.extend(struct.unpack_from(f">{FRAME_SAMPLES}h", data, at + 5))
            at += 61
            continue
        if at + 15 > len(data):
            raise FormatError("a sample runs past the end of the sound bank")
        predictor = info >> 4
        if predictor > 3:
            raise FormatError("unknown predictor in a sample")
        c1, c2, shift = COEF1[predictor], COEF2[predictor], (info & 15) + 8
        for i in range(FRAME_SAMPLES):
            byte = data[at + 1 + i // 2]
            nibble = byte >> 4 if i % 2 == 0 else byte & 15
            value = nibble << 28
            if value & 0x80000000:
                value -= 1 << 32
            value = ((value >> shift) + c1 * old + c2 * older) >> 8
            value = max(-32768, min(32767, value))
            out.append(value)
            older, old = old, value
        at += 15
    return out[:samples]


def sample(data: bytes, fields: dict[int, int]) -> tuple[int, list[tuple[int, int]]]:
    """A patch as (rate, stereo frames). Mono is doubled."""
    if fields.get(CODEC) != EA_XA_2:
        raise FormatError(f"codec {fields.get(CODEC)} of a sample is not EA-XA version 2")
    count = fields.get(SAMPLES)
    channels = fields.get(CHANNELS, 1)
    if not count or channels not in (1, 2) or any(DATA + c not in fields for c in range(channels)):
        raise FormatError("a sample without length or data")
    decoded = [decode(data, fields[DATA + c], count) for c in range(channels)]
    left, right = decoded[0], decoded[-1]
    return fields.get(RATE, DEFAULT_RATE), list(zip(left, right))


def render(slices: list[list[tuple[int, int]]], rate: int, bpm: float, passes: int, level: float) -> list[tuple[int, int]]:
    """A phrase as SSX Tricky plays it: slice after slice, each on its beat
    (a slice may ring into the next one), `passes` times through, at `level`."""
    beat = 60.0 / bpm * rate
    count = len(slices) * passes
    total = max(round(k * beat) + len(slices[k % len(slices)]) for k in range(count))
    left, right = [0.0] * total, [0.0] * total
    for k in range(count):
        at = round(k * beat)
        for i, (l, r) in enumerate(slices[k % len(slices)]):
            left[at + i] += l * level
            right[at + i] += r * level
    clamp = lambda v: max(-32768, min(32767, round(v)))  # noqa: E731
    return [(clamp(l), clamp(r)) for l, r in zip(left, right)]


def pcm(rate: int, frames: list[tuple[int, int]]) -> bytes:
    """The plugin's own file: magic, rate, frame count, 16-bit stereo."""
    flat = [v for frame in frames for v in frame]
    return PCM_MAGIC + struct.pack("<II", rate, len(frames)) + struct.pack(f"<{len(flat)}h", *flat)
