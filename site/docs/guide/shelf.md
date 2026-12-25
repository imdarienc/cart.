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
