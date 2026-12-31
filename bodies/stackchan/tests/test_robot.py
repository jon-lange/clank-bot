import os
import pathlib
import struct
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import robot

FAKE = """#!/usr/bin/env python3
import os, sys
words = sys.argv[1:]
flash = os.environ["FLASH"]
command = next(word for word in words if word.endswith("-flash"))
rest = words[words.index(command) + 1:]
at = int(rest[0], 0)
with open(flash, "r+b") as chip:
    chip.seek(at)
    if command == "read-flash":
        open(rest[2], "wb").write(chip.read(int(rest[1], 0)))
    else:
        data = open(rest[1], "rb").read()
        chip.write(data)
        print("WROTE", hex(at), len(data))
"""
PAIRING = b"clank-body 1\nwss://192.0.2.1:7777/botstack/v1\n" + b"a" * 64 + b"\n"
PAIRING += b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n"


NEW_IN_THE_SECOND_SLOT = struct.pack("<I", 2) + b"\xff" * 20 + b"\0" * 4 + b"\x74\x37\xf6\x55"


def software(name):
    head = bytearray(b"\0" * 4096)
    head[0], head[12] = 0xE9, 9
    head[32:36] = struct.pack("<I", 0xABCD5432)
    head[80 : 80 + len(name)] = name.encode()
    return bytes(head)


def table(change=lambda entries: entries):
    entries = change(dict(robot.EXPECTED))
    rows = [struct.pack("<2sBBII16sI", b"\xaa\x50", *place, name.encode(), 0) for name, place in entries.items()]
    return b"".join(rows).ljust(0xC00, b"\xff")


class Flash(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        root = pathlib.Path(self.folder.name)
        for name in ("flash.sh", "robot.py"):
            (root / name).write_bytes((HERE / name).read_bytes())
        (root / "flash.sh").chmod(0o755)
        (root / "build").mkdir()
        (root / "build/clank-stackchan.bin").write_bytes(software(robot.OURS))
        (root / "tools").mkdir()
        (root / "tools/esptool").write_text(FAKE)
        (root / "tools/esptool").chmod(0o755)
        (root / "pairing").write_bytes(PAIRING)
        self.root = root

    def run_on(self, *words, layout=None, first=None, second=b""):
        chip = bytearray(b"\xff" * 0x1000000)
        parts = {0x8000: layout or table(), 0x20000: first or software(robot.THEIRS), 0x510000: second}
        for at, data in parts.items():
            chip[at : at + len(data)] = data
        self.before = bytes(chip)
        path = self.root / "chip"
        path.write_bytes(chip)
        env = dict(os.environ, FLASH=str(path), PATH=f"{self.root}/tools:{os.environ['PATH']}")
        done = subprocess.run([str(self.root / "flash.sh"), *words], env=env, capture_output=True, text=True)
        self.after = path.read_bytes()
        changed = [at for at in range(0, len(chip), 4096) if self.before[at : at + 4096] != self.after[at : at + 4096]]
        return done, changed

    def refused(self, *words, **robot_like):
        done, changed = self.run_on(*words, **robot_like)
        self.assertNotEqual(done.returncode, 0, done.stdout)
        self.assertEqual(changed, [], done.stdout)
        self.assertNotIn("WROTE", done.stdout)

    def test_a_known_robot_gets_only_the_second_slot_and_the_start_choice(self):
        for second in (b"", software(robot.OURS)):
            done, changed = self.run_on("clank", "pretend", second=second)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertLessEqual(set(changed), {0xD000, 0x510000})
            self.assertEqual(self.after[0xD000:0xD020], NEW_IN_THE_SECOND_SLOT)
            self.assertEqual(robot.software(self.after[0x510000:]), robot.OURS)

    def test_going_back_changes_only_the_start_choice(self):
        done, changed = self.run_on("stackchan", "pretend", second=software(robot.OURS))
        self.assertEqual((done.returncode, changed), (0, [0xD000]), done.stderr)
        self.assertEqual(self.after[0xD000:0xD020], b"\x01\0\0\0" + b"\xff" * 24 + b"\x9a\x98\x43\x47")

    def test_pairing_goes_to_the_end_of_our_own_slot(self):
        done, changed = self.run_on("pair", "pretend", str(self.root / "pairing"), second=software(robot.OURS))
        self.assertEqual((done.returncode, changed), (0, [0xD000, 0x9FF000]), done.stderr)
        self.assertEqual(self.after[0xD000:0xD020], NEW_IN_THE_SECOND_SLOT)
        self.assertEqual(self.after[0x9FF000:0xA00000], PAIRING.ljust(4096, b"\xff"))
        self.assertNotIn("a" * 64, done.stdout + done.stderr)

    def test_anything_unknown_is_refused(self):
        def moved(entries):
            entries["ota_1"] = (0, 0x11, 0x500000, robot.SLOT)
            return entries

        def extra(entries):
            entries["more"] = (1, 0x40, 0xF00000, 0x1000)
            return entries

        pair = ("pair", "pretend", str(self.root / "pairing"))
        self.refused("clank", "pretend", layout=table(moved))
        self.refused("clank", "pretend", layout=table(extra))
        self.refused("clank", "pretend", layout=b"\xff" * 0xC00)
        self.refused("clank", "pretend", first=b"\xff" * 4096)
        self.refused("clank", "pretend", first=software("xiaozhi"))
        self.refused("clank", "pretend", second=software(robot.THEIRS))
        self.refused("clank", "pretend", second=b"garbage" * 100)
        self.refused("stackchan", "pretend", first=software(robot.OURS))
        self.refused(*pair)
        self.refused(*pair, second=software(robot.THEIRS))
        self.refused("clank")
        self.refused("erase", "pretend")

    def test_a_wrong_file_is_refused(self):
        pairing = self.root / "pairing"
        for text in (b"", PAIRING[:-9], PAIRING.replace(b"wss", b"ws"), PAIRING.replace(b"\n", b"\r\n"), PAIRING * 2):
            pairing.write_bytes(text)
            self.refused("pair", "pretend", str(pairing), second=software(robot.OURS))
        image = self.root / "build/clank-stackchan.bin"
        for data in (b"", software(robot.THEIRS), software(robot.OURS).ljust(robot.SLOT, b"\0")):
            image.write_bytes(data)
            self.refused("clank", "pretend")


if __name__ == "__main__":
    unittest.main()
