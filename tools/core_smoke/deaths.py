#!/usr/bin/env python3
"""Check that the SNES cores show the game's memory, which the death tally reads: deaths.py SYSTEM

Plays a small program of our own that sets the two bytes Super Mario World uses for "a level is
running" and "Mario is dying", and fails if a core does not hand them over.
"""
import ctypes as C
import multiprocessing
import pathlib
import sys
import tempfile

import play

WORK_RAM, SIZE = 2, 0x20000
DOING, PART = 0x71, 0x100


def program():
    code = bytes([0x78, 0xA2, 0xFF, 0x9A, 0xA9, 0x14, 0x8D, 0x00, 0x01, 0xA9, 9, 0x85, 0x71, 0x80, 0xFE])
    rom = bytearray(0x8000)
    rom[: len(code)] = code
    rom[0x7FC0:0x7FD5] = b"CART DEATHS TEST     "
    rom[0x7FD5:0x7FDC] = bytes([0x20, 0x00, 0x05, 0x00, 0x01, 0x33, 0])
    rom[0x7FDC:0x7FE0] = b"\xff\xff\x00\x00"
    rom[0x7FEA:0x8000] = b"\x00\x80" * 11
    total = sum(rom) & 0xFFFF
    rom[0x7FDC:0x7FE0] = (total ^ 0xFFFF).to_bytes(2, "little") + total.to_bytes(2, "little")
    return bytes(rom)


def look(core_path, game, answer):
    core = play.open_core(core_path, game)
    core.retro_get_memory_data.restype = C.c_void_p
    core.retro_get_memory_size.restype = C.c_size_t
    for _ in range(30):
        core.retro_run()
    size, data = core.retro_get_memory_size(WORK_RAM), core.retro_get_memory_data(WORK_RAM)
    answer.put(C.string_at(data, size) if size and data else b"")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as d:
        game = pathlib.Path(d) / "deaths.sfc"
        game.write_bytes(program())
        for core in ("snes9x", "supafaust"):
            queue = multiprocessing.Queue()
            run = multiprocessing.Process(target=look, args=(f"{sys.argv[1]}/{core}_libretro.so", str(game), queue))
            run.start()
            ram = queue.get(timeout=60)
            run.join(5)
            run.kill()
            assert len(ram) >= SIZE, f"{core} does not show the game's memory"
            assert (ram[DOING], ram[PART]) == (9, 0x14), f"{core} shows some other memory"
            print(f"ok: {core} shows the game's memory")
