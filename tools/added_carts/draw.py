"""Draws the cart shells Cart adds to slot, in the manner of slot's own: 50% grey moulded plastic
with a grey label well, which the app tints with each game's colour.

Every shell keeps the canvas of one of slot's carts, so the shelf, the slot, the gift box and the
studio place it as they place that one: NES and Game Gear use the Game Boy pak's 312x337, SNES and
Genesis the GBA cart's 360x212.

    python3 tools/added_carts/draw.py assets crates/slot-ui/assets/label.ttf

writes <name>_cart.png (the silhouette) and <name>_neutral.png (the shell) into the first folder.
The label wells here are the ones in crates/slot-ui/src/cart.rs. Needs numpy and Pillow.
"""

import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OVER = 4
GREY = 128.0


class Shell:
    def __init__(self, w, h, font, seed):
        self.w, self.h, self.font = w, h, font
        self.size = (w * OVER, h * OVER)
        self.body = Image.new("L", self.size, 0)
        self.shade = np.zeros((h * OVER, w * OVER), np.float32)
        self.rng = np.random.default_rng(seed)

    def mask(self, paint):
        img = Image.new("L", self.size, 0)
        paint(ImageDraw.Draw(img))
        return img

    def box(self, x, y, w, h, r=0, corners=None):
        at = [x * OVER, y * OVER, (x + w) * OVER - 1, (y + h) * OVER - 1]
        return self.mask(
            lambda d: d.rounded_rectangle(at, r * OVER, fill=255, corners=corners)
        )

    def polygon(self, points):
        return self.mask(lambda d: d.polygon([(x * OVER, y * OVER) for x, y in points], fill=255))

    def text(self, words, px, cx, cy, tracking=0.0, lean=0.0):
        font = ImageFont.truetype(self.font, int(px * OVER))
        gap = tracking * OVER
        wide = sum(font.getlength(c) + gap for c in words) - gap
        img = Image.new("L", self.size, 0)
        d = ImageDraw.Draw(img)
        x = cx * OVER - wide / 2
        for c in words:
            d.text((x, cy * OVER), c, font=font, fill=255, anchor="lm")
            x += font.getlength(c) + gap
        if lean:
            y0 = cy * OVER
            img = img.transform(
                img.size, Image.AFFINE, (1, lean, -lean * y0, 0, 1, 0), Image.BICUBIC
            )
        return img

    def solid(self, mask):
        self.body = Image.fromarray(np.maximum(np.asarray(self.body), np.asarray(mask)))

    def cut(self, mask):
        self.body = Image.fromarray(
            np.minimum(np.asarray(self.body), 255 - np.asarray(mask))
        )

    def relief(self, mask, depth, bevel, level=0.0):
        """Raise (depth > 0) or sink a shape. The light comes from the top left."""
        soft = np.asarray(mask.filter(ImageFilter.GaussianBlur(bevel * OVER)), np.float32) / 255
        gy, gx = np.gradient(soft)
        self.shade += (gy * 1.0 + gx * 0.55) * depth * bevel * OVER * 2.2
        self.shade += np.asarray(mask, np.float32) / 255 * level

    def ridges(self, x, y, w, h, pitch, depth=30):
        at = y
        while at + pitch * 0.55 <= y + h:
            self.relief(self.box(x, at, w, pitch * 0.55, pitch * 0.25), depth, 0.7, -7)
            at += pitch

    def well(self, x, y, w, h, r):
        self.relief(self.box(x - 1, y - 1, w + 2, h + 2, r), -44, 0.8)
        return (x, y, w, h)

    def arrow(self, cx, y, w, h):
        self.relief(
            self.polygon([(cx - w / 2, y), (cx + w / 2, y), (cx, y + h)]), -34, 0.7, -16
        )

    def small(self, a):
        return np.asarray(a, np.float32).reshape(self.h, OVER, self.w, OVER).mean((1, 3))

    def save(self, folder, name, label):
        self.relief(self.body, 40, 1.6)
        alpha = self.small(np.asarray(self.body))
        grain = self.rng.normal(0, 1, (self.h, self.w))
        coarse = Image.fromarray((self.rng.random((self.h, self.w)) * 255).astype(np.uint8))
        coarse = np.asarray(coarse.filter(ImageFilter.GaussianBlur(0.8)), np.float32)
        coarse = (coarse - coarse.mean()) / coarse.std()
        fall = np.linspace(5, -7, self.h)[:, None]
        grey = GREY + self.small(self.shade) + grain * 2.6 + coarse * 3.4 + fall
        x, y, w, h = label
        grey[y : y + h, x : x + w] = 118 + grain[y : y + h, x : x + w] * 1.2
        grey = np.clip(grey, 26, 226)
        out = np.zeros((self.h, self.w, 4), np.uint8)
        out[..., :3] = grey[..., None]
        out[..., 3] = np.round(alpha)
        Image.fromarray(out).save(f"{folder}/{name}_neutral.png")
        out[..., :3] = 255
        Image.fromarray(out).save(f"{folder}/{name}_cart.png")


