#![cfg(any(target_os = "macos", target_os = "linux"))]

mod common;
#[path = "common/site.rs"]
mod site;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use common::{app_booting_at, connect, through, tmp_root_with_carts, CLOCK_IS_SET};
use site::FakeSite;
use slot::app::{App, KeyboardFor, Phase};
use slot::cart_turn::TURN_MS;
use slot::cheevos::account::Account;
use slot::cheevos::record::{badge_path, Record, Sticker};
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface};
use slot_input::{Action, Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;
use slot_store::{write_slot_state, Platform, SlotState};
use slot_ui::{QuickRow, Spot, TexId};
use tempfile::TempDir;

/// One site for the whole file, since the app finds it by an environment variable.
fn site() -> &'static FakeSite {
    static SITE: OnceLock<FakeSite> = OnceLock::new();
    SITE.get_or_init(|| {
        let site = FakeSite::start(&[]);
        std::env::set_var("SLOT_RA_HOST", &site.host);
        site
    })
}

fn earn(root: &Path, stem: &str, total: usize, titles: &[&str]) {
    let unlocked: Vec<Sticker> = titles
        .iter()
        .enumerate()
        .map(|(i, title)| Sticker {
            id: i as u32 + 1,
            title: title.to_string(),
            description: String::new(),
            badge: format!("{i:05}"),
            points: 5,
            at: 1000 + i as i64,
        })
        .collect();
    for sticker in &unlocked {
        let path = badge_path(root, &sticker.badge).unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, site::badge()).unwrap();
    }
    let record = Record {
        game: 77,
        total,
        beaten: false,
        unlocked,
    };
    record.save(root, Platform::Gba, stem).unwrap();
}

fn booted() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let state = SlotState {
        clock_set: true,
        ..SlotState::default()
    };
    write_slot_state(d.path(), &state).unwrap();
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    connect(&mut a);
    (d, a)
}

fn wait(a: &mut App, ms: Millis) {
    let end = a.now() + ms;
    while a.now() < end {
        let next = a.now() + 16;
        a.tick_ms(next);
        a.update(0.016);
    }
}

fn hold_b(a: &mut App) {
    a.apply(Action::GbaDown(Btn::B));
    wait(a, 700);
    a.apply(Action::GbaUp(Btn::B));
}

/// Stands in for the frontend, which draws the back.
fn draw_back(a: &mut App, stickers: usize) {
    let spot = Spot {
        x: 40.0,
        y: 40.0,
        deg: 0.0,
    };
    a.set_cart_back(TexId::from_raw(900), vec![spot; stickers]);
}

#[test]
fn b_turns_the_cart_over_and_back() {
    let (d, mut a) = booted();
    earn(d.path(), "Emerald", 12, &["First Steps", "Champion"]);
    through(&mut a, Btn::B);
    assert!(a.turned_over());
    assert_eq!(a.slot_text().as_deref(), Some("2 of 12 achievements"));
    draw_back(&mut a, 2);
    wait(&mut a, TURN_MS + 30);

    for btn in [Btn::Y, Btn::Start, Btn::Select] {
        through(&mut a, btn);
        assert!(a.turned_over(), "{btn:?} took the cart away");
        assert_eq!(a.selected_stem(), Some("Emerald"));
    }
    through(&mut a, Btn::Right);
    assert_eq!(a.slot_text().as_deref(), Some("First Steps"));
    through(&mut a, Btn::Right);
    assert_eq!(a.slot_text().as_deref(), Some("Champion"));
    through(&mut a, Btn::Right);
    assert_eq!(a.slot_text().as_deref(), Some("2 of 12 achievements"));
    through(&mut a, Btn::Left);
    assert_eq!(a.slot_text().as_deref(), Some("Champion"));

    through(&mut a, Btn::B);
    assert!(a.turned_over(), "it has to turn back first");
    wait(&mut a, TURN_MS + 30);
    assert!(!a.turned_over());
    through(&mut a, Btn::Right);
    a.update(1.0 / 60.0);
    assert_eq!(a.selected_stem(), Some("Fusion"), "the shelf moves again");
}

#[test]
fn moving_on_puts_the_cart_back() {
    let (_d, mut a) = booted();
    for btn in [Btn::R1, Btn::Down] {
        through(&mut a, Btn::B);
        assert!(a.turned_over());
        through(&mut a, btn);
        assert!(!a.turned_over(), "{btn:?} left it turned over");
    }
    through(&mut a, Btn::B);
    a.apply(Action::QuickMenu);
    assert!(!a.turned_over());
    assert!(a.quick_menu().is_some());
}

#[test]
fn a_cart_with_nothing_earned_turns_over_too() {
    let (_d, mut a) = booted();
    through(&mut a, Btn::B);
    assert_eq!(a.slot_text().as_deref(), Some("No achievements yet"));
    draw_back(&mut a, 0);
    wait(&mut a, TURN_MS + 30);
    through(&mut a, Btn::Right);
    assert!(a.turned_over());
    through(&mut a, Btn::A);
    wait(&mut a, TURN_MS + 30);
    assert!(!a.turned_over());
    assert!(matches!(a.phase(), Phase::Shelf), "A only turned it back");
}

