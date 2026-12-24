#!/usr/bin/env python3
"""Write the table that finds cart art for the systems cart. adds, and the list of Famicom games.

    index.py THUMBS DATS crates/slot/src/art/added.tsv.gz
    index.py DATS crates/slot-store/src/famicom.bin

THUMBS holds a bare, blobless clone of each libretro-thumbnails repository named in REPOS (pinned to
the commits in crates/slot/src/art/added.rs), DATS is libretro-database's metadat/no-intro folder.

A line is `platform<TAB>name<TAB>box<TAB>logo<TAB>crcs`. Box and logo are the picture's name in the
repository, `=` for the game's own name and empty for none. Pictures that are symlinks there are
resolved here, because the raw file host serves a symlink as text.
"""
import gzip
import os
import re
import struct
import subprocess
import sys

REPOS = [
    ("NES", "Nintendo_-_Nintendo_Entertainment_System", "Nintendo - Nintendo Entertainment System"),
    ("SNES", "Nintendo_-_Super_Nintendo_Entertainment_System", "Nintendo - Super Nintendo Entertainment System"),
    ("GENESIS", "Sega_-_Mega_Drive_-_Genesis", "Sega - Mega Drive - Genesis"),
    ("GG", "Sega_-_Game_Gear", "Sega - Game Gear"),
]
GAME = re.compile(r'^game \(.*?^\)', re.S | re.M)


def git(repo, *args, data=None):
    return subprocess.run(["git", "-C", repo, *args], input=data, check=True, capture_output=True).stdout


def pictures(repo):
    """{folder: {name: name of the real file}}"""
    files, links = {}, {}
    for line in git(repo, "ls-tree", "-r", "-z", "HEAD", "Named_Boxarts", "Named_Logos").split(b"\0"):
        if not line:
            continue
        meta, path = line.split(b"\t", 1)
        mode, _, oid = meta.decode().split()
        folder, _, name = path.decode().partition("/")
        if not name.endswith(".png") or "/" in name:
            continue
        (links if mode == "120000" else files)[(folder, name[:-4])] = oid
    oids = sorted(set(links.values()))
    git(repo, "-c", "fetch.negotiationAlgorithm=noop", "fetch", "-q", "--no-tags", "--no-write-fetch-head",
        "--filter=blob:none", "--stdin", "origin", data="\n".join(oids).encode())
    out = git(repo, "cat-file", "--batch", data="\n".join(oids).encode())
    text, at = {}, 0
    for oid in oids:
        end = out.index(b"\n", at)
        size = int(out[at:end].split()[2])
        text[oid] = out[end + 1:end + 1 + size].decode()
        at = end + 2 + size
    found = {"Named_Boxarts": {}, "Named_Logos": {}}
    for folder, name in [*files, *links]:
        real, hops = name, 0
        while (folder, real) in links and hops < 5:
            target = text[links[(folder, real)]].strip()
            real, hops = os.path.basename(target)[:-4], hops + 1
        if (folder, real) in files:
            found[folder][name] = real
    return found


def file_name(name):
    """The name a picture has for a game: libretro replaces what a file system refuses."""
    return re.sub(r'[&*/:`<>?\\|"]', "_", name)


def famicom(dats, out):
    """The checksums of the NES games sold only in Japan, which have the Famicom's cartridge."""
    crcs = set()
    for game in GAME.findall(open(os.path.join(dats, REPOS[0][2] + ".dat"), encoding="utf-8").read()):
        name = re.search(r'^\s*name "(.*)"', game, re.M).group(1)
        places = {p.strip() for tag in re.findall(r"\(([^)]*)\)", name) for p in tag.split(",")}
        if places & {"Japan", "Asia", "Korea", "China", "Taiwan"} and not places & {"USA", "World", "Europe"}:
            crcs |= {int(crc, 16) for crc in re.findall(r"\bcrc ([0-9A-Fa-f]{8})\b", game)}
    with open(out, "wb") as f:
        f.write(struct.pack(f"<{len(crcs)}I", *sorted(crcs)))
    print(f"{len(crcs)} Famicom games")


def main(thumbs, dats, out):
    lines = []
    for platform, repo, dat in REPOS:
        found = pictures(os.path.join(thumbs, repo))
        boxes, logos = found["Named_Boxarts"], found["Named_Logos"]
        crcs = {}
        for game in GAME.findall(open(os.path.join(dats, dat + ".dat"), encoding="utf-8").read()):
            name = re.search(r'^\s*name "(.*)"', game, re.M).group(1)
            for crc in re.findall(r"\bcrc ([0-9A-Fa-f]{8})\b", game):
                crcs.setdefault(file_name(name), set()).add(crc.lower())
        named = matched = 0
        for name in sorted({*boxes, *logos}):
            # The bracketed names are hacks and bad dumps, which would only be found by their exact name.
            if "\t" in name or "\n" in name or "[" in name:
                continue
            box, logo = boxes.get(name, ""), logos.get(name, "")
            known = " ".join(sorted(crcs.get(name, ())))
            named += 1
            matched += bool(known)
            lines.append("\t".join([platform, name, "=" if box == name else box, "=" if logo == name else logo, known]))
        print(f"{platform}: {named} games with art, {matched} known by checksum, {len(boxes)} boxes, {len(logos)} logos")
    with open(out, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
        z.write(("\n".join(lines) + "\n").encode())
    print(f"{len(lines)} lines, {os.path.getsize(out)} bytes")


if __name__ == "__main__":
    if len(sys.argv) == 3:
        sys.exit(famicom(*sys.argv[1:]))
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
