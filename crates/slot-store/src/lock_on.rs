//! Sonic & Knuckles is a cartridge with a slot in its top. With Sonic 2 or Sonic 3 in it the two are
//! one bigger game: Sonic & Knuckles is the first 2 MB of what the console sees and the cart on top
//! is what follows. The files are put together the same way.

use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{Cart, Platform};

const BASE_BYTES: usize = 2 << 20;
const COPIER_HEADER: usize = 512;
const BLOCK: usize = 16 * 1024;

/// The third ROM in the Sonic & Knuckles cart, which only shows itself to Sonic 2. Dumps of the cart
/// leave it out. The name is the one RetroArch looks for.
pub const CHIP_FILE: &str = "BIOS/sk2chip.bin";
const CHIP_BYTES: usize = 256 * 1024;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Top {
    Sonic2,
    Sonic3,
}

impl Top {
    fn bytes(self) -> usize {
        match self {
            Top::Sonic2 => 1 << 20,
            Top::Sonic3 => 2 << 20,
        }
    }
}

/// A game that can go on top of Sonic & Knuckles.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LockOn {
    pub top: Top,
    pub cart: Cart,
    /// The file with the third ROM and where in it that starts, if this game needs it and has it.
    pub chip: Option<(PathBuf, u64)>,
}

impl LockOn {
    pub fn playable(&self) -> bool {
        self.top == Top::Sonic3 || self.chip.is_some()
    }

    /// The name the pair's save states go by. They are not states of either game alone.
    pub fn states_stem(&self, base: &str) -> String {
        format!("{base} + {}", self.cart.stem)
    }

    /// The name the pair's save goes by. The save chip is in Sonic 3's cart, so that is whose it is.
    pub fn save_stem<'a>(&'a self, base: &'a str) -> &'a str {
        match self.top {
            Top::Sonic2 => base,
            Top::Sonic3 => &self.cart.stem,
        }
    }

    /// The whole game, as the console sees it.
    pub fn join(&self, base: &Path) -> std::io::Result<Vec<u8>> {
        let missing = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, what);
        let sized = |path: &Path, bytes: usize| {
            read_rom(path)?
                .filter(|rom| rom.len() == bytes)
                .ok_or_else(|| missing("not the game it was"))
        };
        let mut rom = sized(base, BASE_BYTES)?;
        rom.extend(sized(&self.cart.rom, self.top.bytes())?);
        if self.top == Top::Sonic2 {
            let (path, at) = self.chip.as_ref().ok_or_else(|| missing("no third ROM"))?;
            rom.extend(read_chip(path, *at)?);
        }
        Ok(rom)
    }
}

/// Whether a cart is Sonic & Knuckles by itself. The file name rules nearly every game out before
/// its file is opened.
pub fn takes_lock_on(cart: &Cart) -> bool {
    named(cart, "knuckles")
        && title_of(&cart.rom, BASE_BYTES).as_deref() == Some("SONIC & KNUCKLES")
}

/// The games of a library that go on top of Sonic & Knuckles, Sonic 3 first.
pub fn lock_ons<'a>(root: &Path, carts: impl Iterator<Item = &'a Cart> + Clone) -> Vec<LockOn> {
    let top_of = |cart: &Cart| {
        [
            (Top::Sonic3, "SONIC THE HEDGEHOG 3"),
            (Top::Sonic2, "SONIC THE HEDGEHOG 2"),
        ]
        .into_iter()
        .find(|(top, name)| title_of(&cart.rom, top.bytes()).as_deref() == Some(name))
        .map(|(top, _)| top)
    };
    let mut found: Vec<LockOn> = carts
        .clone()
        .filter(|c| named(c, "sonic"))
        .filter_map(|cart| {
            Some(LockOn {
                top: top_of(cart)?,
                cart: cart.clone(),
                chip: None,
            })
        })
        .collect();
    found.sort_by_key(|l| l.top != Top::Sonic3);
    if found.iter().any(|l| l.top == Top::Sonic2) {
        let chip = find_chip(root, carts);
        for lock in found.iter_mut().filter(|l| l.top == Top::Sonic2) {
            lock.chip.clone_from(&chip);
        }
    }
    found
}

fn named(cart: &Cart, word: &str) -> bool {
    cart.platform == Platform::Genesis && cart.stem.to_lowercase().contains(word)
}

/// The third ROM, from its own file or from the end of a dump of Sonic 2 & Knuckles.
fn find_chip<'a>(root: &Path, carts: impl Iterator<Item = &'a Cart>) -> Option<(PathBuf, u64)> {
    let joined = BASE_BYTES + Top::Sonic2.bytes();
    let own = root.join(CHIP_FILE);
    std::iter::once((own, 0))
        .chain(
            carts
                .filter(|c| named(c, "knuckles"))
                .filter(|c| {
                    let whole = title_of(&c.rom, joined + CHIP_BYTES);
                    whole.as_deref() == Some("SONIC & KNUCKLES")
                })
                .map(|c| (c.rom.clone(), joined as u64)),
        )
        .find(|(path, at)| size_of(path) == Some(*at + CHIP_BYTES as u64))
}

fn read_chip(path: &Path, at: u64) -> std::io::Result<Vec<u8>> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(at))?;
    let mut chip = vec![0; CHIP_BYTES];
    file.read_exact(&mut chip)?;
    Ok(chip)
}

