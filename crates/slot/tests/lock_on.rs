//! Sonic & Knuckles with another cart in its top, from the shelf to the slot and back.

mod common;

use std::path::Path;

use common::StubSnapshot;
use slot::app::Phase;
use slot::session::Session;
use slot_input::{Btn, Millis, RawEvent};
use slot_store::{read_slot_state, write_slot_state, Core, Platform, SlotState, StateRing};
use slot_ui::Toast;

const SK: &str = "Sonic & Knuckles (World)";
const S2: &str = "Sonic The Hedgehog 2 (World)";
const S3: &str = "Sonic The Hedgehog 3 (USA)";
const MB: usize = 1 << 20;

fn write_rom(root: &Path, stem: &str, name: &str, bytes: usize) {
    let mut rom = vec![0u8; bytes];
    rom[0x100..0x104].copy_from_slice(b"SEGA");
    rom[0x150..0x180].copy_from_slice(format!("{name:<48}").as_bytes());
    let dir = root.join("Games/GENESIS");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{stem}.md")), rom).unwrap();
}

fn card(tops: &[&str], state: SlotState) -> tempfile::TempDir {
    let d = common::tmp_root_with_carts(&[]);
    write_rom(d.path(), SK, "SONIC & KNUCKLES", 2 * MB);
    for top in tops {
        match *top {
            S2 => write_rom(d.path(), S2, "SONIC THE HEDGEHOG 2", MB),
            _ => write_rom(d.path(), S3, "SONIC THE HEDGEHOG 3", 2 * MB),
        }
    }
    let state = SlotState {
        clock_set: true,
        ..state
    };
    write_slot_state(d.path(), &state).unwrap();
    d
}

struct Pass {
    session: Session,
    now: Millis,
}

impl Pass {
    fn boot(root: &Path) -> Self {
        let mut p = Pass {
            session: Session::boot(root.to_path_buf()),
            now: 0,
        };
        p.wait(100);
        p
    }

    fn wait(&mut self, ms: Millis) {
        for _ in 0..ms.div_ceil(16) {
            self.step([]);
        }
    }

    fn step<const N: usize>(&mut self, events: [RawEvent; N]) {
        self.now += 16;
        self.session.feed(events, self.now);
        self.session.update(0.016);
    }

    fn tap(&mut self, b: Btn) {
        self.step([RawEvent::Down(b)]);
        self.step([RawEvent::Up(b)]);
        self.wait(700);
    }

    fn open(&self) -> bool {
        self.session.app().lock_scene().is_some()
    }

    fn top(&self) -> Option<&str> {
        self.session.app().locked().map(|l| l.cart.stem.as_str())
    }

    fn left_shelf(&self) -> bool {
        !matches!(self.session.app().phase(), Phase::Shelf)
    }
}

#[test]
fn sonic_3_locks_on_and_shares_its_own_save() {
    let d = card(&[S3], SlotState::default());
    let mut p = Pass::boot(d.path());
    p.tap(Btn::A);
    assert!(p.open() && !p.left_shelf(), "the lid did not open");
    p.tap(Btn::A);
    assert!(p.left_shelf(), "the pair did not go in");
    assert_eq!(p.top(), Some(S3));

    let names = p.session.app().names(SK);
    assert_eq!(names.save, S3, "Sonic 3 has the save chip");
    assert_eq!(names.states, format!("{SK} + {S3}"));
}

#[test]
fn the_two_carts_are_one_game_for_the_core() {
    let d = card(&[S3], SlotState::default());
    let mut p = Pass::boot(d.path());
    p.tap(Btn::A);
    p.tap(Btn::A);
    let locked = p.session.app().locked().unwrap().clone();
    let base = d.path().join(format!("Games/GENESIS/{SK}.md"));
    let pair = slot::persist::write_pair(d.path(), &base, &locked);
    assert_eq!(std::fs::metadata(pair).unwrap().len() as usize, 4 * MB);
}

#[test]
fn sonic_2_is_refused_until_its_chip_is_on_the_card() {
    let d = card(&[S2], SlotState::default());
    let mut p = Pass::boot(d.path());
    p.tap(Btn::A);
    p.tap(Btn::A);
    assert!(p.open() && !p.left_shelf());
    assert_eq!(p.session.app().toast(), Some(Toast::NeedsLockOnChip));

    std::fs::write(d.path().join("BIOS/sk2chip.bin"), vec![1; MB / 4]).unwrap();
    let mut p = Pass::boot(d.path());
    p.tap(Btn::A);
    p.tap(Btn::A);
    assert_eq!(p.top(), Some(S2));
    assert_eq!(p.session.app().names(SK).save, SK);
}

#[test]
fn b_goes_back_to_the_shelf() {
    let d = card(&[S3], SlotState::default());
    let mut p = Pass::boot(d.path());
    p.tap(Btn::A);
    p.tap(Btn::B);
    assert!(!p.open() && !p.left_shelf());
    assert_eq!(p.top(), None);
}

#[test]
fn sonic_and_knuckles_still_plays_alone() {
    let d = card(&[S3], SlotState::default());
    let mut p = Pass::boot(d.path());
    p.tap(Btn::A);
    p.tap(Btn::Right);
    p.tap(Btn::A);
    assert!(p.left_shelf());
    assert_eq!(p.top(), None);
    assert_eq!(p.session.app().names(SK).states, SK);
}

#[test]
fn with_nothing_to_lock_on_it_goes_straight_in() {
    let d = card(&[], SlotState::default());
    let mut p = Pass::boot(d.path());
    p.step([RawEvent::Down(Btn::A)]);
    p.step([RawEvent::Up(Btn::A)]);
    assert!(!p.open());
    assert!(p.left_shelf());
}

