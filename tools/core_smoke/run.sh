#!/bin/sh
# Plays one free game in each core Cart adds, passes a save between each system's two, and looks for the memory the death tally reads, from the folder SYSTEM: run.sh SYSTEM
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
system="$(cd "$1" && pwd)"
games="$(mktemp -d)"
trap 'rm -rf "$games"' EXIT

homebrew() {
	curl -fsSL -o "$games/$3" "https://raw.githubusercontent.com/retrobrews/$1/$2/$3"
}
homebrew nes-games d20061bf9917e8bb8b947d4dba8c59372f5762a0 assimilate.nes
homebrew snes-games 2329cb432b4cad13aa6a9d2ad0699c771780b378 jetpilotrising.sfc
homebrew md-games 69799854cb357a252ff5eda173381feb5e81aac5 crazydriver.bin
python3 "$here/gg_rom.py" "$games/colours.gg"

play() {
	python3 "$here/play.py" "$system/$1_libretro.so" "$games/$2"
}
play fceumm assimilate.nes
play nestopia assimilate.nes
play snes9x jetpilotrising.sfc
play supafaust jetpilotrising.sfc
play genesis_plus_gx crazydriver.bin
play picodrive crazydriver.bin
play genesis_plus_gx colours.gg
play gearsystem colours.gg
python3 "$here/battery.py" "$system"
python3 "$here/deaths.py" "$system"
