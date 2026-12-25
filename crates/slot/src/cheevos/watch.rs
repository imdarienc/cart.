use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use slot_cheevos::{Client, Event, UNREACHED};
use slot_retro::{CoreMemory, RetroCore};
use slot_store::Platform;

use super::account::Account;
use super::record::{Record, Sticker};
use super::site::{self, Answer, Ask};

const RETRY: Duration = Duration::from_secs(30);
const RETRY_MAX: Duration = Duration::from_secs(300);

/// What the player is told about.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    Unlocked(Sticker),
    /// The site counts the game as beaten, and did not when it was last played here.
    Beaten,
    SignedOut,
}

/// The game to watch, and for whom.
pub struct Watched {
    pub root: PathBuf,
    /// Another site to ask in place of RetroAchievements, for tests.
    pub host: Option<String>,
    pub account: Account,
    pub platform: Platform,
    pub stem: String,
    pub rom: PathBuf,
}

/// Watches the running game for achievements. It lives on the emulator's thread, next to the
/// memory it reads.
pub struct Watcher {
    client: Client,
    console: u32,
    account: Account,
    ask: Sender<Ask>,
    answers: Receiver<Answer>,
    news: Sender<News>,
    memory: Option<CoreMemory>,
    hash: Option<String>,
    /// Whether the game has run a frame. Some cores have no memory to show before that, and the
    /// library drops the achievements it cannot read when the game is loaded.
    ran: bool,
    beaten: bool,
    unreached: bool,
    retry: Option<Instant>,
    wait: Duration,
}

impl Watcher {
    pub fn start(game: Watched) -> Option<(Watcher, Receiver<News>)> {
        let console = super::console(game.platform)?;
        let client = Client::new(game.host.as_deref())?;
        let last = Record::load(&game.root, game.platform, &game.stem);
        let (ask, answers) = site::start(
            game.root,
            game.host,
            game.account.clone(),
            game.platform,
            game.stem,
        )?;
        let rom = game.rom;
        ask.send(Ask::Hash { console, rom }).ok()?;
        let (news, heard) = channel();
        let watcher = Watcher {
            client,
            console,
            account: game.account,
            ask,
            answers,
            news,
            memory: None,
            hash: None,
            ran: false,
            beaten: last.is_some_and(|r| r.beaten),
            unreached: false,
            retry: None,
            wait: RETRY,
        };
        Some((watcher, heard))
    }

    /// Call it after every frame the game runs.
    pub fn frame(&mut self, core: &dyn RetroCore) {
        self.find_memory(core);
        if !std::mem::replace(&mut self.ran, true) {
            self.load();
        }
        self.errands();
        self.client.frame();
    }

    /// Call it while no frame runs.
    pub fn idle(&mut self, core: &dyn RetroCore) {
        self.find_memory(core);
        self.errands();
        self.client.idle();
    }

    fn find_memory(&mut self, core: &dyn RetroCore) {
        let memory = core.memory();
        if self.memory.as_ref() != Some(&memory) {
            // The pointers are the core's own, asked for just now. A core that moves its memory
            // is caught here before the library reads any of it.
            unsafe { self.client.map(self.console, &memory) };
            self.memory = Some(memory);
        }
    }

    pub fn reset(&mut self) {
        self.client.reset();
    }

    /// Call it when a save state or a rewind put the game at another moment.
    pub fn jumped(&mut self) {
        self.client.jumped();
    }

    fn errands(&mut self) {
        while let Ok(answer) = self.answers.try_recv() {
            match answer {
                Answer::Hash(hash) => {
                    self.hash = hash;
                    self.load();
                }
                Answer::Site { id, status, body } => {
                    self.unreached |= status == UNREACHED;
                    self.client.respond(id, status, &body);
                }
                Answer::SignedOut => {
                    let _ = self.news.send(News::SignedOut);
                }
            }
        }
        if self.retry.is_some_and(|at| Instant::now() >= at) {
            self.load();
        }
        for event in self.client.take_events() {
            match event {
                Event::Loaded => self.record(),
                Event::NotLoaded(why) => {
                    eprintln!("slot: achievements: {why}");
                    if self.unreached && self.retry.is_none() {
                        self.retry = Some(Instant::now() + self.wait);
                        self.wait = (self.wait * 2).min(RETRY_MAX);
                    }
                }
                Event::Unlocked(id) => {
                    self.record();
                    self.tell(id);
                }
            }
        }
        for request in self.client.take_requests() {
            let _ = self.ask.send(Ask::Site(request));
        }
    }

    fn load(&mut self) {
        self.retry = None;
        self.unreached = false;
        if let Some(hash) = self.hash.as_ref().filter(|_| self.ran) {
            self.client
                .load(&self.account.user, &self.account.token, hash);
        }
    }

    fn record(&mut self) {
        let Some((game, _)) = self.client.game() else {
            return;
        };
        let beaten = self.client.beaten();
        if beaten && !std::mem::replace(&mut self.beaten, beaten) {
            let _ = self.news.send(News::Beaten);
        }
        let record = Record::new(game, beaten, self.client.achievements());
        let _ = self.ask.send(Ask::Record(record));
    }

    fn tell(&mut self, id: u32) {
        let earned = self.client.achievements().into_iter();
        let earned = earned.filter(|a| a.id == id).collect();
        if let Some(sticker) = Record::new(0, false, earned).unlocked.pop() {
            let _ = self.news.send(News::Unlocked(sticker));
        }
    }
}
