mod common;

use std::path::Path;

use common::{boot, tmp_root_with_carts, StubSnapshot};
use slot::app::{App, Dust, Phase, INSERT_S, PUFFS, STICKER_HOLD_MS};
use slot_input::{Action, Btn};
use slot_store::{games_dir, read_slot_state, write_slot_state, Marks, Platform, Play, Plays};
use slot_ui::QuickRow;
use tempfile::TempDir;

fn card(change: impl FnOnce(&mut slot_store::SlotState)) -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut s = read_slot_state(d.path());
    change(&mut s);
    write_slot_state(d.path(), &s).unwrap();
    let a = boot(d.path());
    (d, a)
}

fn play(root: &Path, stem: &str, play: Play) {
    let mut plays = Plays::read(root);
    *plays.entry(Platform::Gba, stem) = play;
    plays.write(root).unwrap();
}

fn run(a: &mut App, secs: f32) {
    for _ in 0..(secs * 60.0).ceil() as usize {
        a.update(1.0 / 60.0);
        a.tick_ms(a.now());
    }
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn hold_b(a: &mut App) {
    a.apply(Action::GbaDown(Btn::B));
    run(a, STICKER_HOLD_MS as f32 / 1000.0 + 0.1);
    a.apply(Action::GbaUp(Btn::B));
}

fn marks(a: &App) -> Marks {
    a.selected_cart().expect("a cart is in front").marks.clone()
}

fn beaten_on_card(root: &Path, stem: &str) -> bool {
    Plays::read(root).of(Platform::Gba, stem).beaten
}

#[test]
fn only_the_bootlegs_and_the_sticker_are_on_to_begin_with() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    play(
        d.path(),
        "Emerald",
        Play {
            seconds: 1_000_000,
            beaten: true,
            deaths: 0,
        },
    );
    let a = boot(d.path());
    let m = marks(&a);
    assert!(m.bootlegs && m.beaten);
    assert_eq!(m.wear, 0, "wear shows before anyone asked for it");
    let s = read_slot_state(d.path());
    assert!(!s.wear_tear && !s.blow_cart);
}

#[test]
fn holding_b_sticks_the_sticker_and_holding_it_again_peels_it() {
    let (d, mut a) = card(|_| {});
    for on in [true, false] {
        hold_b(&mut a);
        assert_eq!(marks(&a).beaten, on);
        a.flush_resume();
        assert_eq!(beaten_on_card(d.path(), "Emerald"), on);
    }
    hold_b(&mut a);
    a.flush_resume();
    drop(a);
    assert!(marks(&boot(d.path())).beaten, "it fell off at a restart");
}

#[test]
fn a_long_hold_sticks_it_once() {
    let (_d, mut a) = card(|_| {});
    a.apply(Action::GbaDown(Btn::B));
    run(&mut a, 3.0);
    assert!(marks(&a).beaten);
}

#[test]
fn a_tap_of_b_or_a_hold_that_moves_on_sticks_nothing() {
    let (_d, mut a) = card(|_| {});
    press(&mut a, Btn::B);
    run(&mut a, 1.0);
    assert!(!marks(&a).beaten);
    a.apply(Action::GbaDown(Btn::B));
    press(&mut a, Btn::Right);
    run(&mut a, 1.0);
    assert!(!marks(&a).beaten);
}

#[test]
fn the_sticker_is_not_stuck_from_the_menu_or_with_its_row_off() {
    let (_d, mut a) = card(|_| {});
    a.apply(Action::GbaDown(Btn::B));
    a.apply(Action::QuickMenu);
    run(&mut a, 1.0);
    a.apply(Action::QuickMenu);
    run(&mut a, 1.0);
    assert!(!marks(&a).beaten);
    let (d, mut a) = card(|s| s.gold_stickers = false);
    hold_b(&mut a);
    a.flush_resume();
    assert!(!beaten_on_card(d.path(), "Emerald"));
}

#[test]
fn turning_a_row_on_changes_the_carts_and_asks_for_their_faces_again() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let worn = Play {
        seconds: 3 * 3600,
        ..Default::default()
    };
    play(d.path(), "Emerald", worn);
    let mut a = boot(d.path());
    for w in a.face_wants() {
        a.set_cart_face(w.shelf, w.index, slot_ui::TexId::from_raw(1));
    }
    assert!(a.face_wants().is_empty());
    a.apply(Action::QuickMenu);
    for (row, btn) in [(QuickRow::Extras, Btn::A), (QuickRow::WearTear, Btn::Right)] {
        while a.quick_menu() != Some(row) {
            press(&mut a, Btn::Down);
        }
        press(&mut a, btn);
    }
    a.apply(Action::QuickMenu);
    assert_eq!(marks(&a).wear, 2);
    let wants = a.face_wants();
    assert!(!wants.is_empty(), "the worn cart is not drawn again");
    for w in wants {
        assert_eq!(a.face_cart(w.shelf, w.index).unwrap().stem, "Emerald");
    }
    assert!(read_slot_state(d.path()).wear_tear);
}

#[test]
fn time_in_a_game_is_kept_and_time_in_its_menu_is_not() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    common::shot_on_card(d.path(), "Emerald");
    let mut a = common::app_playing_in(d.path(), "Emerald");
    let seconds = |a: &App| a.play_of(Platform::Gba, "Emerald").seconds;
    a.flush_resume();
    let before = seconds(&a);
    run(&mut a, 20.0);
    a.apply(Action::QuickMenu);
    run(&mut a, 30.0);
    a.flush_resume();
    let played = seconds(&a) - before;
    assert!((19..=21).contains(&played), "{played} s");
    a.apply(Action::QuickMenu);
    a.add_deaths(3);
    a.apply(Action::Eject);
    run(&mut a, 3.0);
    a.flush_resume();
    let kept = Plays::read(d.path()).of(Platform::Gba, "Emerald");
    assert_eq!(kept.deaths, 3);
    assert!(kept.seconds >= before + played);
    assert_eq!(marks(&a).deaths, Some(3));
}

