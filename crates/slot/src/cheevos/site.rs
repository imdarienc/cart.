use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use slot_cheevos::{Request, UNREACHED};
use slot_store::Platform;

use super::account::Account;
use super::record::{badge_path, Record};

/// What the site last said about the games played, so that they can be played without it.
pub const CACHE: &str = "Cache/achievements";
/// What was earned and has not reached the site yet.
pub const UNSENT: &str = "Achievements/unsent.json";

const MEDIA: &str = "https://media.retroachievements.org";
const DOREQUEST: &str = "https://retroachievements.org/dorequest.php";
const TIMEOUT: Duration = Duration::from_secs(10);
const REPLY_LIMIT: u64 = 16 * 1024 * 1024;
const BADGE_LIMIT: u64 = 1024 * 1024;
/// How long a site that did not answer is left alone, the first time and at the most.
const QUIET: Duration = Duration::from_secs(30);
const QUIET_MAX: Duration = Duration::from_secs(300);

pub enum Ask {
    /// The game's hash. Reading and hashing a big one takes too long for the thread that runs it.
    Hash {
        console: u32,
        rom: PathBuf,
    },
    Site(Request),
    Record(Record),
}

pub enum Answer {
    Hash(Option<String>),
    Site {
        id: u64,
        status: i32,
        body: Vec<u8>,
    },
    /// The site no longer takes the token.
    SignedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInFail {
    Offline,
    Refused,
}

/// Something earned that the site does not have yet.
#[derive(Debug, Clone, PartialEq)]
struct Unsent {
    user: String,
    id: u32,
    hash: String,
    /// Seconds since 1970.
    at: i64,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The value of a key in a form as the library writes it.
fn field<'a>(post: &'a str, key: &str) -> Option<&'a str> {
    let mut pairs = post.split('&').filter_map(|pair| pair.split_once('='));
    pairs.find(|(k, _)| *k == key).map(|(_, v)| v)
}

/// The file with what is still to be sent. The thread of a game that was just taken out can still
/// be writing to it when the next one starts.
struct Outbox<'a> {
    root: &'a Path,
    _lock: MutexGuard<'static, ()>,
}

impl<'a> Outbox<'a> {
    fn open(root: &'a Path) -> Self {
        static LOCK: Mutex<()> = Mutex::new(());
        Outbox {
            root,
            _lock: LOCK.lock().unwrap_or_else(|e| e.into_inner()),
        }
    }

    fn all(&self) -> Vec<Unsent> {
        let bytes = fs::read(self.root.join(UNSENT)).unwrap_or_default();
        let v: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let entries = v.as_array().into_iter().flatten();
        entries
            .filter_map(|e| {
                Some(Unsent {
                    user: e["user"].as_str()?.to_string(),
                    id: e["id"].as_u64()? as u32,
                    hash: e["hash"].as_str()?.to_string(),
                    at: e["at"].as_i64()?,
                })
            })
            .collect()
    }

    fn write(&self, unsent: &[Unsent]) {
        let path = self.root.join(UNSENT);
        if unsent.is_empty() {
            let _ = fs::remove_file(path);
            return;
        }
        let entries: Vec<Value> = unsent
            .iter()
            .map(|e| json!({"user": e.user, "id": e.id, "hash": e.hash, "at": e.at}))
            .collect();
        write(&path, Value::Array(entries).to_string().as_bytes());
    }

    fn add(&self, one: Unsent) {
        let mut all = self.all();
        if !all.iter().any(|e| e.user == one.user && e.id == one.id) {
            all.push(one);
            self.write(&all);
        }
    }

    fn remove(&self, one: &Unsent) {
        let mut all = self.all();
        all.retain(|e| e != one);
        self.write(&all);
    }
}

fn write(path: &Path, bytes: &[u8]) {
    let made = path.parent().map_or(Ok(()), fs::create_dir_all);
    if let Err(e) = made.and_then(|()| slot_store::atomic_write(path, bytes)) {
        eprintln!("slot: achievements: {}: {e}", path.display());
    }
}

