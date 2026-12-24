# Cart

A simple, cartridge-first frontend for the Anbernic RG SP. Cart is a fork of
[Slot](https://github.com/slot-cfw/slot): everything Slot does is here and looks the same, with four more
systems on the shelf.

Cart is not an official Slot release and is not affiliated with the Slot project. Please don't take problems
with Cart to Slot's Discord or issue tracker.

<p align="center">
<img src=".github/resources/screenshots/carousel.gif" width="60%" alt="Scrolling the cart carousel">
</p>

## Systems

| System | Folder in `Games/` | Files | Emulator |
| --- | --- | --- | --- |
| Game Boy Advance | `GBA` | `.gba` | mGBA or gpSP |
| Game Boy, Game Boy Color | `GB`, `GBC` | `.gb` `.gbc` | Gambatte or mGBA |
| Nintendo Entertainment System | `NES` | `.nes` `.unf` `.unif` | FCEUmm |
| Super Nintendo | `SNES` | `.sfc` `.smc` | Snes9x |
| Sega Genesis | `GENESIS` | `.md` `.gen` `.smd` `.bin` | Genesis Plus GX |
| Sega Game Gear | `GG` | `.gg` | Genesis Plus GX |

The four systems Cart adds have one emulator each, so there is nothing to choose. They get their own
cartridges, label art, save states, screenshots, rewind and fast-forward, like Slot's own systems.

Games must be unzipped. European (PAL) games for the added systems run faster than they should, because the
screen always runs at 60 frames a second. Use the American versions.

## Installing

Follow [Slot's installing guide](https://slot-cfw.fyi/installing/), with Cart's zip in place of Slot's. Cart
works on the devices Slot does: the RG SP, RG 34XX and RG 34XXSP.

To build the zip, run the `release` workflow by hand from the Actions tab and download what it makes, or run
`task dist:device` on a computer with Docker.

## Cart art

**Fetch Art** finds labels for every system. Game Boy art comes from Slot's art server. Art for the added
systems comes from the [libretro thumbnails](https://github.com/libretro-thumbnails), matched by the game's
checksum and then by its file name, so a file named after its game (`Super Mario World.sfc`) is enough.

## Licences

Cart's own code is GPL-3.0, like Slot's. The emulators keep their own licences, which are in `licenses/`.
**Snes9x and Genesis Plus GX may not be sold or used commercially**, so neither may a device or card that has
Cart on it. The sources of every added core ship on the card, in `System/licenses`.

## Credits

Cart is Slot with a few more cartridges. The frontend is by the
[Slot](https://github.com/slot-cfw/slot) project and its carts and scenery are by
[Markus](https://github.com/MarkusMaribu). The emulators are [mGBA](https://mgba.io),
[gpSP](https://github.com/libretro/gpsp), [Gambatte](https://github.com/libretro/gambatte-libretro),
[FCEUmm](https://github.com/libretro/libretro-fceumm), [Snes9x](https://github.com/libretro/snes9x) and
[Genesis Plus GX](https://github.com/libretro/Genesis-Plus-GX). The console pictures on the web page are from
[RetroArch's assets](https://github.com/libretro/retroarch-assets) (CC BY 4.0).

The code Cart adds, and the art for its cartridges, were made with Claude.
