#!/usr/bin/env python3
"""Play a game in a libretro core without a screen and fail if it does not work.

    play.py CORE.so GAME

Checks that the core loads, that the game draws and makes sound buffers, and that a save state loads
back to the same picture. Prints the time a frame takes.
"""
import ctypes as C
import sys
import time


class Game(C.Structure):
    _fields_ = [("path", C.c_char_p), ("data", C.c_void_p), ("size", C.c_size_t), ("meta", C.c_char_p)]


SYSTEM_DIR, SAVE_DIR, PIXEL_FORMAT = 9, 31, 10
seen = {"frames": 0, "picture": b"", "size": None, "sound": 0}


def environment(cmd, data):
    if cmd in (SYSTEM_DIR, SAVE_DIR):
        C.cast(data, C.POINTER(C.c_char_p))[0] = b"/tmp"
        return True
    return cmd == PIXEL_FORMAT


def video(data, width, height, pitch):
    seen["frames"] += 1
    if data:
        seen["size"], seen["picture"] = (width, height), C.string_at(data, pitch * height)


def sound(_, frames):
    seen["sound"] += frames
    return frames


def open_core(core_path, game_path):
    core = C.CDLL(core_path)
    keep = {
        "environment": C.CFUNCTYPE(C.c_bool, C.c_uint, C.c_void_p)(environment),
        "video_refresh": C.CFUNCTYPE(None, C.c_void_p, C.c_uint, C.c_uint, C.c_size_t)(video),
        "audio_sample": C.CFUNCTYPE(None, C.c_int16, C.c_int16)(lambda *_: sound(0, 1) and None),
        "audio_sample_batch": C.CFUNCTYPE(C.c_size_t, C.c_void_p, C.c_size_t)(sound),
        "input_poll": C.CFUNCTYPE(None)(lambda: None),
        "input_state": C.CFUNCTYPE(C.c_int16, C.c_uint, C.c_uint, C.c_uint, C.c_uint)(lambda *_: 0),
    }
    for name, callback in keep.items():
        getattr(core, f"retro_set_{name}")(callback)
    core.retro_init()
    rom = open(game_path, "rb").read()
    game = Game(game_path.encode(), C.cast(C.c_char_p(rom), C.c_void_p), len(rom), None)
    core.retro_load_game.restype = C.c_bool
    assert core.retro_load_game(C.byref(game)), "the core refused the game"
    core.keep = (keep, rom, game)
    return core


def main(core_path, game_path):
    core = open_core(core_path, game_path)

    def run(n):
        began = time.perf_counter()
        for _ in range(n):
            core.retro_run()
        return (time.perf_counter() - began) * 1000 / n

    ms = run(300)
    assert seen["size"] and len(set(seen["picture"])) > 1, "nothing was drawn"
    assert seen["sound"] > 0, "no sound came out"
    core.retro_serialize_size.restype = C.c_size_t
    core.retro_serialize.restype = core.retro_unserialize.restype = C.c_bool
    core.retro_serialize.argtypes = core.retro_unserialize.argtypes = [C.c_void_p, C.c_size_t]
    size = core.retro_serialize_size()
    state = C.create_string_buffer(size)
    assert core.retro_serialize(state, size), "no save state was made"
    run(3)
    want = seen["picture"]
    run(60)
    assert core.retro_unserialize(state, size), "the save state was refused"
    run(3)
    assert seen["picture"] == want, "the picture differs after loading the save state"
    print(f"ok: {core_path.rsplit('/', 1)[-1]} drew {seen['size']} at {ms:.2f} ms a frame")


if __name__ == "__main__":
    main(*sys.argv[1:])