/// The site, or the one standing in for it.
#[derive(Clone)]
struct Http {
    agent: ureq::Agent,
    host: Option<String>,
}

impl Http {
    fn new(host: Option<String>) -> Http {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .user_agent(format!(
                "cart/{} rcheevos/12.5.0",
                crate::build_info::Build::current().version
            ))
            .build()
            .into();
        Http { agent, host }
    }

    fn dorequest(&self) -> String {
        match &self.host {
            Some(host) => format!("{host}/dorequest.php"),
            None => DOREQUEST.into(),
        }
    }

    /// What the site says to a form. None when it was not the site that answered, which is also
    /// what a network with a page to sign in on looks like, or when it is having trouble.
    fn post(&self, url: &str, form: &str) -> Option<(i32, Value, Vec<u8>)> {
        let response = self
            .agent
            .post(url)
            .content_type("application/x-www-form-urlencoded")
            .send(form)
            .ok()?;
        let status = response.status().as_u16();
        if status == 429 || status >= 500 {
            return None;
        }
        let body = read(response, REPLY_LIMIT)?;
        let v: Value = serde_json::from_slice(&body).ok()?;
        v.is_object().then_some((i32::from(status), v, body))
    }

    fn badge(&self, name: &str) -> Option<(u16, Vec<u8>)> {
        let media = self.host.as_deref().unwrap_or(MEDIA);
        let url = format!("{media}/Badge/{name}.png");
        let response = self.agent.get(url).call().ok()?;
        let status = response.status().as_u16();
        Some((status, read(response, BADGE_LIMIT)?))
    }
}

fn read(response: ureq::http::Response<ureq::Body>, limit: u64) -> Option<Vec<u8>> {
    let body = response.into_body().into_with_config().limit(limit);
    body.read_to_vec().ok()
}

fn accepted(reply: &Value) -> bool {
    reply["Success"].as_bool() == Some(true)
}

fn bad_token(status: i32, reply: &Value) -> bool {
    let code = reply["Code"].as_str().unwrap_or_default();
    !accepted(reply)
        && (status == 401
            || matches!(
                code,
                "invalid_credentials" | "expired_token" | "access_denied"
            ))
}

pub fn sign_in(host: Option<String>, user: &str, password: &str) -> Result<Account, SignInFail> {
    let http = Http::new(host);
    let form = slot_cheevos::login_post(user, password).ok_or(SignInFail::Refused)?;
    let (_, reply, _) = http
        .post(&http.dorequest(), &form)
        .ok_or(SignInFail::Offline)?;
    let text = |key: &str| reply[key].as_str().filter(|v| !v.is_empty());
    match (accepted(&reply), text("User"), text("Token")) {
        (true, Some(user), Some(token)) => Ok(Account {
            user: user.into(),
            token: token.into(),
        }),
        _ => Err(SignInFail::Refused),
    }
}

/// Does the asking for one game, on its own thread. It ends by itself once the game is gone and
/// what was earned in it has been sent or could not be.
pub fn start(
    root: PathBuf,
    host: Option<String>,
    account: Account,
    platform: Platform,
    stem: String,
) -> Option<(Sender<Ask>, Receiver<Answer>)> {
    let (ask, asked) = channel();
    let (answer, answers) = channel();
    let clerk = Clerk {
        root,
        http: Http::new(host),
        account,
        platform,
        stem,
        answer,
        session: None,
        quiet: None,
        wait: QUIET,
        flush: true,
        badges: VecDeque::new(),
    };
    std::thread::Builder::new()
        .name("slot-cheevos".into())
        .spawn(move || clerk.run(asked))
        .ok()?;
    Some((ask, answers))
}

