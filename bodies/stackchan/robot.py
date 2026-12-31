import binascii
import os
import re
import struct
import sys

SLOT = 0x4F0000
PAIRING = 4096
OURS = "clank-stackchan"
THEIRS = "stack-chan"
EXPECTED = {
    "nvs": (1, 2, 0x9000, 0x4000),
    "otadata": (1, 0, 0xD000, 0x2000),
    "phy_init": (1, 1, 0xF000, 0x1000),
    "ota_0": (0, 0x10, 0x20000, SLOT),
    "ota_1": (0, 0x11, 0x510000, SLOT),
    "assets": (1, 0x82, 0xA00000, 0x400000),
    "coredump": (1, 3, 0xE00000, 0x10000),
}


class Unknown(Exception):
    pass


def partitions(table):
    found = {}
    for at in range(0, len(table) - 31, 32):
        entry = table[at : at + 32]
        if entry[:2] != b"\xaa\x50":
            break
        kind, sub, offset, size = struct.unpack_from("<BBII", entry, 2)
        found[entry[12:28].split(b"\0")[0].decode(errors="replace")] = (kind, sub, offset, size)
    return found


def software(slot):
    if slot[:288] == b"\xff" * 288:
        return None
    if len(slot) < 288 or slot[0] != 0xE9 or slot[12] != 9 or slot[32:36] != struct.pack("<I", 0xABCD5432):
        return "something unknown"
    return slot[80:112].split(b"\0")[0].decode(errors="replace")


def check_robot(table, first, second, mode):
    if partitions(table) != EXPECTED:
        raise Unknown("its memory is not laid out like the StackChan we know")
    if software(first) != THEIRS:
        raise Unknown(f"the first slot holds {software(first) or 'nothing'}, not M5Stack's own software")
    allowed = {"clank": (None, OURS), "pair": (OURS,), "stackchan": (None, OURS, THEIRS)}[mode]
    if software(second) not in allowed:
        raise Unknown(f"the second slot holds {software(second) or 'nothing'}, which {mode} does not expect")


def check_image(image):
    if software(image) != OURS:
        raise Unknown("this file is not Clank's body software")
    if len(image) > SLOT - PAIRING:
        raise Unknown("this file is too big for the slot")


def pairing_block(text):
    certificate = rb"-----BEGIN CERTIFICATE-----\n[A-Za-z0-9+/=\n]+-----END CERTIFICATE-----\n"
    if not re.fullmatch(rb"clank-body 1\nwss://[!-~]+\n[0-9a-fA-F]{64}\n" + certificate, text) or len(text) >= PAIRING:
        raise Unknown("this is not a pairing file made by Clank")
    return text.ljust(PAIRING, b"\xff")


def start_from(slot):
    sequence = struct.pack("<I", slot + 1)
    crc = struct.pack("<I", binascii.crc32(sequence, 0xFFFFFFFF) & 0xFFFFFFFF)
    state = b"\0" * 4 if slot else b"\xff" * 4
    return (sequence + b"\xff" * 20 + state + crc).ljust(0x2000, b"\xff")


def read(path):
    with open(path, "rb") as file:
        return file.read()


def write(path, data):
    with open(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "wb") as file:
        file.write(data)


def main(command, *rest):
    if command == "robot":
        table, first, second, mode = rest
        check_robot(read(table), read(first), read(second), mode)
    elif command == "image":
        check_image(read(rest[0]))
    elif command == "pairing":
        write(rest[1], pairing_block(read(rest[0])))
    elif command == "start":
        write(rest[1], start_from(int(rest[0])))
    else:
        raise Unknown(f"no such command: {command}")


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except Unknown as problem:
        sys.exit(f"Stopped, and wrote nothing: {problem}.")
