"""Turns a cartridge model (glTF binary) into the height map draw.py shades.

    python3 tools/added_carts/height.py model.glb heights/nes.png

The maps in heights/ come from the RetroXR project's cartridge models by Ryan McClelland, built from
photographs and caliper measurements of real cartridges and licensed GPL-3.0 as this project is:
https://github.com/RetroXR/RetroXR, RetroXR/imported-assets/carts. The NES shell is nes_cart.glb,
snes is snes_cart_type_a.glb, sfc is sfc_cart.glb and genesis is genesis_cart.glb.

A map is 16-bit grey, PX pixels to the millimetre. 0 is outside the cart, and above that each step is
1/1000 mm, counted from DEPTH behind the cart's middle. Labels, boards and rear stickers are left out.
Needs numpy and Pillow.
"""

import json
import struct
import sys

import numpy as np
from PIL import Image

PX = 10
DEPTH = 12.0
SKIP = ("Label", "Connector", "Rear_Sticker", "Caution", "Molded", "Cavity", "Grounding")
TYPES = {5126: "f4", 5125: "u4", 5123: "u2", 5121: "u1"}


class Model:
    def __init__(self, path):
        raw = open(path, "rb").read()
        size = struct.unpack("<I", raw[12:16])[0]
        self.head = json.loads(raw[20 : 20 + size])
        self.data = raw[28 + size :]

    def read(self, index):
        a = self.head["accessors"][index]
        view = self.head["bufferViews"][a["bufferView"]]
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
        at = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        flat = np.frombuffer(self.data, TYPES[a["componentType"]], a["count"] * wide, at)
        return flat.reshape(-1, wide) if wide > 1 else flat

    def triangles(self):
        for node in self.head["nodes"]:
            if "mesh" not in node or node["name"].startswith(SKIP):
                continue
            for part in self.head["meshes"][node["mesh"]]["primitives"]:
                points = self.read(part["attributes"]["POSITION"])
                points = (points + np.array(node.get("translation", [0, 0, 0]))) * 1000
                yield from points[self.read(part["indices"]).astype(int)].reshape(-1, 3, 3)


def height_map(path):
    tris = np.array(list(Model(path).triangles()))
    low, high = tris.reshape(-1, 3).min(0), tris.reshape(-1, 3).max(0)
    w, h = (int(round((high[i] - low[i]) * PX)) for i in (0, 1))
    top = np.full((h, w), -np.inf)
    for t in tris:
        x, y, z = (t[:, 0] - low[0]) * PX, (high[1] - t[:, 1]) * PX, t[:, 2]
        area = (y[1] - y[2]) * (x[0] - x[2]) + (x[2] - x[1]) * (y[0] - y[2])
        if abs(area) < 1e-9:
            continue
        x0, x1 = max(0, int(x.min() - 0.5)), min(w, int(x.max() + 1.5))
        y0, y1 = max(0, int(y.min() - 0.5)), min(h, int(y.max() + 1.5))
        if x1 <= x0 or y1 <= y0:
            continue
        gx, gy = np.arange(x0, x1) + 0.5, (np.arange(y0, y1) + 0.5)[:, None]
        a = ((y[1] - y[2]) * (gx - x[2]) + (x[2] - x[1]) * (gy - y[2])) / area
        b = ((y[2] - y[0]) * (gx - x[2]) + (x[0] - x[2]) * (gy - y[2])) / area
        c = 1 - a - b
        hit = (a >= -1e-6) & (b >= -1e-6) & (c >= -1e-6)
        there = top[y0:y1, x0:x1]
        np.maximum(there, np.where(hit, a * z[0] + b * z[1] + c * z[2], -np.inf), out=there)
    return np.where(np.isfinite(top), np.clip((top + DEPTH) * 1000, 1, 65535), 0).astype(np.uint16)


if __name__ == "__main__":
    Image.fromarray(height_map(sys.argv[1])).save(sys.argv[2], optimize=True)
