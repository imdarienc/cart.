# The Shelf

## Getting around

| Button | Does |
| --- | --- |
| <kbd>Left</kbd> / <kbd>Right</kbd> | Move along the shelf |
| <kbd>Up</kbd> / <kbd>Down</kbd> | Jump to the previous or next letter |
| <kbd>L1</kbd> / <kbd>R1</kbd> | Switch shelves |
| <kbd>Y</kbd> | Favorite / unfavorite the cart you're on |
| <kbd>X</kbd> | Take the cart you're on off Recents |
| <kbd>A</kbd> | Insert the cart |
| <kbd>Hold B</kbd> | Mark the game beaten with a gold sticker, or peel it off |
| <kbd>Hold A</kbd> | Insert the cart and don't auto load the save state |
| <kbd>B</kbd> | Turn the cart over to see its [achievements](achievements.md) |
| <kbd>START</kbd> | Choose the emulator |
| <kbd>SELECT</kbd> | Open [Cart Studio](customizing.md#cart-studio-on-the-device) for the cart you're on |
| <kbd>MENU</kbd> | Open settings |

## The shelves

There's one shelf per system, along with two special shelves, in this order:

1. Recents, if enabled in settings
2. Favorites, once you've hearted something
3. Game Boy Advance
4. Game Boy Color
5. Game Boy
6. Super Nintendo
7. NES
8. Genesis
9. Game Gear
10. Your own folders, by name

cart does not show empty shelves. If you only have GBA games, you only get the GBA shelf.

### Your own folders

Make a folder in `Games/`, or inside a system's folder, and its games get a shelf with the folder's name. For example:

```
Games/Pokemon Rom Hacks/Unbound.gba
Games/SNES/Kaizo/Grand Poo World.sfc
```

cart tells the system from the file, so one folder can hold games of several systems. Folders with the same name share a shelf, and folders deeper inside join the top one. These games are not repeated on the system's shelf. To give the shelf its own wallpaper, name the picture after the folder.

Game Boy Advance Video carts can be optionally placed in `Games/GBAV`. Their shelf sits behind the Game Boy Advance shelf and can be accessed by pressing <kbd>L2</kbd> / <kbd>R2</kbd> while on the GBA shelf.

cart remembers which shelf and cart you were on when it gets powered off and will return there on the next boot. If you powered down while still in game it will resume that game on the next boot.

## Game titles

The name of the game in front of you shows at the bottom while you move along the shelf. Turn it off in Settings → General → Game Titles. Jumping by letter then shows only the letter.

## Favorites and Recents

Favorites gathers every hearted cart from all your shelves. Recents holds the last 10 games you played, and is off until you turn it on in Settings → General.

## Extras

Settings → Extras has four rows. Bootleg Carts and Gold Stickers are on to begin with, the other two are off.

### Bootleg Carts

ROM hacks look like the bootlegs they are. cart takes a game for a hack when:

- it is a Pokémon game under a name none of them were sold under, such as `Pokemon Unbound`
- it is a Super Mario World game that has been made bigger, which every level editor does
- a folder it is in, or the brackets in its file name, say `Hack`, `ROM Hacks` or `Kaizo`, such as `Games/SNES/Kaizo`

Super Mario World hacks are a real cart with the name on masking tape, stuck over any label the cart has. Other hacks come in a plastic the game never had, and keep their label. A shell color you pick in Cart Studio wins over the bootleg one.

### Death tally

Super Mario World hacks also count your deaths, on a second strip of tape. The new number shows when you take the cart out.

- A death you rewind still counts. Loading a save state doesn't add one or take one away.
- Hacks that use the SA-1 chip, and the few that replace the game's own death routine, can't be counted. They show no tally.

### Gold Stickers

Hold <kbd>B</kbd> on a cart to put a gold sticker on it when you've beaten the game. Hold <kbd>B</kbd> again to peel it off. With the row off, the stickers are hidden and not lost.

### Wear & Tear

Carts fade, scuff and scratch the more you play them, in five steps from half an hour to 40 hours. Play time is counted even while the row is off.

### Blow on Carts

About one time in five, an NES cart won't start and shows a garbled screen. Press any button to pull it out, then <kbd>A</kbd> three times to blow on it. <kbd>B</kbd> puts it back on the shelf. The game hasn't been started at that point, so your saves are never touched.

Beaten games, play time and deaths are kept in `Config/plays.txt`.