def nes(folder, font):
    s = Shell(312, 337, font, 1)
    s.solid(s.box(10, 0, 292, 337, 5))
    # The foot is narrower, where the cart goes into the console.
    s.cut(s.box(10, 300, 7, 37))
    s.cut(s.box(295, 300, 7, 37))
    s.relief(s.box(10, 262, 292, 3), -30, 0.7, -10)
    # The grip runs down the left of the label.
    s.relief(s.box(20, 13, 50, 238, 3), -26, 1.0, -9)
    s.ridges(24, 18, 42, 230, 11.5, 40)
    label = s.well(78, 14, 212, 236, 3)
    s.arrow(156, 280, 54, 30)
    s.save(folder, "nes", label)


def snes(folder, font):
    s = Shell(360, 212, font, 2)
    s.solid(s.box(12, 0, 336, 212, 13, (True, True, False, False)))
    s.cut(s.box(12, 186, 9, 26))
    s.cut(s.box(339, 186, 9, 26))
    # A raised centre with a ribbed wing on each side.
    for x in (12, 306):
        s.relief(s.box(x, 0, 42, 212), -20, 1.6, -11)
        s.ridges(x + 7, 78, 28, 96, 13, 42)
    s.relief(s.box(54, -8, 252, 228), 30, 1.4, 3)
    label = s.well(68, 16, 224, 122, 6)
    s.relief(s.box(68, 150, 224, 36, 16), -28, 1.0, -8)
    s.relief(s.text("SUPER NINTENDO", 19, 180, 168.5, 0.6), 46, 0.6, 14)
    s.arrow(180, 194, 40, 12)
    s.save(folder, "snes", label)


def genesis(folder, font):
    s = Shell(360, 212, font, 3)
    # Broad shoulders that curve into the sides.
    s.solid(s.box(18, 0, 324, 212, 44, (True, True, False, False)))
    s.solid(s.box(18, 120, 324, 92, 3))
    s.cut(s.box(18, 176, 10, 36))
    s.cut(s.box(332, 176, 10, 36))
    s.relief(s.box(34, 8, 292, 162, 32, (True, True, False, False)), 24, 1.6, 4)
    s.relief(s.box(28, 178, 304, 3), -30, 0.8, -10)
    for x in (22, 328):
        for at in (70, 80, 90, 100, 110):
            s.relief(s.box(x, at, 10, 5, 2), 36, 0.7, 2)
    label = s.well(62, 40, 236, 124, 7)
    s.relief(s.text("GENESIS", 20, 180, 23.5, 4.0, 0.2), -46, 0.6, -20)
    s.arrow(180, 188, 60, 15)
    s.save(folder, "genesis", label)


def game_gear(folder, font):
    s = Shell(312, 337, font, 4)
    s.solid(s.box(10, 0, 292, 337, 30, (True, True, False, False)))
    s.solid(s.box(10, 200, 292, 137, 4))
    # A thumb scoop on each side.
    for x in (3, 295):
        s.cut(s.box(x, 24, 14, 46, 7))
    s.relief(s.box(26, 12, 260, 58, 24), -30, 1.4, -8)
    s.relief(s.text("GAME GEAR", 31, 156, 42, 2.0, 0.18), 50, 0.8, 16)
    label = s.well(44, 84, 224, 206, 8)
    s.relief(s.box(10, 300, 292, 2), -26, 0.7, -8)
    s.arrow(156, 309, 46, 18)
    s.save(folder, "gg", label)


if __name__ == "__main__":
    for draw in (nes, snes, genesis, game_gear):
        draw(sys.argv[1], sys.argv[2])