fn size_of(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// The name a Genesis game of this many bytes gives itself abroad, with single spaces.
fn title_of(rom: &Path, bytes: usize) -> Option<String> {
    let size = size_of(rom)?;
    if size != bytes as u64 && size != (bytes + COPIER_HEADER) as u64 {
        return None;
    }
    let mut head = Vec::new();
    std::fs::File::open(rom)
        .ok()?
        .take((COPIER_HEADER + BLOCK) as u64)
        .read_to_end(&mut head)
        .ok()?;
    let head = plain(head)?;
    let name = String::from_utf8_lossy(head.get(0x150..0x180)?).to_uppercase();
    Some(name.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn read_rom(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    Ok(plain(std::fs::read(path)?))
}

/// A Genesis game in the order the console reads it. Copiers kept each 16 KB as its odd bytes and
/// then its even ones, behind a header of their own.
fn plain(rom: Vec<u8>) -> Option<Vec<u8>> {
    let sega = |rom: &[u8]| rom.get(0x100..0x104) == Some(b"SEGA");
    if sega(&rom) {
        return Some(rom);
    }
    let mut out = Vec::with_capacity(rom.len());
    for block in rom.get(COPIER_HEADER..)?.chunks_exact(BLOCK) {
        let (odd, even) = block.split_at(BLOCK / 2);
        out.extend(even.iter().zip(odd).flat_map(|(e, o)| [*e, *o]));
    }
    sega(&out).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(name: &str, bytes: usize, fill: u8) -> Vec<u8> {
        let mut rom = vec![fill; bytes];
        rom[0x100..0x104].copy_from_slice(b"SEGA");
        rom[0x150..0x180].copy_from_slice(format!("{name:<48}").as_bytes());
        rom
    }

    fn copier(rom: &[u8]) -> Vec<u8> {
        let mut smd = vec![0u8; COPIER_HEADER];
        for block in rom.chunks(BLOCK) {
            smd.extend(block.iter().skip(1).step_by(2));
            smd.extend(block.iter().step_by(2));
        }
        smd
    }

    fn card(files: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, Vec<Cart>) {
        let d = tempfile::tempdir().unwrap();
        for sub in ["BIOS", "Games/GENESIS"] {
            std::fs::create_dir_all(d.path().join(sub)).unwrap();
        }
        for (name, bytes) in files {
            std::fs::write(d.path().join(name), bytes).unwrap();
        }
        let carts = crate::scan(d.path()).unwrap();
        (d, carts)
    }

    const SK: &str = "Games/GENESIS/Sonic & Knuckles (World).md";
    const S2: &str = "Games/GENESIS/Sonic The Hedgehog 2 (World).md";
    const S3: &str = "Games/GENESIS/Sonic The Hedgehog 3 (USA).md";

    fn sk() -> Vec<u8> {
        rom("SONIC & KNUCKLES", BASE_BYTES, 1)
    }

    fn s2() -> Vec<u8> {
        rom("SONIC THE             HEDGEHOG 2", 1 << 20, 2)
    }

    fn s3() -> Vec<u8> {
        rom("SONIC THE HEDGEHOG 3", 2 << 20, 3)
    }

    #[test]
    fn the_games_that_fit_are_told_by_their_headers_and_sizes() {
        let whole = [sk(), s3()].concat();
        let (d, carts) = card(&[
            (SK, sk()),
            (S2, s2()),
            (S3, s3()),
            ("Games/GENESIS/Sonic 3 & Knuckles (World).md", whole),
            (
                "Games/GENESIS/Sonic The Hedgehog (World).md",
                rom("SONIC THE HEDGEHOG", 1 << 19, 4),
            ),
        ]);
        let bases: Vec<_> = carts.iter().filter(|c| takes_lock_on(c)).collect();
        assert_eq!(bases.len(), 1);
        assert_eq!(bases[0].stem, "Sonic & Knuckles (World)");
        let tops: Vec<Top> = lock_ons(d.path(), carts.iter())
            .iter()
            .map(|l| l.top)
            .collect();
        assert_eq!(tops, [Top::Sonic3, Top::Sonic2]);
    }

    #[test]
    fn sonic_3_follows_sonic_and_knuckles_whatever_order_the_files_are_in() {
        let (d, carts) = card(&[(SK, copier(&sk())), (S3, copier(&s3()))]);
        let base = carts.iter().find(|c| takes_lock_on(c)).unwrap();
        let lock = &lock_ons(d.path(), carts.iter())[0];
        assert!(lock.playable());
        assert!(lock.join(&base.rom).unwrap() == [sk(), s3()].concat());
        assert_eq!(lock.save_stem(&base.stem), "Sonic The Hedgehog 3 (USA)");
    }

    #[test]
    fn sonic_2_needs_the_third_rom() {
        let (d, carts) = card(&[(SK, sk()), (S2, s2())]);
        let lock = &lock_ons(d.path(), carts.iter())[0];
        assert!(!lock.playable());
        assert!(lock.join(&carts[0].rom).is_err());

        std::fs::write(d.path().join(CHIP_FILE), vec![5; CHIP_BYTES]).unwrap();
        let lock = &lock_ons(d.path(), carts.iter())[0];
        let base = carts.iter().find(|c| takes_lock_on(c)).unwrap();
        assert!(lock.join(&base.rom).unwrap() == [sk(), s2(), vec![5; CHIP_BYTES]].concat());
        assert_eq!(lock.save_stem(&base.stem), base.stem);
    }

    #[test]
    fn the_third_rom_is_found_at_the_end_of_a_whole_dump() {
        let whole = [sk(), s2(), vec![6; CHIP_BYTES]].concat();
        let (d, carts) = card(&[
            (SK, sk()),
            (S2, s2()),
            ("Games/GENESIS/Sonic 2 & Knuckles (World).md", whole.clone()),
        ]);
        let base = carts.iter().find(|c| takes_lock_on(c)).unwrap();
        let locks = lock_ons(d.path(), carts.iter());
        assert_eq!(locks.len(), 1);
        assert!(locks[0].join(&base.rom).unwrap() == whole);
    }
}
