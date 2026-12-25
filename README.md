<div align="center">

<img align="top" src=".github/resources/hero.webp" width="100%" alt="cart. A bespoke, cartridge-centric frontend for the Anbernic RG SP."><br><a href="https://github.com/imdarienc/cart./releases/latest"><img align="top" src=".github/resources/badges/release.svg" width="20.7142%" alt="Download"></a><a href="site/docs/guide/shelf.md"><img align="top" src=".github/resources/badges/guide.svg" width="19.5238%" alt="Guide"></a><a href="#what-does-it-play"><img align="top" src=".github/resources/badges/systems.svg" width="19.5238%" alt="Systems"></a><a href="#how-do-i-install-it"><img align="top" src=".github/resources/badges/install.svg" width="19.5238%" alt="Install"></a><a href="https://github.com/slot-cfw/slot"><img align="top" src=".github/resources/badges/slot.svg" width="20.7142%" alt="Built on slot."></a>

</div>

---

# What is cart?

A bespoke, cartridge-centric frontend for the Anbernic RG SP.

cart is a fork of [slot](https://github.com/slot-cfw/slot). Everything slot does is here and looks the same, with NES, Super Nintendo, Genesis and Game Gear added to the shelf.

---

# What does it look like?

<p align="center">
<img src=".github/resources/screenshots/systems.gif" width="48%" alt="Scrolling the cart carousel across the NES, Genesis, Game Gear and Super Nintendo shelves">
<img src=".github/resources/screenshots/carousel.gif" width="48%" alt="Scrolling the cart carousel across the Game Boy Advance, Game Boy and Game Boy Color shelves">
</p>

<p align="center">
<img src=".github/resources/screenshots/link.gif" width="96.5%" alt="Two SPs racing in Mario Kart over the emulated link">
</p>

---

# What does it play?

| System                        | Folder in `Games/` | Files                        | Emulator                      |
|-------------------------------|--------------------|------------------------------|-------------------------------|
| Game Boy Advance              | `GBA`              | `.gba`                       | mGBA or gpSP                  |
| Game Boy, Game Boy Color      | `GB`, `GBC`        | `.gb` `.gbc`                 | Gambatte or mGBA              |
| Nintendo Entertainment System | `NES`              | `.nes` `.unf` `.unif`        | FCEUmm or Nestopia            |
| Super Nintendo                | `SNES`             | `.sfc` `.smc`                | Snes9x or Supafaust           |
| Sega Genesis                  | `GENESIS`          | `.md` `.gen` `.smd` `.bin`   | Genesis Plus GX or PicoDrive  |
| Sega Game Gear                | `GG`               | `.gg`                        | Genesis Plus GX or Gearsystem |

The first emulator is the one a game starts with. Press START on the shelf to open the cartridge and move the chip to the other one. Your in-game saves work in both, but save states stay with the emulator that made them.

Games must be unzipped.

## Your own folders

Any other folder you make in `Games/`, or inside a system's folder, gets a shelf of its own with the folder's name. `Games/Pokemon Rom Hacks` or `Games/SNES/Kaizo` both work. cart tells the system from the file.

European (PAL) games for the added systems run faster than they should, because the screen always runs at 60 frames a second. Use the American versions.

## Lock-on

Put Sonic 3 or Sonic 2 on the card next to Sonic & Knuckles, and pressing A on Sonic & Knuckles opens its lid. Pick a cart, push it in, and the combined game starts. Sonic 2 also needs the cart's extra chip, a 256 KB file, as `BIOS/sk2chip.bin`.

## Which cartridge will my game get?

The one it came in. cart reads the region from the file name, such as `(USA)`, `(Japan)` or `(Europe)`, and from the game itself when the name doesn't say.

| System         | American       | Japanese      | European            |
|----------------|----------------|---------------|---------------------|
| NES            | NES            | Famicom       | NES                 |
| Super Nintendo | Super Nintendo | Super Famicom | Super Famicom shape |
| Genesis        | Genesis        | Mega Drive    | Genesis shape       |
| Game Gear      | Game Gear      | Game Gear     | Game Gear           |

**Fetch Art** finds the labels. Game Boy art comes from slot's art server. Labels for the added systems are scans of the real cartridges from [floppy-art](https://github.com/Mikasway/floppy-art), or the box from the [libretro thumbnails](https://github.com/libretro-thumbnails) when there is no scan. They are found by the game's checksum and then by its file name.

## Extras

Settings → Extras has the things that are only there for fun.

| Row            | Starts | What it does                                                                                                       |
|----------------|--------|--------------------------------------------------------------------------------------------------------------------|
| Bootleg Carts  | On     | ROM hacks look like bootlegs. Super Mario World hacks get masking tape, with a count of your deaths.               |
| Gold Stickers  | On     | Hold B on a cart to mark the game beaten. Hold it again to peel the sticker off.                                   |
| Wear & Tear    | Off    | Carts fade and scuff the more you play them.                                                                       |
| Blow on Carts  | Off    | Now and then an NES cart won't start until you blow on it.                                                         |

The [shelf guide](site/docs/guide/shelf.md#extras) has the details.

---

# Supported Devices

| Device                |
|-----------------------|
| Anbernic RG SP        |
| Anbernic RG 34XX      |
| Anbernic RG 34XXSP    |

---

# How do I install it?

1. Download the zip from the [latest release](https://github.com/imdarienc/cart./releases/latest).
2. Follow the [installing guide](site/docs/installing.md) with that zip.

After that, Tools → Check for Updates on the device installs new versions over Wi-Fi.

To publish a version, give it a section in `CHANGELOG.md` and run the [release workflow](https://github.com/imdarienc/cart./actions/workflows/release.yml) with its number. On a computer with Docker, `task dist:device` builds the same zip.

---

# Is this an official slot release?

No. cart is not affiliated with or endorsed by slot. Please don't take problems with cart to slot's Discord or issue tracker.

slot asks forks that add systems to use a different name, so this one is called cart.

---

# Credits

- [slot](https://github.com/slot-cfw/slot) made the frontend.
- [Markus](https://github.com/MarkusMaribu) made slot's skeuomorphic art, which the added cartridges are drawn to match.
- [RetroXR](https://github.com/RetroXR/RetroXR) by Ryan McClelland (GPL-3.0) has the measured cartridge models that the NES, Super Nintendo, Super Famicom and Genesis carts are shaded from, and the notices on the backs of the Nintendo ones.
- [RetroArch's assets](https://github.com/libretro/retroarch-assets) (CC BY 4.0) guided the other carts and supply the console pictures on the web page.
- [ScreenScraper](https://www.screenscraper.fr) and its contributors scanned the cartridge labels that Fetch Art downloads (CC BY-NC-SA 4.0), by way of [floppy-art](https://github.com/Mikasway/floppy-art). They are not part of cart.
- [mGBA](https://mgba.io), [gpSP](https://github.com/libretro/gpsp), [Gambatte](https://github.com/libretro/gambatte-libretro), [FCEUmm](https://github.com/libretro/libretro-fceumm), [Snes9x](https://github.com/libretro/snes9x), [Genesis Plus GX](https://github.com/libretro/Genesis-Plus-GX), [Nestopia](https://github.com/libretro/nestopia), [Supafaust](https://github.com/libretro/supafaust), [PicoDrive](https://github.com/libretro/picodrive) and [Gearsystem](https://github.com/drhelius/Gearsystem) do the hard part.
- [RetroAchievements](https://retroachievements.org) and its members make the achievements, and [rcheevos](https://github.com/RetroAchievements/rcheevos) (MIT) checks them.

## Licences

cart's own code is GPL-3.0, like slot's. The emulators keep their own licences, which are in `licenses/`.

**Snes9x, Genesis Plus GX and PicoDrive may not be sold or used commercially**, so neither may a device or card that has cart on it. The sources of every added core ship on the card, in `System/licenses`.

Game Boy, NES and Super Nintendo are trademarks of Nintendo. Genesis, Mega Drive and Game Gear are trademarks of Sega. cart is not affiliated with either.

---

# AI Disclosure

The systems cart adds, and the art for their cartridges, were made with Claude. For slot's own code, see [slot's disclosure](https://github.com/slot-cfw/slot#ai-disclosure).
