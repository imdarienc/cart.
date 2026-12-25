#[path = "common/site.rs"]
mod site;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use site::{field, FakeSite, TOKEN};
use slot::audio::{AudioSink, StubSink};
use slot::cheevos::account::Account;
use slot::cheevos::record::{badge_path, Record};
use slot::cheevos::site::{sign_in, SignInFail, UNSENT};
use slot::cheevos::watch::{News, Watched, Watcher};
use slot::emu::{EmuHandle, Speed};
use slot_retro::{AvInfo, ButtonMask, CoreError, CoreMemory, MockCore, Region, RetroCore};
use slot_store::Platform;

/// The NES's memory at 0x10 is 5, and at 0x11 is 7.
const FIVE: (u32, &str, &str) = (1, "Five", "0xH0010=5");
const SEVEN: (u32, &str, &str) = (2, "Seven", "0xH0011=7");

/// A core whose memory the test writes: `ram[0x10]` follows `dial`.
struct Ram {
    inner: MockCore,
    ram: Box<[u8; 0x800]>,
    dial: Arc<AtomicU8>,
}

impl Ram {
    fn new() -> (Ram, Arc<AtomicU8>) {
        let dial = Arc::new(AtomicU8::new(0));
        let core = Ram {
            inner: MockCore::new(),
            ram: Box::new([0; 0x800]),
            dial: dial.clone(),
        };
        (core, dial)
    }
}

impl RetroCore for Ram {
    fn load(&mut self, rom: &Path) -> Result<(), CoreError> {
        self.inner.load(rom)
    }
    fn run_frame(&mut self, input: ButtonMask) {
        self.ram[0x10] = self.dial.load(Ordering::Relaxed);
        self.inner.run_frame(input);
    }
    fn video_xrgb8888(&self) -> &[u8] {
        self.inner.video_xrgb8888()
    }
    fn take_audio(&mut self) -> Vec<i16> {
        self.inner.take_audio()
    }
    fn serialize(&mut self) -> Result<Vec<u8>, CoreError> {
        self.inner.serialize()
    }
    fn unserialize(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.inner.unserialize(data)
    }
    fn save_ram(&self) -> Option<Vec<u8>> {
        None
    }
    fn load_save_ram(&mut self, _data: &[u8]) -> Result<(), CoreError> {
        Ok(())
    }
    fn memory(&self) -> CoreMemory {
        let mut memory = CoreMemory::default();
        memory.regions[2] = Region {
            ptr: self.ram.as_ptr() as *mut u8,
            len: self.ram.len(),
        };
        memory
    }
    fn av_info(&self) -> AvInfo {
        self.inner.av_info()
    }
}

struct Card {
    dir: tempfile::TempDir,
    host: String,
}

impl Card {
    fn new(site: &FakeSite) -> Card {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("game.nes"), b"not much of a game").unwrap();
        Card {
            dir,
            host: site.host.clone(),
        }
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn watch(&self) -> (Watcher, Receiver<News>) {
        Watcher::start(Watched {
            root: self.root().to_path_buf(),
            host: Some(self.host.clone()),
            account: Account {
                user: "Player".into(),
                token: TOKEN.into(),
            },
            platform: Platform::Nes,
            stem: "game".into(),
            rom: self.root().join("game.nes"),
        })
        .expect("nothing watches the game")
    }

    fn record(&self) -> Option<Record> {
        Record::load(self.root(), Platform::Nes, "game")
    }

    fn earned(&self) -> Vec<u32> {
        let record = self.record().unwrap_or_default();
        record.unlocked.iter().map(|s| s.id).collect()
    }
}

