# Labels

Add a .png to GBA, GBAV, GB, GBC, NES, SNES, GENESIS or GG, named after the ROM.
Labels are the same on every device.

  Games/GBA/Metroid Fusion.gba  ->  Labels/GBA/Metroid Fusion.png

  Cart              Shape    Size
  GBA               1.94:1   1280 x 661
  Game Boy          1.13:1   1024 x 901
  Game Boy Color    1.12:1   1024 x 901
  NES               0.62:1   552 x 896
  Famicom           2.10:1   1116 x 532
  Super Nintendo    2.25:1   800 x 356
  Super Famicom     2.91:1   1024 x 352
  Genesis           1.24:1   936 x 756
  Mega Drive        1.45:1   1036 x 716
  Game Gear         1.48:1   984 x 664

The added systems get the cart of the game's own region. A game named with
(USA), (Japan) or (Europe) uses that. Otherwise the ROM itself decides.

Other sizes are scaled to fill the label and cropped from the centre.
Cart Studio makes these: https://studio.slot-cfw.fyi


# Shells

cart_shell.txt sets a cart's shell, one line per game:

  Metroid Fusion = auto 6a3fa0 solid

  Outline   auto, notched or rounded
  Colour    hex RGB
  Finish    solid, clear or glitter
