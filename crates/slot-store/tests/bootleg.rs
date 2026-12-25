use std::path::{Path, PathBuf};

use slot_store::{bootleg, counts_deaths, read_for_bootleg, Bootleg, Cart, Platform, Play, Plays};

fn cart(platform: Platform, rom: &Path, code: &str) -> Cart {
    Cart {
        platform,
        stem: rom.file_stem().unwrap().to_str().unwrap().into(),
        rom: rom.to_path_buf(),
        folder: None,
        label: None,
        title: String::new(),
        code: code.into(),
        shell: None,
        tags: Vec::new(),
        marks: Default::default(),
    }
}

fn gba(name: &str, code: &str) -> Option<Bootleg> {
    bootleg(&cart(
        Platform::Gba,
        &PathBuf::from(format!("/card/Games/GBA/{name}.gba")),
        code,
    ))
}

#[test]
fn a_pokemon_game_under_another_name_is_a_bootleg() {
    for name in [
        "Pokemon Unbound",
        "Pokemon Radical Red",
        "Pokemon Emerald Rogue v2.0",
        "Pokemon Gold 97",
        "unbound",
    ] {
        assert_eq!(gba(name, "BPRE"), Some(Bootleg::Shell), "{name}");
    }
    for name in [
        "Pokemon - FireRed Version (USA, Europe) (Rev 1)",
        "Pokemon Fire Red",
        "Pokémon Emerald v1.1",
        "Pokemon - Edicion Rojo Fuego (Spain)",
        "Pokemon - Version Emeraude (France)",
        "Pocket Monsters - Emerald (Japan)",
        "emerald",
    ] {
        assert_eq!(gba(name, "BPEE"), None, "{name}");
    }
    assert_eq!(gba("Metroid Fusion", "AMTE"), None);
}

#[test]
fn a_card_that_was_never_read_before_shows_its_bootlegs_at_once() {
    let d = tempfile::tempdir().unwrap();
    let mut rom = vec![0u8; 0x200];
    rom[0xac..0xb0].copy_from_slice(b"BPRE");
    rom[0x134..0x13f].copy_from_slice(b"POKEMON_GLD");
    for (platform, file) in [
        (Platform::Gba, "Pokemon Unbound.gba"),
        (Platform::Gbc, "Pokemon Prism.gbc"),
    ] {
        let path = d.path().join(file);
        std::fs::write(&path, &rom).unwrap();
        let cart = cart(platform, &path, "");
        read_for_bootleg(&cart);
        assert_eq!(bootleg(&cart), Some(Bootleg::Shell), "{file}");
    }
}

#[test]
fn a_folder_or_a_tag_can_say_hack() {
    let hack = |path: &str| bootleg(&cart(Platform::Nes, Path::new(path), "")).is_some();
    assert!(hack("/card/Games/ROM Hacks/Rockman Exhaust.nes"));
    assert!(hack("/card/Games/NES/hacks/deep/Rockman Exhaust.nes"));
    assert!(hack("/card/Games/NES/Rockman Exhaust (Hack).nes"));
    assert!(!hack("/card/Games/NES/Hacker's Quest.nes"));
    assert!(!hack("/home/hack/Games/NES/Contra.nes"));
}

const KILL: [u8; 7] = [0xa9, 0x09, 0x85, 0x71, 0x9c, 0x0d, 0x14];

fn world(dir: &Path, name: &str, size: usize, map: u8, kill: &[u8], copier: bool) -> Cart {
    let mut rom = vec![0u8; size];
    rom[0x7fc0..0x7fd0].copy_from_slice(b"SUPER MARIOWORLD");
    rom[0x7fd5] = map;
    rom[0x7614..0x7614 + kill.len()].copy_from_slice(kill);
    if copier {
        rom.splice(0..0, [0; 512]);
    }
    let path = dir.join(format!("{name}.sfc"));
    std::fs::write(&path, rom).unwrap();
    let cart = cart(Platform::Snes, &path, "");
    read_for_bootleg(&cart);
    cart
}

#[test]
fn a_mario_world_hack_is_taped_and_counts_deaths_only_when_it_can() {
    let d = tempfile::tempdir().unwrap();
    let sold = world(d.path(), "Super Mario World", 0x8_0000, 0x20, &KILL, false);
    assert_eq!(bootleg(&sold), None);
    assert!(!counts_deaths(&sold));
    for copier in [false, true] {
        let name = format!("Invictus {copier}");
        let hack = world(d.path(), &name, 0x10_0000, 0x20, &KILL, copier);
        assert_eq!(bootleg(&hack), Some(Bootleg::Tape));
        assert!(counts_deaths(&hack));
    }
    let moved = [0xa9, 0x09, 0x85, 0x71, 0x9c, 0x0d, 0x74];
    let sa1 = world(d.path(), "Fast", 0x10_0000, 0x23, &moved, false);
    assert_eq!(bootleg(&sa1), Some(Bootleg::Tape));
    assert!(!counts_deaths(&sa1), "the SA-1's memory cannot be read");
    let other = world(d.path(), "Rewritten", 0x10_0000, 0x20, &[0xea; 7], false);
    assert!(!counts_deaths(&other), "it kills Mario some other way");
}

#[test]
fn plays_are_kept_and_follow_a_rename() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    let mut plays = Plays::default();
    *plays.entry(Platform::Snes, "A = b (USA) [x]") = Play {
        seconds: 7200,
        beaten: true,
        deaths: 412,
    };
    plays.write(d.path()).unwrap();
    let mut read = Plays::read(d.path());
    assert_eq!(read, plays);
    assert_eq!(read.of(Platform::Snes, "A = b (USA) [x]").wear(), 2);
    assert!(read.carry(Platform::Snes, "A = b (USA) [x]", Some("New")));
    assert_eq!(read.of(Platform::Snes, "New").deaths, 412);
    assert_eq!(read.of(Platform::Snes, "A = b (USA) [x]"), Play::default());
}

#[test]
fn a_damaged_line_loses_only_itself() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Config")).unwrap();
    std::fs::write(
        d.path().join("Config/plays.txt"),
        "60 1 0 gba/Emerald\nnonsense\n90 0 3 snes/Kaizo\n5",
    )
    .unwrap();
    let plays = Plays::read(d.path());
    assert!(plays.of(Platform::Gba, "Emerald").beaten);
    assert_eq!(plays.of(Platform::Snes, "Kaizo").deaths, 3);
}
