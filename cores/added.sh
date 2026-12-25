#!/bin/sh
# Builds the cores Cart adds to Slot. The first one each system has: fceumm (NES), snes9x (SNES) and
# genesis_plus_gx (Genesis and Game Gear). The other one: nestopia (NES), supafaust (SNES),
# picodrive (Genesis) and gearsystem (Game Gear). Patches come from the folder here with the core's name.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"

device_cflags="-mcpu=cortex-a53"

usage() {
	echo "usage: $0 fetch CORE COMMIT OUT | top CORE COMMIT | stamp CORE COMMIT | build CORE COMMIT TARBALL WORKDIR OUT" >&2
	exit 2
}

pick() {
	owner=libretro so="$1"
	case "$1" in
	fceumm) repo=libretro-fceumm make_in=. makefile=Makefile.libretro ;;
	snes9x) repo=snes9x make_in=libretro makefile=Makefile ;;
	genesis_plus_gx) repo=Genesis-Plus-GX make_in=. makefile=Makefile.libretro ;;
	nestopia) repo=nestopia make_in=libretro makefile=Makefile ;;
	supafaust) repo=supafaust make_in=. makefile=Makefile so=mednafen_supafaust ;;
	picodrive) repo=picodrive make_in=. makefile=Makefile.libretro ;;
	gearsystem) owner=drhelius repo=Gearsystem make_in=platforms/libretro makefile=Makefile ;;
	*) usage ;;
	esac
}

# The other repositories a core keeps inside its own, which GitHub leaves out of its archives, at the
# commits its own commit names: where each goes, whose it is, and the commit.
parts() {
	case "$1" in
	picodrive)
		cat <<-EOF
			cpu/cyclone irixxxx/cyclone68000 3ac7cf1bdeecb60e2414980e8dc72ff092f69769
			pico/cd/libchdr irixxxx/libchdr e62ac5995b1c7ef65ece35293914843b8ee57d49
			pico/sound/emu2413 digital-sound-antiques/emu2413 a2dfc20ff507e4fd075cd325620bcea655e2c1f7
			platform/common/dr_libs mackron/dr_libs dd762b861ecadf5ddd5fb03e9ca1db6707b54fbb
			platform/libpicofe irixxxx/libpicofe 9ed5822606dd7ff20a782a882e8fd611cb53ba88
		EOF
		;;
	esac
}

sha256() {
	if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi |
		cut -d' ' -f1
}

source_url() {
	echo "https://github.com/$owner/$repo/archive/$1.tar.gz"
}

# Gets a core's whole source as one archive, with the repositories inside it in their places.
fetch() {
	if [ -z "$(parts "$1")" ]; then
		curl -fsSL -o "$3" "$(source_url "$2")"
		return
	fi
	all="$(mktemp -d)"
	curl -fsSL "$(source_url "$2")" | tar -xz -C "$all"
	parts "$1" | while read -r into from at; do
		mkdir -p "$all/$repo-$2/$into"
		curl -fsSL "https://github.com/$from/archive/$at.tar.gz" |
			tar -xz -C "$all/$repo-$2/$into" --strip-components=1
	done
	tar -czf "$3" -C "$all" "$repo-$2"
	rm -rf "$all"
}

stamp() {
	echo "commit=$2"
	echo "source=$(source_url "$2")"
	parts "$1" | while read -r into from at; do echo "part=$into $from $at"; done
	echo "recipe=make -C $make_in -f $makefile platform=unix"
	echo "device_cflags=$device_cflags"
	for p in "$here/$1"/*.patch; do
		[ -f "$p" ] || continue
		echo "patch=$(basename "$p") sha256:$(sha256 "$p")"
	done
}

build() {
	core="$1" commit="$2" tarball="$3" work="$4" out="$5"
	src="$work/$repo-$commit"

	rm -rf "$work"
	mkdir -p "$work"
	tar -xzf "$tarball" -C "$work"
	if [ ! -f "$src/$make_in/$makefile" ]; then
		echo "$tarball does not hold $repo-$commit/$make_in/$makefile" >&2
		exit 1
	fi
	for p in "$here/$core"/*.patch; do
		[ -f "$p" ] || continue
		patch -p1 --batch --forward -d "$src" <"$p"
	done

	cflags=""
	if [ "$(uname -s)-$(uname -m)" = "Linux-aarch64" ]; then
		cflags="$device_cflags"
	fi
	CFLAGS="$cflags" CXXFLAGS="$cflags" make -C "$src/$make_in" -f "$makefile" platform=unix \
		GIT_VERSION=" $(printf %s "$commit" | cut -c1-7)" \
		-j"$(getconf _NPROCESSORS_ONLN)" >"$work/build.log" 2>&1 || {
		tail -40 "$work/build.log" >&2
		exit 1
	}

	mkdir -p "$(dirname "$out")"
	cp "$src/$make_in/${so}_libretro.so" "$out"
	stamp "$core" "$commit" >"$out.meta"
}

[ $# -ge 3 ] && [ -n "$3" ] || usage
pick "$2"
case "$1" in
fetch) fetch "$2" "$3" "$4" ;;
top) echo "$repo-$3/$make_in/$makefile" | sed 's|/\./|/|' ;;
stamp) stamp "$2" "$3" ;;
build)
	[ $# -eq 6 ] && [ -n "$4" ] && [ -n "$5" ] && [ -n "$6" ] || usage
	build "$2" "$3" "$4" "$5" "$6"
	;;
*) usage ;;
esac
