# Playing Games

## Inserting a cart

Tap <kbd>A</kbd> on a cart to insert it. If you've played it before, you pick up right where you left off.

Hold <kbd>A</kbd> to start the game fresh. The game will launch without autoloading your save state.

## Locking on to Sonic & Knuckles

If Sonic 2 or Sonic 3 is on the card too, tap <kbd>A</kbd> on Sonic & Knuckles and its lid opens. <kbd>Left</kbd> and <kbd>Right</kbd> change the cart above it, or take it away to play Sonic & Knuckles by itself. <kbd>A</kbd> pushes the two together and starts the combined game. <kbd>B</kbd> backs out.

- cart joins your own Sonic & Knuckles and Sonic 3 files. The in-game save is Sonic 3's, as on the real carts.
- Sonic 2 also needs `sk2chip.bin` in `BIOS/`. That is the 256 KB chip inside the real Sonic & Knuckles cart that only wakes up for Sonic 2, and dumps of the cart leave it out. A dump of the whole 3.25 MB "Sonic 2 & Knuckles" in `Games/GENESIS` works instead.
- The pair has save states of its own.

## Ejecting

Hold <kbd>MENU</kbd> to eject the cart and go back to the shelf. 

cart creates a save state on the way out.

## The in-game menu

Tap <kbd>MENU</kbd> while playing. The game pauses behind it.

| Row | Does |
| --- | --- |
| Resume | Back to the game |
| Undo Save, Undo Load, Undo Reset | Shown for 30 seconds after you save, load or reset |
| States | Opens the [save state switcher](save-states.md). Hidden when the game has no states |
| Screenshots | Opens the [screenshot gallery](screenshots-and-guides.md#screenshots). Hidden when the game has none |
| Guide | Opens the game's [guide](screenshots-and-guides.md#game-guides), if it has one |
| Exit Game | Ejects the cart. Hidden when the card holds only one game |

States, Screenshots and Guide are hidden while you're [linked](linking.md).

## Picking an emulator

GBA games can use [mGBA](https://mgba.io) or [gpSP](https://github.com/libretro/gpsp). Game Boy and Game Boy Color games can use [Gambatte](https://github.com/libretro/gambatte-libretro) or mGBA. Gambatte is the default on new cards.

The added systems have two each. The first is the default:

| System | Left socket | Right socket |
| --- | --- | --- |
| NES | FCEUmm | Nestopia |
| Super Nintendo | Snes9x | Supafaust |
| Genesis | Genesis Plus GX | PicoDrive |
| Game Gear | Genesis Plus GX | Gearsystem |

On the shelf, press <kbd>START</kbd> on a cart. It opens to show the circuit board with a chip in one of two sockets. <kbd>Left</kbd> and <kbd>Right</kbd> move the chip. For GBA games mGBA is on the left and gpSP on the right. For GB and GBC games mGBA is on the left and Gambatte on the right. <kbd>A</kbd> saves your choice, <kbd>B</kbd> backs out.

cart remembers the choice per game.

Which should you use?

- mGBA is more accurate but at the expense of using more resources.
- gpSP is faster but less accurate. It's also the one that does the wireless adapter for Pokémon trading. See [Linking Up](linking.md).
- For the added systems, stay with the default and try the other one if a game misbehaves.
- gambatte is extremely popular and accurate for GB/C. Link play is currently not supported in gambatte.

!!! warning "Save states belong to a core"

    If you switch cores, you won't be able to use your existing save states. They will be avaliable when you switch back. 
    
    Your battery save is shared, so in-game saves carry over.

## Rumble

Games with a rumble pak rumble.

Pokémon Pinball: Ruby & Sapphire still needs rumble turned on in the game's own options.

## Solar sensor

On OG hardware, the Boktai games have a light sensor built into the cart. 

mGBA emulates this hardware. By default, cart sets the value based on the clock. The sun comes up at 6 AM, is strongest at noon and is gone by 6 PM.

To manually pick the sun level yourself, bind Sunlight Up and Sunlight Down in [Shortcuts](controls.md). Your manual adjustment will only persist for that session.

!!! important "gpSP does not have solar sensor support"

    Be sure to run the Boktai games with the mGBA core.

## BIOS

cart doesn't need any BIOS files. If you have your own, drop them into `BIOS/` and you'll get the real boot animation
when a game starts.

- `gba_bios.bin`
- `gbc_bios.bin`
- `gb_bios.bin`

If you link with mGBA, both devices need the same BIOS setup. See [Linking Up](linking.md).