#[test]
fn b_held_is_for_the_gold_sticker_and_turns_nothing() {
    let (_d, mut a) = booted();
    hold_b(&mut a);
    assert!(!a.turned_over());
    let beaten = a.play_of(Platform::Gba, "Emerald").beaten;
    assert!(beaten, "the hold did nothing");
    through(&mut a, Btn::B);
    draw_back(&mut a, 0);
    wait(&mut a, TURN_MS + 30);
    hold_b(&mut a);
    wait(&mut a, TURN_MS + 30);
    assert_eq!(a.play_of(Platform::Gba, "Emerald").beaten, beaten);
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn open_at(a: &mut App, row: QuickRow) {
    a.apply(Action::QuickMenu);
    let mut path = vec![row];
    while let Some(parent) = path.last().and_then(|r| r.parent()) {
        path.push(parent);
    }
    for (depth, step) in path.iter().rev().enumerate() {
        if depth > 0 {
            press(a, Btn::A);
        }
        for _ in 0..step.position(&a.hidden_rows()) {
            press(a, Btn::Down);
        }
    }
    assert_eq!(a.quick_menu(), Some(row), "the bar never reached {row:?}");
}

fn page(a: &App) -> Vec<&'static str> {
    let rows = QuickRow::ACHIEVEMENTS[0].shown(&a.hidden_rows());
    rows.into_iter().map(QuickRow::label).collect()
}

fn answered(a: &mut App) {
    let end = Instant::now() + Duration::from_secs(5);
    while a.update_text().is_some_and(|(t, _)| t == "Signing in") {
        assert!(Instant::now() < end, "the site never answered");
        a.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn signing_in_asks_for_a_name_and_a_password_and_signing_out_forgets_them() {
    site();
    let (d, mut a) = booted();
    assert_eq!(page(&a), ["Sign In"]);
    open_at(&mut a, QuickRow::AchievementsSignIn);
    press(&mut a, Btn::A);
    assert_eq!(a.keyboard_for(), Some(&KeyboardFor::AchievementsUser));
    press(&mut a, Btn::Start);
    assert_eq!(a.keyboard_for(), Some(&KeyboardFor::AchievementsUser));
    press(&mut a, Btn::A);
    press(&mut a, Btn::Start);
    let password = KeyboardFor::AchievementsPassword { user: "q".into() };
    assert_eq!(a.keyboard_for(), Some(&password));
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    press(&mut a, Btn::Start);
    answered(&mut a);
    let title = a.update_text().map(|(title, _)| title);
    assert_eq!(title.as_deref(), Some("Could not sign in"));
    assert!(a.account().is_none());

    press(&mut a, Btn::B);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    press(&mut a, Btn::Start);
    press(&mut a, Btn::A);
    press(&mut a, Btn::Start);
    answered(&mut a);
    assert_eq!(a.update_text(), None);
    assert_eq!(a.account().map(|a| a.user.as_str()), Some("Player"));
    assert!(Account::load(d.path()).is_some());
    assert_eq!(page(&a), ["Account", "Sign Out"]);
    assert_eq!(a.quick_menu(), Some(QuickRow::AchievementsAccount));

    press(&mut a, Btn::Down);
    press(&mut a, Btn::A);
    assert!(a.account().is_none());
    assert!(Account::load(d.path()).is_none());
    assert_eq!(a.quick_menu(), Some(QuickRow::AchievementsSignIn));
}

#[test]
fn a_beaten_game_gets_its_gold_sticker() {
    let (d, _a) = booted();
    let mut a = common::app_playing_in(d.path(), "Emerald");
    let (tell, heard) = std::sync::mpsc::channel();
    a.set_achievement_news(Some(heard));
    assert!(!a.play_of(Platform::Gba, "Emerald").beaten);
    tell.send(slot::cheevos::watch::News::Beaten).unwrap();
    a.update(1.0 / 60.0);
    assert!(a.play_of(Platform::Gba, "Emerald").beaten);
}

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

fn tap(f: &mut Frontend, input: &mut Script, btn: Btn) {
    for event in [RawEvent::Down(btn), RawEvent::Up(btn)] {
        input.0.push_back(vec![event]);
        f.advance(input);
    }
}

fn settled(f: &mut Frontend, c: &mut Compositor, input: &mut Script) -> Vec<u8> {
    for _ in 0..8 {
        f.advance(input);
        f.compose(c);
        std::thread::sleep(Duration::from_millis(100));
    }
    c.read_frame()
}

/// How much of the cart is the red of the test's badges.
fn red(px: &[u8]) -> usize {
    let red = |p: &&[u8]| p[0] > 170 && p[1] < 60 && p[2] < 60;
    px.chunks_exact(4).filter(red).count()
}

#[test]
fn the_stickers_are_on_the_back_and_one_can_be_held_up() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    common::clocked(d.path());
    earn(d.path(), "Emerald", 9, &["One", "Two", "Three"]);
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    let front = red(&settled(&mut f, &mut c, &mut input));
    tap(&mut f, &mut input, Btn::B);
    let back = red(&settled(&mut f, &mut c, &mut input));
    assert!(back > front + 3 * 900, "{front} red before, {back} after");
    tap(&mut f, &mut input, Btn::Right);
    let held = red(&settled(&mut f, &mut c, &mut input));
    assert!(held > back + 3000, "{back} red before, {held} held up");
    tap(&mut f, &mut input, Btn::B);
    let again = red(&settled(&mut f, &mut c, &mut input));
    assert_eq!(again, front, "the front came back as it was");
}
