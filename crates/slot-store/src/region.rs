//! Where a game for one of the added systems was sold, which decides the shape of its cartridge.

use std::io::Read;
use std::path::Path;

use crate::{label_tags, Platform};

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Region {
    #[default]
    America,
    Japan,
    Europe,
}

/// The checksums of the NES games sold only in Japan, sorted, as little endian words. An NES file
/// does not say where it is from. Written by `tools/added_art/index.py`.
const FAMICOM: &[u8] = include_bytes!("famicom.bin");

const COPIER_HEADER: usize = 512;

/// The region of a game: what its file's name says, then what the game itself says. A game sold in
/// America as well as elsewhere counts as American.
pub fn region(platform: Platform, stem: &str, rom: &Path) -> Region {
    if !platform.regional() {
        return Region::America;
    }
    from_name(stem).unwrap_or_else(|| crate::header_index::rom_region(platform, rom))
}

const AMERICA: &[&str] = &["usa", "u", "us", "world", "w", "canada", "brazil", "ntsc-u"];
const JAPAN: &[&str] = &[
    "japan", "j", "jp", "korea", "k", "asia", "china", "taiwan", "ntsc-j",
];
const EUROPE: &[&str] = &[
    "europe",
    "e",
    "eu",
    "pal",
    "australia",
    "a",
    "france",
    "f",
    "germany",
    "g",
    "spain",
    "s",
    "italy",
    "i",
    "uk",
    "united kingdom",
    "netherlands",
    "sweden",
    "scandinavia",
    "denmark",
    "norway",
    "finland",
    "portugal",
    "greece",
    "russia",
];

/// `(USA, Europe)`, `(J)`, `(JU)` and the like.
fn from_name(stem: &str) -> Option<Region> {
    let tags = label_tags(stem);
    let words: Vec<String> = tags
        .iter()
        .flat_map(|t| t.split(','))
        .map(|w| w.trim().to_lowercase())
        .collect();
    let any = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let joined = |c: char| {
        words.iter().any(|w| {
            matches!(w.len(), 2 | 3) && w.chars().all(|c| "jue".contains(c)) && w.contains(c)
        })
    };
    match () {
        _ if any(AMERICA) => Some(Region::America),
        _ if any(JAPAN) => Some(Region::Japan),
        _ if any(EUROPE) => Some(Region::Europe),
        _ if joined('u') => Some(Region::America),
        _ if joined('j') => Some(Region::Japan),
        _ => None,
    }
}

pub(crate) fn from_rom(platform: Platform, rom: &Path) -> Option<Region> {
    match platform {
        Platform::Nes => famicom(rom),
        Platform::Snes => super_nes(rom),
        Platform::Genesis => genesis(rom),
        _ => None,
    }
}

fn famicom(rom: &Path) -> Option<Region> {
    let crc = crc32fast::hash(&std::fs::read(rom).ok()?).to_le_bytes();
    let (words, _) = FAMICOM.as_chunks::<4>();
    let found = words.binary_search_by_key(&u32::from_le_bytes(crc), |w| u32::from_le_bytes(*w));
    found.is_ok().then_some(Region::Japan)
}

/// The game's own header names the country, at the end of its first bank.
fn super_nes(rom: &Path) -> Option<Region> {
    let mut head = Vec::new();
    let file = std::fs::File::open(rom).ok()?;
    let copied = file.metadata().ok()?.len() % 1024 == COPIER_HEADER as u64;
    file.take(0x1_0400).read_to_end(&mut head).ok()?;
    let head = head.get(if copied { COPIER_HEADER } else { 0 }..)?;
    let word = |at: usize| Some(u16::from_le_bytes([*head.get(at)?, *head.get(at + 1)?]));
    // The checksum and its complement tell which of the two places holds the header.
    let at = [0x7fc0, 0xffc0].into_iter().find(|at| {
        let pair = word(at + 0x1c).zip(word(at + 0x1e));
        pair.is_some_and(|(not, sum)| not ^ sum == 0xffff)
    })?;
    match head[at + 0x19] {
        0 | 13 => Some(Region::Japan),
        1 | 15 | 16 => Some(Region::America),
        2..=12 | 17 => Some(Region::Europe),
        _ => None,
    }
}

