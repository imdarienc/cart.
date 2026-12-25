#![cfg(any(target_os = "macos", target_os = "linux"))]

//! The death tally on the real SNES cores, with a small game of our own that says it is a Mario
//! World hack and kills Mario three times. Without the cores in `vendor/`, these skip.

mod common;

use std::time::{Duration, Instant};

use common::{core_lock, repo_root, session_with_platform};
use slot::app::Phase;
use slot_input::Action;
use slot_store::{games_dir, Core, Platform, Plays};

const DEATHS: u8 = 3;

fn hack() -> Vec<u8> {
    const DELAY: u8 = 0x40;
    let code = [
        0x78, 0xa2, 0xff, 0x9a, // sei, stack at $01ff
        0xa9, DEATHS, 0x8d, 0x00, 0x02, // lives left
        0xa9, 0x14, 0x8d, 0x00, 0x01, // a level is running
        0xa9, 0x00, 0x85, 0x71, 0x20, DELAY, 0x80, // Mario stands about
        0xad, 0x00, 0x02, 0xf0, 0xfe, // none left: stay here
        0xce, 0x00, 0x02, 0xa9, 0x09, 0x85, 0x71, 0x20, DELAY, 0x80, // Mario dies
        0x80, 0xe8, // and again
    ];
    let delay = [
        0xa9, 0x04, 0x85, 0x02, 0xa2, 0x00, 0xa0, 0x00, 0x88, 0xd0, 0xfd, 0xca, 0xd0, 0xf8, 0xc6,
        0x02, 0xd0, 0xf2, 0x60,
    ];
    let mut rom = vec![0u8; 0x10_0000];
    rom[..code.len()].copy_from_slice(&code);
    rom[DELAY as usize..][..delay.len()].copy_from_slice(&delay);
    // The routine that kills Mario, which is how the tally knows the game.
    rom[0x7614..0x761b].copy_from_slice(&[0xa9, 0x09, 0x85, 0x71, 0x9c, 0x0d, 0x14]);
    rom[0x7fc0..0x7fd5].copy_from_slice(b"SUPER MARIOWORLD     ");
    rom[0x7fd5..0x7fdc].copy_from_slice(&[0x20, 0x02, 0x0a, 0x01, 0x01, 0x33, 0]);
    rom[0x7fdc..0x7fe0].copy_from_slice(&[0xff, 0xff, 0, 0]);
    for vector in rom[0x7fea..0x8000].chunks_exact_mut(2) {
        vector.copy_from_slice(&[0x00, 0x80]);
    }
    let sum = rom.iter().fold(0u16, |a, b| a.wrapping_add(u16::from(*b)));
    rom[0x7fdc..0x7fde].copy_from_slice(&(!sum).to_le_bytes());
    rom[0x7fde..0x7fe0].copy_from_slice(&sum.to_le_bytes());
    rom
}

fn counts(core: Core) {
    let _core = core_lock();
    let file = slot::core::dylib_name(core);
    let dylib = repo_root().join("vendor").join(&file);
    if !dylib.exists() {
        eprintln!("no {file}, skipping");
        return;
    }
    let d = common::tmp_root_with_carts(&[]);
    let games = games_dir(d.path(), Platform::Snes);
    std::fs::create_dir_all(&games).unwrap();
    for name in ["Invictus", "Zz"] {
        std::fs::write(games.join(format!("{name}.sfc")), hack()).unwrap();
    }
    std::fs::copy(&dylib, d.path().join("System").join(&file)).expect("plant the core");
    slot_store::write_selected_core(d.path(), Platform::Snes, "Invictus", core).unwrap();
    let (mut session, _motor) = session_with_platform(d.path());
    let run = |s: &mut slot::session::Session, secs: f32| {
        let began = Instant::now();
        let mut last = began;
        while began.elapsed().as_secs_f32() < secs {
            std::thread::sleep(Duration::from_millis(8));
            let now = Instant::now();
            s.update((now - last).as_secs_f32());
            last = now;
        }
    };
    let deaths = |s: &slot::session::Session| s.app().play_of(Platform::Snes, "Invictus").deaths;
    session.app_mut().apply(Action::Insert);
    run(&mut session, 7.0);
    assert!(matches!(session.app().phase(), Phase::Playing { .. }));
    assert_eq!(session.app().core(), core);
    assert_eq!(deaths(&session), u32::from(DEATHS));

    // Saving and loading after the last death adds none, and playing it all again adds three.
    session.app_mut().apply(Action::SaveState);
    run(&mut session, 1.0);
    session.app_mut().apply(Action::LoadState);
    run(&mut session, 1.5);
    assert_eq!(deaths(&session), u32::from(DEATHS));
    session.app_mut().apply(Action::Reset);
    run(&mut session, 5.0);
    assert_eq!(deaths(&session), 2 * u32::from(DEATHS));
    session.app_mut().apply(Action::Eject);
    run(&mut session, 2.0);
    session.app_mut().flush_resume();
    let kept = Plays::read(d.path()).of(Platform::Snes, "Invictus");
    assert_eq!(kept.deaths, 2 * u32::from(DEATHS));
    assert_eq!(
        session.app().selected_cart().unwrap().marks.deaths,
        Some(2 * u32::from(DEATHS))
    );
}

#[test]
fn deaths_are_counted_on_snes9x() {
    counts(Core::Snes9x);
}

#[test]
fn deaths_are_counted_on_supafaust() {
    counts(Core::Supafaust);
}