fn nes_card(blow: bool) -> (TempDir, App) {
    let d = tmp_root_with_carts(&[]);
    let games = games_dir(d.path(), Platform::Nes);
    std::fs::create_dir_all(&games).unwrap();
    for name in ["Contra", "Metroid"] {
        std::fs::write(games.join(format!("{name}.nes")), b"NES\x1a\x02\x01").unwrap();
    }
    let mut s = read_slot_state(d.path());
    s.blow_cart = blow;
    write_slot_state(d.path(), &s).unwrap();
    let mut a = boot(d.path());
    a.set_snapshot(StubSnapshot::boxed());
    assert_eq!(a.selected_cart().unwrap().platform, Platform::Nes);
    (d, a)
}

fn step(a: &App) -> Option<Dust> {
    match a.phase() {
        Phase::Dusty { step, .. } => Some(*step),
        _ => None,
    }
}

/// Puts a dusty cart in and pulls it out again.
fn pulled(a: &mut App) {
    a.set_dusty(Some(true));
    press(a, Btn::A);
    assert_eq!(step(a), Some(Dust::Going));
    run(a, INSERT_S + 0.1);
    assert_eq!(step(a), Some(Dust::Stuck));
    assert!(a.seated_cart().is_none(), "the game was started");
    press(a, Btn::A);
    assert_eq!(step(a), Some(Dust::Pulled));
    run(a, 1.5);
    assert_eq!(step(a), Some(Dust::Held { puffs: 0 }));
}

#[test]
fn three_puffs_start_a_dusty_cart() {
    let (_d, mut a) = nes_card(true);
    pulled(&mut a);
    for n in 1..=PUFFS {
        press(&mut a, Btn::A);
        press(&mut a, Btn::A);
        assert_eq!(
            step(&a),
            Some(Dust::Held { puffs: n }),
            "a puff was skipped"
        );
        run(&mut a, 0.45);
    }
    run(&mut a, 0.3);
    assert!(matches!(a.phase(), Phase::Inserting { .. }));
    a.on_core_ready();
    run(&mut a, INSERT_S + 0.5);
    assert!(matches!(a.phase(), Phase::Playing { cart } if cart == "Contra"));
}

#[test]
fn a_dusty_cart_comes_out_by_itself_and_b_puts_it_back() {
    let (_d, mut a) = nes_card(true);
    a.set_dusty(Some(true));
    press(&mut a, Btn::A);
    run(&mut a, 9.0);
    assert_eq!(step(&a), Some(Dust::Held { puffs: 0 }));
    press(&mut a, Btn::B);
    assert!(matches!(a.phase(), Phase::Shelf));
    run(&mut a, 1.0);
    assert!(!marks(&a).beaten);
    press(&mut a, Btn::A);
    assert!(
        matches!(a.phase(), Phase::Inserting { .. }),
        "it was dusty twice in a row"
    );
}

#[test]
fn blowing_is_off_until_asked_for_and_only_for_the_nes() {
    let (_d, mut a) = nes_card(false);
    a.set_dusty(Some(true));
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Inserting { .. }));
    let (_d, mut a) = card(|s| s.blow_cart = true);
    a.set_dusty(Some(true));
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Inserting { .. }));
}

#[test]
fn some_nes_carts_are_dusty_and_most_are_not() {
    let (_d, mut a) = nes_card(true);
    let mut dusty = 0;
    for _ in 0..400 {
        a.set_dusty(None);
        press(&mut a, Btn::A);
        if step(&a).is_some() {
            dusty += 1;
            run(&mut a, 8.5);
            press(&mut a, Btn::B);
        } else {
            a.apply(Action::Eject);
            run(&mut a, 2.0 + 0.017 * (dusty % 7) as f32);
        }
        assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
        std::thread::sleep(std::time::Duration::from_micros(300));
    }
    assert!((40..=130).contains(&dusty), "{dusty} of 400");
}

#[test]
fn the_label_studio_opens_on_a_clean_cart() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let old = Play {
        seconds: 1_000_000,
        beaten: true,
        deaths: 9,
    };
    play(d.path(), "Emerald", old);
    let mut s = read_slot_state(d.path());
    s.wear_tear = true;
    write_slot_state(d.path(), &s).unwrap();
    let mut a = boot(d.path());
    assert_eq!(marks(&a).wear, slot_store::WEAR_MAX);
    a.apply(Action::SelectTap);
    assert_eq!(a.studio().expect("it opened").cart.marks, Marks::default());
}

#[test]
fn the_button_itself_reaches_the_sticker() {
    let (_d, mut a) = card(|_| {});
    let mut keys = slot_input::Gestures::new();
    keys.set_entries(a.binding_table().entries());
    for ev in [
        slot_input::RawEvent::Down(Btn::B),
        slot_input::RawEvent::Up(Btn::B),
    ] {
        keys.set_context(a.input_context());
        for action in keys.feed(ev, a.now()) {
            a.apply(action);
        }
        run(&mut a, 0.8);
    }
    assert!(marks(&a).beaten);
}