/// `JUE` in any mix, or on later games one hexadecimal digit with a bit for each.
fn genesis(rom: &Path) -> Option<Region> {
    let mut head = vec![0; COPIER_HEADER + 16 * 1024];
    std::fs::File::open(rom).ok()?.read_exact(&mut head).ok()?;
    let interleaved = &head[0x100..0x104] != b"SEGA";
    let byte = |at: usize| match interleaved {
        true => head[COPIER_HEADER + at / 2 + if at.is_multiple_of(2) { 8 * 1024 } else { 0 }],
        false => head[at],
    };
    if (0x100..0x104).map(byte).collect::<Vec<u8>>() != b"SEGA" {
        return None;
    }
    let field: Vec<u8> = (0x1f0..0x1f3).map(byte).collect();
    let lone = field[1..].iter().all(|b| matches!(b, b' ' | 0));
    let bits = match field[0] {
        d if lone && d != b'E' && d.is_ascii_hexdigit() => (d as char).to_digit(16)?,
        _ => {
            let has = |c: u8, bit: u32| if field.contains(&c) { bit } else { 0 };
            has(b'J', 1) | has(b'U', 4) | has(b'E', 8)
        }
    };
    match bits {
        b if b & 4 != 0 => Some(Region::America),
        b if b & 8 != 0 => Some(Region::Europe),
        b if b & 3 != 0 => Some(Region::Japan),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_says_where_a_game_is_from() {
        for (stem, want) in [
            ("Super Mario World (USA)", Some(Region::America)),
            ("Sonic The Hedgehog (USA, Europe)", Some(Region::America)),
            ("Tetris (World) (Rev 1)", Some(Region::America)),
            ("Contra (U) [!]", Some(Region::America)),
            ("Gradius III (JU)", Some(Region::America)),
            ("Gimmick! (Japan)", Some(Region::Japan)),
            ("Rockman 2 (J) [!]", Some(Region::Japan)),
            ("Terranigma (Europe) (En,Fr)", Some(Region::Europe)),
            ("Lylat Wars (Europe, Australia)", Some(Region::Europe)),
            ("Zelda (G)", Some(Region::Europe)),
            ("Super Metroid", None),
            ("Super Metroid (Rev 1)", None),
        ] {
            assert_eq!(from_name(stem), want, "{stem}");
        }
    }

    #[test]
    fn a_super_nintendo_game_says_where_it_is_from() {
        let d = tempfile::tempdir().unwrap();
        for (country, at, copier, want) in [
            (0u8, 0x7fc0, 0, Some(Region::Japan)),
            (1, 0xffc0, 0, Some(Region::America)),
            (2, 0x7fc0, 512, Some(Region::Europe)),
            (9, 0xffc0, 512, Some(Region::Europe)),
        ] {
            let mut rom = vec![0u8; copier + 0x2_0000];
            rom[copier + at + 0x19] = country;
            rom[copier + at + 0x1c..copier + at + 0x20].copy_from_slice(&[0x34, 0x12, 0xcb, 0xed]);
            let path = d.path().join("game.sfc");
            std::fs::write(&path, rom).unwrap();
            assert_eq!(super_nes(&path), want, "{country} {at:x} {copier}");
        }
        std::fs::write(d.path().join("short.sfc"), b"nothing").unwrap();
        assert_eq!(super_nes(&d.path().join("short.sfc")), None);
    }

    #[test]
    fn a_genesis_game_says_where_it_is_from() {
        let d = tempfile::tempdir().unwrap();
        for (field, want) in [
            (b"JUE", Some(Region::America)),
            (b"J  ", Some(Region::Japan)),
            (b"U  ", Some(Region::America)),
            (b"E  ", Some(Region::Europe)),
            (b"1  ", Some(Region::Japan)),
            (b"4  ", Some(Region::America)),
            (b"8  ", Some(Region::Europe)),
            (b"F  ", Some(Region::America)),
            (b"   ", None),
        ] {
            let mut rom = vec![0u8; 0x8000];
            rom[0x100..0x104].copy_from_slice(b"SEGA");
            rom[0x1f0..0x1f3].copy_from_slice(field);
            let path = d.path().join("game.md");
            std::fs::write(&path, &rom).unwrap();
            assert_eq!(genesis(&path), want, "{field:?}");

            let mut smd = vec![0u8; COPIER_HEADER];
            for block in rom.chunks(0x4000) {
                smd.extend(block.iter().skip(1).step_by(2));
                smd.extend(block.iter().step_by(2));
            }
            std::fs::write(&path, &smd).unwrap();
            assert_eq!(genesis(&path), want, "interleaved {field:?}");
        }
    }

    #[test]
    fn the_famicom_list_is_sorted_so_that_it_can_be_searched() {
        let (words, rest) = FAMICOM.as_chunks::<4>();
        assert!(rest.is_empty() && words.len() > 500, "{}", words.len());
        assert!(words.is_sorted_by_key(|w| u32::from_le_bytes(*w)));
    }
}