struct Clerk {
    root: PathBuf,
    http: Http,
    account: Account,
    platform: Platform,
    stem: String,
    answer: Sender<Answer>,
    /// The file with the answer to this game's last session.
    session: Option<PathBuf>,
    /// The site did not answer, and is not asked again before this.
    quiet: Option<Instant>,
    wait: Duration,
    /// Whether something may be waiting to be sent.
    flush: bool,
    badges: VecDeque<String>,
}

impl Clerk {
    fn run(mut self, asked: Receiver<Ask>) {
        loop {
            let chores = self.flush || !self.badges.is_empty();
            let wait = match (chores, self.quiet) {
                (true, Some(until)) => until.saturating_duration_since(Instant::now()),
                (true, None) => Duration::ZERO,
                (false, _) => Duration::from_secs(3600),
            };
            match asked.recv_timeout(wait) {
                Ok(ask) => self.serve(ask),
                Err(RecvTimeoutError::Timeout) => self.chore(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        while !self.is_quiet() && (self.flush || !self.badges.is_empty()) {
            self.chore();
        }
    }

    fn is_quiet(&self) -> bool {
        self.quiet.is_some_and(|until| Instant::now() < until)
    }

    fn chore(&mut self) {
        if self.is_quiet() {
            return;
        }
        if self.flush {
            self.send_unsent();
        } else if let Some(badge) = self.badges.pop_front() {
            self.fetch_badge(badge);
        }
    }

    fn serve(&mut self, ask: Ask) {
        match ask {
            Ask::Hash { console, rom } => {
                let hash = fs::read(rom)
                    .ok()
                    .and_then(|rom| slot_cheevos::hash(console, &rom));
                let _ = self.answer.send(Answer::Hash(hash));
            }
            Ask::Site(request) => {
                let (status, body) = self.ask(&request).unwrap_or((UNREACHED, Vec::new()));
                let _ = self.answer.send(Answer::Site {
                    id: request.id,
                    status,
                    body,
                });
            }
            Ask::Record(record) => {
                if let Err(e) = record.save(&self.root, self.platform, &self.stem) {
                    eprintln!("slot: achievements: {}: {e}", self.stem);
                }
                self.badges = record
                    .unlocked
                    .into_iter()
                    .map(|s| s.badge)
                    .filter(|b| badge_path(&self.root, b).is_some_and(|p| !p.exists()))
                    .collect();
            }
        }
    }

    fn post(&mut self, url: &str, form: &str) -> Option<(i32, Value, Vec<u8>)> {
        if self.is_quiet() {
            return None;
        }
        let reply = self.http.post(url, form);
        self.heard(reply.is_some());
        reply
    }

    fn heard(&mut self, yes: bool) {
        if yes {
            self.quiet = None;
            self.wait = QUIET;
        } else {
            self.quiet = Some(Instant::now() + self.wait);
            self.wait = (self.wait * 2).min(QUIET_MAX);
        }
    }

    /// Answers the library. Without the site it hears what the site said last time, so that a game
    /// played once with Wi-Fi can be played anywhere.
    fn ask(&mut self, request: &Request) -> Option<(i32, Vec<u8>)> {
        let form = request.post.as_deref().unwrap_or_default();
        match field(form, "r") {
            Some("login2") => {
                let Some((status, reply, body)) = self.post(&request.url, form) else {
                    let known = json!({
                        "Success": true,
                        "User": self.account.user,
                        "Token": self.account.token,
                    });
                    return Some((200, known.to_string().into_bytes()));
                };
                if bad_token(status, &reply) {
                    let _ = self.answer.send(Answer::SignedOut);
                }
                Some((status, body))
            }
            Some("achievementsets") => {
                let file = self.cached("game", field(form, "m")?)?;
                self.post_or_last(&request.url, form, &file)
            }
            Some("startsession") => {
                let file = self.cached("session", field(form, "g")?)?;
                let (status, body) = self.post_or_last(&request.url, form, &file)?;
                self.session = Some(file);
                Some((status, self.with_unsent(body)))
            }
            Some("awardachievement") => {
                self.earned(form);
                // The outbox takes it from here, so as far as the library goes it is done.
                Some((200, json!({"Success": true}).to_string().into_bytes()))
            }
            _ => {
                let (status, _, body) = self.post(&request.url, form)?;
                Some((status, body))
            }
        }
    }

    fn cached(&self, what: &str, key: &str) -> Option<PathBuf> {
        let plain = !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric());
        plain.then(|| self.root.join(CACHE).join(format!("{what}-{key}.json")))
    }

    fn post_or_last(&mut self, url: &str, form: &str, file: &Path) -> Option<(i32, Vec<u8>)> {
        match self.post(url, form) {
            Some((status, reply, body)) => {
                if status == 200 && accepted(&reply) {
                    write(file, &body);
                }
                Some((status, body))
            }
            None => Some((200, fs::read(file).ok()?)),
        }
    }

    /// The session with what the site has not heard about yet, or it would be earned twice.
    fn with_unsent(&self, body: Vec<u8>) -> Vec<u8> {
        let mine: Vec<Unsent> = Outbox::open(&self.root)
            .all()
            .into_iter()
            .filter(|e| e.user == self.account.user)
            .collect();
        with_unlocks(body, &mine)
    }

    fn earned(&mut self, form: &str) {
        let Some(id) = field(form, "a").and_then(|v| v.parse().ok()) else {
            return;
        };
        let one = Unsent {
            user: self.account.user.clone(),
            id,
            hash: field(form, "m").unwrap_or_default().to_string(),
            at: now(),
        };
        if let Some(file) = &self.session {
            if let Ok(body) = fs::read(file) {
                write(file, &with_unlocks(body, std::slice::from_ref(&one)));
            }
        }
        Outbox::open(&self.root).add(one);
        self.flush = true;
    }

    fn send_unsent(&mut self) {
        let mine: Vec<Unsent> = Outbox::open(&self.root).all();
        let Account { user, token } = self.account.clone();
        for one in mine.iter().filter(|e| e.user == user) {
            let ago = (now() - one.at).max(0) as u32;
            let Some(form) = slot_cheevos::award_post(&user, &token, one.id, &one.hash, ago) else {
                continue;
            };
            let Some((status, reply, _)) = self.post(&self.http.dorequest(), &form) else {
                return;
            };
            if bad_token(status, &reply) {
                let _ = self.answer.send(Answer::SignedOut);
                break;
            }
            if !accepted(&reply) {
                let why = reply["Error"].as_str().unwrap_or_default();
                eprintln!("slot: achievements: {} was not taken: {why}", one.id);
            }
            Outbox::open(&self.root).remove(one);
        }
        self.flush = false;
    }

    fn fetch_badge(&mut self, badge: String) {
        let Some(path) = badge_path(&self.root, &badge) else {
            return;
        };
        let reply = self.http.badge(&badge);
        self.heard(reply.is_some());
        match reply {
            Some((200, png)) if slot_ui::decode_png_bytes(&png).is_some() => write(&path, &png),
            Some(_) => {}
            None => self.badges.push_front(badge),
        }
    }
}

fn with_unlocks(body: Vec<u8>, more: &[Unsent]) -> Vec<u8> {
    let Ok(mut v) = serde_json::from_slice::<Value>(&body) else {
        return body;
    };
    if more.is_empty() || !accepted(&v) {
        return body;
    }
    if !v["Unlocks"].is_array() {
        v["Unlocks"] = json!([]);
    }
    if let Some(unlocks) = v["Unlocks"].as_array_mut() {
        for one in more {
            if !unlocks.iter().any(|u| u["ID"] == one.id) {
                unlocks.push(json!({"ID": one.id, "When": one.at}));
            }
        }
    }
    v.to_string().into_bytes()
}