/// Runs frames until something is so.
fn run_until(watcher: &mut Watcher, core: &mut Ram, what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < end, "never saw {what}");
        core.run_frame(ButtonMask(0));
        watcher.frame(core);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < end, "never saw {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_earned_achievement_is_told_sent_and_kept_with_its_picture() {
    let site = FakeSite::start(&[FIVE, SEVEN]);
    let card = Card::new(&site);
    let (mut watcher, news) = card.watch();
    let (mut core, dial) = Ram::new();
    run_until(&mut watcher, &mut core, "the game", || {
        card.record().is_some()
    });
    let record = card.record().unwrap();
    assert_eq!(
        (record.game, record.total, record.unlocked.len()),
        (77, 2, 0)
    );

    dial.store(5, Ordering::Relaxed);
    run_until(&mut watcher, &mut core, "the unlock", || {
        site.earned() == [1]
    });
    let Ok(News::Unlocked(sticker)) = news.try_recv() else {
        panic!("the player was not told");
    };
    assert_eq!((sticker.id, sticker.title.as_str()), (1, "Five"));
    assert_eq!(sticker.badge, "00001");
    run_until(&mut watcher, &mut core, "the badge", || {
        badge_path(card.root(), "00001").unwrap().exists()
    });
    assert_eq!(card.earned(), [1]);
    assert!(
        !card.root().join(UNSENT).exists(),
        "nothing is left to send"
    );
    let award = &site.forms("awardachievement")[0];
    assert_eq!(field(award, "h"), "0", "only casual unlocks are asked for");
}

#[test]
fn what_is_earned_without_the_site_is_kept_and_sent_later() {
    let site = FakeSite::start(&[FIVE, SEVEN]);
    let card = Card::new(&site);
    let (mut core, dial) = Ram::new();
    {
        let (mut watcher, _news) = card.watch();
        run_until(&mut watcher, &mut core, "the game", || {
            card.record().is_some()
        });
    }

    site.set_down(true);
    dial.store(0, Ordering::Relaxed);
    {
        let (mut watcher, news) = card.watch();
        let mut told = 0;
        for _ in 0..400 {
            core.run_frame(ButtonMask(0));
            watcher.frame(&core);
            std::thread::sleep(Duration::from_millis(1));
        }
        dial.store(5, Ordering::Relaxed);
        run_until(&mut watcher, &mut core, "the unlock", || {
            told += news.try_iter().count();
            told == 1
        });
        wait_for("the unlock on the card", || {
            card.root().join(UNSENT).exists() && card.earned() == [1]
        });
    }
    assert!(site.earned().is_empty());

    // Played again, still without the site: it is not earned a second time.
    dial.store(0, Ordering::Relaxed);
    {
        let (mut watcher, news) = card.watch();
        for frame in 0..400 {
            dial.store(if frame < 300 { 0 } else { 5 }, Ordering::Relaxed);
            core.run_frame(ButtonMask(0));
            watcher.frame(&core);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(news.try_iter().count(), 0, "it was earned twice");
        assert_eq!(card.earned(), [1]);
    }

    // An hour passes before there is a network again.
    let unsent = card.root().join(UNSENT);
    let mut waiting: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&unsent).unwrap()).unwrap();
    let at = waiting[0]["at"].as_i64().unwrap();
    waiting[0]["at"] = (at - 3600).into();
    std::fs::write(&unsent, waiting.to_string()).unwrap();
    site.set_down(false);
    let (mut watcher, _news) = card.watch();
    run_until(&mut watcher, &mut core, "the unlock at the site", || {
        site.earned() == [1]
    });
    wait_for("an empty outbox", || !card.root().join(UNSENT).exists());
    let award = &site.forms("awardachievement")[0];
    let ago: i64 = field(award, "o").parse().unwrap();
    assert!((3600..3700).contains(&ago), "the site heard {ago} s ago");
}

#[test]
fn a_rewind_does_not_earn_anything_and_a_reset_starts_over() {
    let site = FakeSite::start(&[(3, "Held", "0xH0010=5.50.")]);
    let card = Card::new(&site);
    let (mut watcher, news) = card.watch();
    let (mut core, dial) = Ram::new();
    run_until(&mut watcher, &mut core, "the game", || {
        card.record().is_some()
    });
    dial.store(5, Ordering::Relaxed);
    for back in [Watcher::jumped, Watcher::reset] {
        for _ in 0..40 {
            core.run_frame(ButtonMask(0));
            watcher.frame(&core);
        }
        back(&mut watcher);
    }
    assert_eq!(
        news.try_iter().count(),
        0,
        "the frames before the jump counted"
    );
    for _ in 0..60 {
        core.run_frame(ButtonMask(0));
        watcher.frame(&core);
    }
    let told = news.try_iter().filter(|n| matches!(n, News::Unlocked(_)));
    assert_eq!(told.count(), 1);
}