#[test]
fn a_pair_that_was_playing_is_still_a_pair_after_a_restart() {
    let playing = SlotState {
        cart: Some(SK.into()),
        cart_platform: Some(Platform::Genesis),
        lock_on: Some(S3.into()),
        ..Default::default()
    };
    let d = card(&[S3], playing);
    let ring = StateRing::new(
        d.path(),
        Platform::Genesis,
        Core::GenesisPlusGx,
        &format!("{SK} + {S3}"),
    );
    ring.write_resume(&[1; 64]).unwrap();
    let p = Pass::boot(d.path());
    assert!(p.left_shelf(), "it did not go on with the game");
    assert_eq!(p.top(), Some(S3));
}

#[test]
fn an_ejected_pair_saves_under_its_own_names_and_comes_apart() {
    let d = card(&[S3], SlotState::default());
    let mut a = slot::app::App::boot(d.path());
    let mut now = 0;
    let mut run = |a: &mut slot::app::App, ms: Millis| {
        for _ in 0..ms.div_ceil(16) {
            now += 16;
            a.tick_ms(now);
            a.update(0.016);
        }
    };
    run(&mut a, 100);
    for _ in 0..2 {
        a.apply(slot_input::Action::GbaDown(Btn::A));
        a.apply(slot_input::Action::GbaUp(Btn::A));
        run(&mut a, 700);
    }
    assert!(a.locked().is_some());
    a.set_snapshot(Box::new(StubSnapshot {
        state: vec![9; 1024],
        sav: Some(vec![7; 512]),
        thumb: None,
        loaded: Default::default(),
    }));
    a.set_platform(Platform::Genesis);
    a.set_core(Core::GenesisPlusGx);
    a.on_core_ready();
    run(&mut a, 3000);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    a.flush_state();
    assert_eq!(read_slot_state(d.path()).lock_on.as_deref(), Some(S3));
    a.apply(slot_input::Action::Eject);
    let mut apart = false;
    for _ in 0..400 {
        run(&mut a, 16);
        apart |= matches!(a.phase(), Phase::Shelf) && a.lock_scene().is_some();
    }
    assert!(apart, "the pair did not come apart");
    assert!(a.locked().is_none() && a.lock_scene().is_none());

    a.settle_saves();
    let sav = d.path().join(format!("Saves/GENESIS/{S3}.sav"));
    assert_eq!(std::fs::read(sav).unwrap(), vec![7; 512]);
    let ring = |stem: &str| {
        StateRing::new(d.path(), Platform::Genesis, Core::GenesisPlusGx, stem)
            .read_resume()
            .unwrap()
    };
    assert_eq!(ring(&format!("{SK} + {S3}")).map(|s| s.len()), Some(1024));
    assert_eq!(ring(SK), None, "the pair's state is not Sonic & Knuckles'");
}

#[test]
fn the_pair_comes_apart_after_a_play_that_wears_it_and_b_marks_nothing_while_the_lid_is_open() {
    let d = card(
        &[S3],
        SlotState {
            wear_tear: true,
            ..Default::default()
        },
    );
    let mut plays = slot_store::Plays::default();
    for stem in [SK, S3] {
        plays.entry(Platform::Genesis, stem).seconds = 30 * 60 - 1;
    }
    plays.write(d.path()).unwrap();
    let mut p = Pass::boot(d.path());
    while p.session.app().selected_cart().unwrap().stem != SK {
        p.tap(Btn::Right);
    }
    p.tap(Btn::A);
    assert!(p.open());
    let beaten = |p: &Pass| p.session.app().play_of(Platform::Genesis, SK).beaten;
    p.step([RawEvent::Down(Btn::Left)]);
    p.step([RawEvent::Up(Btn::Left)]);
    p.wait(700);
    p.step([RawEvent::Down(Btn::B)]);
    p.wait(1500);
    p.step([RawEvent::Up(Btn::B)]);
    assert!(!beaten(&p), "B closed the lid and marked the game too");
    p.tap(Btn::A);
    p.tap(Btn::A);
    p.wait(3000);
    let app = p.session.app_mut();
    app.set_snapshot(StubSnapshot::boxed());
    app.on_core_ready();
    p.wait(3000);
    assert_eq!(p.top(), Some(S3));
    p.session.app_mut().apply(slot_input::Action::Eject);
    p.wait(6000);
    let app = p.session.app();
    assert_eq!(app.selected_cart().unwrap().marks.wear, 1);
    assert!(app.lock_scene().is_none() && app.locked().is_none());
    assert!(matches!(app.phase(), Phase::Shelf));
}

#[test]
fn what_a_pair_earns_is_on_the_back_of_sonic_and_knuckles() {
    use slot::cheevos::record::{Record, Sticker};
    let d = card(&[S3], SlotState::default());
    for (stem, total, title) in [
        (SK, 10, "Alone"),
        (&*format!("{SK} + {S3}"), 20, "Together"),
    ] {
        let sticker = Sticker {
            id: total as u32,
            title: title.into(),
            description: String::new(),
            badge: String::new(),
            points: 5,
            at: 1,
        };
        let record = Record {
            game: 1,
            total,
            beaten: false,
            unlocked: vec![sticker],
        };
        record.save(d.path(), Platform::Genesis, stem).unwrap();
    }
    let mut p = Pass::boot(d.path());
    p.tap(Btn::B);
    assert_eq!(
        p.session.app().slot_text().as_deref(),
        Some("2 of 30 achievements")
    );
}
