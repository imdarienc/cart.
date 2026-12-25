#!/usr/bin/env python3
"""Check that a game's battery save survives a change of core, both ways: battery.py SYSTEM

Writes a small program of our own for each added system. It adds one to a byte of its save each time
it starts. Each system's two cores then take turns on the same save, which is handed over the way
slot does it, and nothing else in it may change.
"""
import ctypes as C
import multiprocessing
import pathlib
import sys
import tempfile

import play

COUNT, MARK, PATTERN = 0x10, 0x20, range(0x100, 0x180)


def nes():
    code = bytes([0x78, 0xD8, 0xA2, 0xFF, 0x9A, 0xAD, COUNT, 0x60, 0x18, 0x69, 1, 0x8D, COUNT, 0x60])
    code += bytes([0xA9, 0xA5, 0x8D, MARK, 0x60, 0x4C, 0x13, 0xC0])
    prg = bytearray(0x8000)
    for bank in (0, 0x4000):
        prg[bank : bank + len(code)] = code
        prg[bank + 0x3FFA : bank + 0x4000] = b"\x00\xc0" * 3
    return b"NES\x1a\x02\x01\x12\x00" + bytes(8) + prg + bytes(0x2000), 1


def snes():
    code = bytes([0x78, 0xAF, COUNT, 0, 0x70, 0x18, 0x69, 1, 0x8F, COUNT, 0, 0x70])
    code += bytes([0xA9, 0xA5, 0x8F, MARK, 0, 0x70, 0x80, 0xFE])
    rom = bytearray(0x8000)
    rom[: len(code)] = code
    rom[0x7FC0:0x7FD5] = b"CART BATTERY TEST    "
    rom[0x7FD5:0x7FDC] = bytes([0x20, 0x02, 0x05, 0x03, 0x01, 0x33, 0])
    rom[0x7FDC:0x7FE0] = b"\xff\xff\x00\x00"
    rom[0x7FEA:0x8000] = b"\x00\x80" * 11
    total = sum(rom) & 0xFFFF
    rom[0x7FDC:0x7FE0] = (total ^ 0xFFFF).to_bytes(2, "little") + total.to_bytes(2, "little")
    return bytes(rom), 1


def genesis():
    """Its save has a chip on the odd bytes alone, as most did."""
    at = lambda n: (0x200001 + 2 * n).to_bytes(4, "big")
    code = b"\x10\x39" + at(COUNT) + b"\x52\x00\x13\xc0" + at(COUNT) + b"\x13\xfc\x00\xa5" + at(MARK) + b"\x60\xfe"
    rom = bytearray(0x20000)
    rom[0:8] = (0xFFFF00).to_bytes(4, "big") + (0x200).to_bytes(4, "big")
    rom[0x100:0x1B0] = b"SEGA MEGA DRIVE (C)CART 2026.DEC".ljust(0xB0)
    rom[0x1A0:0x1B0] = bytes(4) + (0x1FFFF).to_bytes(4, "big") + b"\x00\xff\x00\x00\x00\xff\xff\xff"
    rom[0x1B0:0x1BC] = b"RA\xf8\x20" + (0x200001).to_bytes(4, "big") + (0x203FFF).to_bytes(4, "big")
    rom[0x1BC:0x200] = b"JUE".rjust(0x37).ljust(0x44)
    rom[0x200 : 0x200 + len(code)] = code
    return bytes(rom), 2


def game_gear():
    code = bytes([0xF3, 0x31, 0xF0, 0xDF, 0x3E, 8, 0x32, 0xFC, 0xFF, 0x3A, COUNT, 0x80, 0x3C, 0x32, COUNT, 0x80])
    code += bytes([0x3E, 0xA5, 0x32, MARK, 0x80, 0x18, 0xFE])
    # Any smaller and there is no mapper on the cart, and no save.
    rom = bytearray(0x20000)
    rom[: len(code)] = code
    rom[0x7FF0:0x7FF8], rom[0x7FFF] = b"TMR SEGA", 0x6C
    return bytes(rom), 1


def turn(core_path, game, save, answer):
    """One sitting: the save goes in after the game loads, and comes out after a second of play."""
    core = play.open_core(core_path, game)
    core.retro_get_memory_data.restype = C.c_void_p
    core.retro_get_memory_size.restype = C.c_size_t
    if save:
        room = core.retro_get_memory_size(0)
        if not room:
            return answer.put("the core has no room for the save")
        put = save + b"\xff" * max(0, room - len(save)) if "picodrive" in core_path else save
        C.memmove(core.retro_get_memory_data(0), put[:room], min(room, len(put)))
    for _ in range(60):
        core.retro_run()
    size = core.retro_get_memory_size(0)
    answer.put(C.string_at(core.retro_get_memory_data(0), size) if size else "the core kept no save")


def check(system, name, made, cores):
    rom, step = made
    first = 1 if step == 2 else 0
    at = lambda n: first + n * step
    with tempfile.TemporaryDirectory() as d:
        game = pathlib.Path(d) / f"battery.{name}"
        game.write_bytes(rom)
        save = b""
        for n, core in enumerate((*cores, *cores)):
            queue = multiprocessing.Queue()
            args = (f"{system}/{core}_libretro.so", str(game), bytes(save), queue)
            run = multiprocessing.Process(target=turn, args=args)
            run.start()
            got = queue.get(timeout=60)
            run.join(5)
            run.kill()
            assert not isinstance(got, str), f"{core}: {got}"
            old, save = save, bytearray(got)
            assert save[at(MARK)] == 0xA5, f"{core}: the game's save is not where it should be"
            if n:
                assert save[at(COUNT)] == (old[at(COUNT)] + 1) & 0xFF, f"{core} lost the save"
                kept = [save[at(i)] for i in PATTERN]
                assert kept == [i & 0xFF for i in PATTERN], f"{core} changed the rest of the save"
            for i in PATTERN:
                if at(i) >= len(save):
                    save.extend(b"\xff" * (at(i) + 1 - len(save)))
                save[at(i)] = i & 0xFF
    print(f"ok: {cores[0]} and {cores[1]} share a save")


if __name__ == "__main__":
    folder = sys.argv[1]
    check(folder, "nes", nes(), ("fceumm", "nestopia"))
    check(folder, "sfc", snes(), ("snes9x", "supafaust"))
    check(folder, "md", genesis(), ("genesis_plus_gx", "picodrive"))
    check(folder, "gg", game_gear(), ("genesis_plus_gx", "gearsystem"))