#[test]
fn the_player_hears_when_the_site_no_longer_knows_them() {
    let site = FakeSite::start(&[FIVE]);
    site.said.lock().unwrap().expired = true;
    let card = Card::new(&site);
    let (mut watcher, news) = card.watch();
    let (mut core, _) = Ram::new();
    run_until(&mut watcher, &mut core, "the news", || {
        news.try_recv() == Ok(News::SignedOut)
    });
}

#[test]
fn signing_in_keeps_the_token_and_never_the_password() {
    let site = FakeSite::start(&[]);
    let host = || Some(site.host.clone());
    assert_eq!(
        sign_in(host(), "player", "wrong").err(),
        Some(SignInFail::Refused)
    );
    let account = sign_in(host(), "player", "right").ok().unwrap();
    let dir = tempfile::tempdir().unwrap();
    account.save(dir.path()).unwrap();
    let conf = std::fs::read_to_string(dir.path().join("Config/achievements.conf")).unwrap();
    assert_eq!(conf, "user=Player\ntoken=a-token\n");
    assert!(Account::load(dir.path()) == Some(account));
    Account::forget(dir.path());
    assert!(Account::load(dir.path()).is_none());
    site.set_down(true);
    assert_eq!(
        sign_in(host(), "player", "right").err(),
        Some(SignInFail::Offline)
    );
}

#[test]
fn a_badge_named_like_a_path_is_not_taken() {
    let root = PathBuf::from("/card");
    assert!(badge_path(&root, "../../Config/romm").is_none());
    assert!(badge_path(&root, "").is_none());
    assert!(badge_path(&root, "12345_lock").is_some());
}

#[test]
fn a_game_on_the_emulators_thread_earns_too() {
    let site = FakeSite::start(&[FIVE]);
    let card = Card::new(&site);
    let (core, dial) = Ram::new();
    let mut sink = StubSink::new();
    sink.open(32_768).unwrap();
    let ring = sink.ring();
    std::thread::spawn(move || loop {
        sink.device_drain();
        std::thread::sleep(Duration::from_millis(2));
    });
    let rom = card.root().join("game.nes");
    let emu = EmuHandle::spawn(Box::new(core), rom, ring, None, None);
    let (watcher, news) = card.watch();
    emu.watch(watcher);
    // Its cart is still going in, and the core may have no memory to show yet.
    emu.set_speed(Speed::Paused);
    std::thread::sleep(Duration::from_millis(150));
    assert!(card.record().is_none(), "the game was loaded unseen");
    emu.set_speed(Speed::Normal);
    wait_for("the game", || card.record().is_some());
    std::thread::sleep(Duration::from_millis(100));
    dial.store(5, Ordering::Relaxed);
    wait_for("the unlock", || news.try_recv().is_ok());
    drop(emu);
    wait_for("the site", || site.earned() == [1]);
}

#[test]
fn beating_the_game_is_told_once() {
    let site = FakeSite::start(&[FIVE, (3, "The End", "0xH0010=9")]);
    let card = Card::new(&site);
    let (mut core, dial) = Ram::new();
    let beaten = |news: &Receiver<News>| news.try_iter().filter(|n| *n == News::Beaten).count();
    {
        let (mut watcher, news) = card.watch();
        run_until(&mut watcher, &mut core, "the game", || {
            card.record().is_some()
        });
        assert_eq!(beaten(&news), 0);
        dial.store(9, Ordering::Relaxed);
        run_until(&mut watcher, &mut core, "the unlock", || {
            site.earned() == [3] && card.record().is_some_and(|r| r.beaten)
        });
        assert_eq!(beaten(&news), 1);
    }
    dial.store(0, Ordering::Relaxed);
    let (mut watcher, news) = card.watch();
    for _ in 0..300 {
        core.run_frame(ButtonMask(0));
        watcher.frame(&core);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(beaten(&news), 0, "a sticker taken off would come back");
}
