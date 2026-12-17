import struct
import unittest

import bank


def field(tag, value, size):
    return bytes([tag, size]) + value.to_bytes(size, "big")


def make(patches_fields, data):
    """A bank with one patch per entry of `patches_fields` (None: empty slot)."""
    count = len(patches_fields)
    table = bytearray(count * 4)
    body = b""
    for slot, fields in enumerate(patches_fields):
        if fields is None:
            continue
        struct.pack_into("<I", table, slot * 4, (count - slot) * 4 + len(body))
        body += bank.PATCH + b"".join(field(*f) for f in fields) + b"\xff"
    header = 20 + len(table) + len(body)
    fixed = [(tag, value + header if tag in (bank.DATA, bank.DATA + 1) else value, size) for fields in patches_fields
             if fields for tag, value, size in fields]
    # Second pass with the data offsets made absolute.
    body, at = b"", 0
    it = iter(fixed)
    for slot, fields in enumerate(patches_fields):
        if fields is None:
            continue
        struct.pack_into("<I", table, slot * 4, (count - slot) * 4 + len(body))
        body += bank.PATCH + b"".join(field(*next(it)) for _ in fields) + b"\xff"
    return bank.MAGIC + struct.pack("<HIII", count, header, len(data), 0) + bytes(table) + body + data


class Decode(unittest.TestCase):
    def test_a_raw_frame_is_taken_as_it_is(self):
        values = list(range(-14, 14))
        frame = bytes([bank.RAW_FRAME]) + struct.pack(">hh", 5, 6) + struct.pack(">28h", *values)
        self.assertEqual(bank.decode(frame, 0, 28), values)

    def test_without_a_predictor_a_nibble_is_shifted_into_place(self):
        # predictor 0, shift 12 + 8: nibble n becomes n, a negative one too
        frame = bytes([0x0C]) + bytes([0x7F, 0x18]) + bytes(12)
        self.assertEqual(bank.decode(frame, 0, 4), [7, -1, 1, -8])

    def test_the_first_predictor_carries_the_last_sample_on(self):
        # predictor 1: 240/256 of the sample before. A raw frame states the
        # history it leaves behind (its own last two samples) up front.
        raw = bytes([bank.RAW_FRAME]) + struct.pack(">hh", 256, 0) + struct.pack(">28h", *([0] * 27 + [256]))
        frame = bytes([0x1C]) + bytes(14)
        self.assertEqual(bank.decode(raw + frame, 0, 31)[28:], [240, 225, 210])

    def test_a_sample_that_ends_inside_a_frame_is_cut_there(self):
        frame = bytes([0x0C]) + bytes([0x12]) + bytes(13)
        self.assertEqual(bank.decode(frame, 0, 2), [1, 2])

    def test_data_that_ends_early_is_an_error(self):
        with self.assertRaises(bank.FormatError):
            bank.decode(bytes([0x0C]) + bytes(14), 0, 29)


class Patches(unittest.TestCase):
    def test_a_stereo_patch_comes_out_as_frames_at_its_rate(self):
        left = bytes([0x0C, 0x12]) + bytes(13)
        right = bytes([0x0C, 0x34]) + bytes(13)
        data = make([
            [(bank.CHANNELS, 2, 1), (bank.RATE, 24000, 2), (bank.SAMPLES, 2, 1), (bank.DATA, 0, 4),
             (bank.DATA + 1, 15, 4), (bank.CODEC, 10, 1)],
            None,
            [(bank.SAMPLES, 1, 1), (bank.DATA, 15, 4), (bank.CODEC, 10, 1)],
        ], left + right)
        found = bank.patches(data)
        self.assertEqual(sorted(found), [0, 2])
        self.assertEqual(bank.sample(data, found[0]), (24000, [(1, 3), (2, 4)]))
        self.assertEqual(bank.sample(data, found[2]), (bank.DEFAULT_RATE, [(3, 3)]), "mono is doubled")

    def test_another_codec_is_refused(self):
        data = make([[(bank.SAMPLES, 1, 1), (bank.DATA, 0, 4), (bank.CODEC, 7, 1)]], bytes(15))
        with self.assertRaises(bank.FormatError):
            bank.sample(data, bank.patches(data)[0])

    def test_something_else_is_not_a_bank(self):
        with self.assertRaises(bank.FormatError):
            bank.patches(b"BIGF" + bytes(40))

    def test_a_phrase_puts_each_slice_on_its_beat(self):
        # 600 beats a minute at 100 Hz: a beat every 10 frames
        slices = [[(100, -100)] * 12, [(10, 10)] * 3]
        out = bank.render(slices, 100, 600, 2, 0.5)
        self.assertEqual(len(out), 33)
        self.assertEqual(out[0], (50, -50))
        self.assertEqual(out[10], (55, -45), "the first slice rings into the second")
        self.assertEqual(out[12], (5, 5))
        self.assertEqual(out[13], (0, 0))
        self.assertEqual(out[20], (50, -50), "the second pass")
        self.assertEqual(out[32], (5, 5))

    def test_a_loud_overlap_is_clamped(self):
        out = bank.render([[(30000, -30000)] * 3, [(30000, -30000)]], 2, 60, 1, 1.0)
        self.assertEqual(out[2], (32767, -32768))

    def test_the_pcm_file_states_rate_and_length(self):
        blob = bank.pcm(22050, [(1, -1), (2, -2)])
        self.assertEqual(blob[:8], bank.PCM_MAGIC)
        self.assertEqual(struct.unpack_from("<II4h", blob, 8), (22050, 2, 1, -1, 2, -2))


if __name__ == "__main__":
    unittest.main()
