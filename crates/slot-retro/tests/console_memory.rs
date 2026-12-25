//! The achievements read the console's memory by its own addresses. Both emulators of a system have
//! to hand over the same bytes for the same game, or an achievement would work on one of them only.

use std::path::{Path, PathBuf};

use slot_cheevos::Client;
use slot_retro::{ButtonMask, LibretroCore, RetroCore};

const FRAMES: u32 = 600;

fn core(name: &str) -> PathBuf {
    let dir = std::env::var_os("CART_CORES").map(PathBuf::from);
    dir.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor"))
        .join(format!(
            "{name}_libretro.{}",
            std::env::consts::DLL_EXTENSION
        ))
}

/// The console's working memory after ten seconds of a game, with None for what is still as it was
/// after the first frame: each emulator fills that in its own way.
fn played(name: &str, game: &Path, console: u32, from: u32, len: usize) -> Option<Vec<Option<u8>>> {
    let tmp = tempfile::tempdir().unwrap();
    let mut core = LibretroCore::open_with(&core(name), tmp.path(), tmp.path()).ok()?;
    core.load(game).ok()?;
    let mut client = Client::new(None).unwrap();
    let mut memory = |core: &LibretroCore| {
        let found = unsafe { client.map(console, &core.memory()) };
        let mut out = vec![0; len];
        let read = client.read(from, &mut out);
        eprintln!("{name}: {found} bytes mapped, read {read} of {len}");
        (read == len).then_some(out)
    };
    // Some hand it over only once a frame has run.
    core.run_frame(ButtonMask::default());
    let before = memory(&core)?;
    for _ in 0..FRAMES {
        core.run_frame(ButtonMask::default());
    }
    let after = memory(&core)?.into_iter().zip(before);
    Some(after.map(|(v, was)| (v != was).then_some(v)).collect())
}

/// A Game Gear program that writes every address's low byte to it, 0xc000 to 0xdfff, and stops.
fn filler() -> Vec<u8> {
    let program = [
        0xf3, // di
        0x21, 0x00, 0xc0, // ld hl, 0xc000
        0x75, // ld (hl), l
        0x23, // inc hl
        0x7c, // ld a, h
        0xfe, 0xe0, // cp 0xe0
        0x20, 0xf9, // jr nz, the store
        0x18, 0xfe, // jr to itself
    ];
    let mut rom = vec![0; 0x8000];
    rom[..program.len()].copy_from_slice(&program);
    rom[0x7ff0..0x7ff8].copy_from_slice(b"TMR SEGA");
    rom[0x7fff] = 0x6c;
    rom
}

#[test]
fn both_emulators_of_a_system_hand_over_the_same_memory() {
    let Some(games) = std::env::var_os("CART_SMOKE_GAMES").map(PathBuf::from) else {
        eprintln!("no games in CART_SMOKE_GAMES, skipping");
        return;
    };
    let made = tempfile::tempdir().unwrap();
    std::fs::write(made.path().join("fill.gg"), filler()).unwrap();
    // RetroAchievements' number for the console, and where its working memory is.
    let systems = [
        ("game.gba", 5, 0, 0x48000, ["mgba", "gpsp"]),
        ("game.gbc", 6, 0xc000, 0x2000, ["gambatte", "mgba"]),
        ("assimilate.nes", 7, 0, 0x800, ["fceumm", "nestopia"]),
        ("jetpilotrising.sfc", 3, 0, 0x20000, ["snes9x", "supafaust"]),
        (
            "crazydriver.bin",
            1,
            0,
            0x10000,
            ["genesis_plus_gx", "picodrive"],
        ),
        ("fill.gg", 15, 0, 0x2000, ["genesis_plus_gx", "gearsystem"]),
    ];
    let mut wrong = Vec::new();
    for (game, console, from, len, pair) in systems {
        let rom = [games.as_path(), made.path()]
            .map(|dir| dir.join(game))
            .into_iter()
            .find(|rom| rom.exists());
        let Some(rom) = rom else {
            eprintln!("no {game}, skipping");
            continue;
        };
        let memory = pair.map(|name| played(name, &rom, console, from, len));
        let [Some(a), Some(b)] = memory else {
            wrong.push(format!("{game}: no memory from one of {pair:?}"));
            continue;
        };
        // Emulators differ a little in timing, but memory read from the wrong place agrees nowhere.
        let used = || a.iter().zip(&b).filter(|(a, b)| a.is_some() && b.is_some());
        let (same, all) = (used().filter(|(a, b)| a == b).count(), used().count());
        eprintln!("{game}: {same} of the {all} bytes both wrote agree");
        if all == 0 || same * 2 < all {
            wrong.push(format!(
                "{game}: {same} of the {all} bytes both wrote agree between {pair:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
