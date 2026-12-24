#!/bin/sh
# Builds the cores Cart adds to Slot: fceumm (NES), snes9x (SNES) and genesis_plus_gx (Genesis and
# Game Gear). Patches come from the folder here with the core's name.
set -eu

here="$(cd "$(dirname "$0")" && pwd)"

device_cflags="-mcpu=cortex-a53"

usage() {
	echo "usage: $0 source CORE COMMIT | top CORE COMMIT | stamp CORE COMMIT | build CORE COMMIT TARBALL WORKDIR OUT" >&2
	exit 2
}

pick() {
	case "$1" in
	fceumm) repo=libretro-fceumm make_in=. makefile=Makefile.libretro ;;
	snes9x) repo=snes9x make_in=libretro makefile=Makefile ;;
	genesis_plus_gx) repo=Genesis-Plus-GX make_in=. makefile=Makefile.libretro ;;
	*) usage ;;
	esac
}

sha256() {
	if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi |
		cut -d' ' -f1
}

source_url() {
	echo "https://github.com/libretro/$repo/archive/$1.tar.gz"
}

stamp() {
	echo "commit=$2"
	echo "source=$(source_url "$2")"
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
	cp "$src/$make_in/${core}_libretro.so" "$out"
	stamp "$core" "$commit" >"$out.meta"
}

[ $# -ge 3 ] && [ -n "$3" ] || usage
pick "$2"
case "$1" in
source) source_url "$3" ;;
top) echo "$repo-$3/$make_in/$makefile" | sed 's|/\./|/|' ;;
stamp) stamp "$2" "$3" ;;
build)
	[ $# -eq 6 ] && [ -n "$4" ] && [ -n "$5" ] && [ -n "$6" ] || usage
	build "$2" "$3" "$4" "$5" "$6"
	;;
*) usage ;;
esac
