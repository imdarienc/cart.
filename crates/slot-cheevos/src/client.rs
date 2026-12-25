use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::ptr;

use crate::{Achievement, CoreMemory, Descriptor, Event, Request, ABANDONED};

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

type TextFn = unsafe extern "C" fn(*mut c_void, *const c_char);
type RequestFn = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    *const c_char,
    *const c_char,
    *mut c_void,
    *mut c_void,
);
type LoadedFn = unsafe extern "C" fn(*mut c_void, c_int, *const c_char);
type UnlockedFn = unsafe extern "C" fn(*mut c_void, u32);
type AchievementFn = unsafe extern "C" fn(
    *mut c_void,
    u32,
    *const c_char,
    *const c_char,
    *const c_char,
    u32,
    c_int,
    i64,
    c_int,
);

extern "C" {
    fn cv_new(
        user: *mut c_void,
        host: *const c_char,
        on_request: RequestFn,
        on_loaded: LoadedFn,
        on_unlocked: UnlockedFn,
    ) -> *mut Raw;
    fn cv_free(cv: *mut Raw);
    fn cv_map(
        cv: *mut Raw,
        console: u32,
        descriptors: *const Descriptor,
        count: c_uint,
        memory: *const *mut u8,
        memory_size: *const usize,
    ) -> usize;
    fn cv_read(cv: *const Raw, address: u32, buffer: *mut u8, size: u32) -> u32;
    fn cv_load(cv: *mut Raw, user: *const c_char, token: *const c_char, hash: *const c_char);
    fn cv_hash(hash: *mut c_char, console: u32, rom: *const u8, size: usize) -> c_int;
    fn cv_respond(
        callback: *mut c_void,
        data: *mut c_void,
        status: c_int,
        body: *const c_char,
        size: usize,
    );
    fn cv_frame(cv: *mut Raw);
    fn cv_idle(cv: *mut Raw);
    fn cv_reset(cv: *mut Raw);
    fn cv_jumped(cv: *mut Raw);
    fn cv_loaded(cv: *const Raw) -> c_int;
    fn cv_game(cv: *const Raw, user: *mut c_void, title: TextFn) -> u32;
    fn cv_beaten(cv: *const Raw) -> c_int;
    fn cv_each(cv: *mut Raw, user: *mut c_void, each: AchievementFn);
    fn cv_login_request(
        user: *const c_char,
        password: *const c_char,
        out: *mut c_void,
        post: TextFn,
    ) -> c_int;
    fn cv_award_request(
        user: *const c_char,
        token: *const c_char,
        id: u32,
        hash: *const c_char,
        seconds: u32,
        out: *mut c_void,
        post: TextFn,
    ) -> c_int;
}

unsafe fn text(p: *const c_char) -> Option<String> {
    (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned())
}

unsafe extern "C" fn keep_text(out: *mut c_void, p: *const c_char) {
    *(out as *mut Option<String>) = text(p);
}

#[derive(Default)]
struct Inbox {
    next: u64,
    requests: Vec<Request>,
    waiting: HashMap<u64, (*mut c_void, *mut c_void)>,
    events: Vec<Event>,
}

unsafe extern "C" fn on_request(
    user: *mut c_void,
    url: *const c_char,
    post: *const c_char,
    content_type: *const c_char,
    callback: *mut c_void,
    data: *mut c_void,
) {
    let inbox = &mut *(user as *mut Inbox);
    inbox.next += 1;
    inbox.waiting.insert(inbox.next, (callback, data));
    inbox.requests.push(Request {
        id: inbox.next,
        url: text(url).unwrap_or_default(),
        post: text(post),
        content_type: text(content_type),
    });
}

unsafe extern "C" fn on_loaded(user: *mut c_void, result: c_int, message: *const c_char) {
    let inbox = &mut *(user as *mut Inbox);
    inbox.events.push(match result {
        0 => Event::Loaded,
        _ => Event::NotLoaded(text(message).unwrap_or_default()),
    });
}

unsafe extern "C" fn on_unlocked(user: *mut c_void, id: u32) {
    (*(user as *mut Inbox)).events.push(Event::Unlocked(id));
}

unsafe extern "C" fn on_achievement(
    user: *mut c_void,
    id: u32,
    title: *const c_char,
    description: *const c_char,
    badge: *const c_char,
    points: u32,
    unlocked: c_int,
    when: i64,
    _kind: c_int,
) {
    (*(user as *mut Vec<Achievement>)).push(Achievement {
        id,
        title: text(title).unwrap_or_default(),
        description: text(description).unwrap_or_default(),
        badge: text(badge).unwrap_or_default(),
        points,
        unlocked: (unlocked != 0).then_some(when),
    });
}

/// Watches one game at a time.
pub struct Client {
    raw: *mut Raw,
    /// Only reached through this pointer, which the C side also holds.
    inbox: *mut Inbox,
}

// The library is used from one thread at a time, whichever that is.
unsafe impl Send for Client {}

impl Client {
    pub fn new(host: Option<&str>) -> Option<Client> {
        let host = host.and_then(|h| CString::new(h).ok());
        let inbox = Box::into_raw(Box::<Inbox>::default());
        let raw = unsafe {
            cv_new(
                inbox as *mut c_void,
                host.as_ref().map_or(ptr::null(), |h| h.as_ptr()),
                on_request,
                on_loaded,
                on_unlocked,
            )
        };
        if raw.is_null() {
            drop(unsafe { Box::from_raw(inbox) });
            return None;
        }
        Some(Client { raw, inbox })
    }

    /// Tells the library where the console's memory is, and returns how many bytes of it were
    /// found.
    ///
    /// # Safety
    /// The pointers in `memory` have to stay good until the next call or until the client is
    /// dropped.
    pub unsafe fn map(&mut self, console: u32, memory: &CoreMemory) -> usize {
        let data = memory.regions.map(|r| r.ptr);
        let size = memory.regions.map(|r| r.len);
        cv_map(
            self.raw,
            console,
            memory.map.as_ptr(),
            memory.map.len() as c_uint,
            data.as_ptr(),
            size.as_ptr(),
        )
    }

    /// Reads the console's memory by the addresses the achievements use.
    pub fn read(&self, address: u32, out: &mut [u8]) -> usize {
        unsafe { cv_read(self.raw, address, out.as_mut_ptr(), out.len() as u32) as usize }
    }

    /// Signs in and fetches the achievements of the game with this hash.
    pub fn load(&mut self, user: &str, token: &str, hash: &str) {
        let (Ok(user), Ok(token), Ok(hash)) =
            (CString::new(user), CString::new(token), CString::new(hash))
        else {
            return;
        };
        unsafe { cv_load(self.raw, user.as_ptr(), token.as_ptr(), hash.as_ptr()) }
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(unsafe { &mut (*self.inbox).requests })
    }

    pub fn respond(&mut self, id: u64, status: i32, body: &[u8]) {
        let waiting = unsafe { (*self.inbox).waiting.remove(&id) };
        let Some((callback, data)) = waiting else {
            return;
        };
        // The library reads the body as text that ends in a nul.
        let mut body = body.to_vec();
        let len = body.len();
        body.push(0);
        unsafe { cv_respond(callback, data, status, body.as_ptr() as *const c_char, len) }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(unsafe { &mut (*self.inbox).events })
    }

    /// Checks every achievement. Call it once after each frame the game runs.
    pub fn frame(&mut self) {
        unsafe { cv_frame(self.raw) }
    }

    /// Keeps the client's own errands going while no frame runs.
    pub fn idle(&mut self) {
        unsafe { cv_idle(self.raw) }
    }

    pub fn reset(&mut self) {
        unsafe { cv_reset(self.raw) }
    }

    /// Call it when a save state or a rewind put the game at another moment.
    pub fn jumped(&mut self) {
        unsafe { cv_jumped(self.raw) }
    }

    pub fn loaded(&self) -> bool {
        unsafe { cv_loaded(self.raw) != 0 }
    }

    pub fn game(&self) -> Option<(u32, String)> {
        let mut title: Option<String> = None;
        let id = unsafe { cv_game(self.raw, &raw mut title as *mut c_void, keep_text) };
        (id != 0).then(|| (id, title.unwrap_or_default()))
    }

    pub fn beaten(&self) -> bool {
        unsafe { cv_beaten(self.raw) != 0 }
    }

    pub fn achievements(&mut self) -> Vec<Achievement> {
        let mut out: Vec<Achievement> = Vec::new();
        unsafe { cv_each(self.raw, &raw mut out as *mut c_void, on_achievement) };
        out
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Each unanswered question holds memory that only its answer frees, and an answer can ask
        // another.
        loop {
            let ids: Vec<u64> = unsafe { (*self.inbox).waiting.keys().copied().collect() };
            if ids.is_empty() {
                break;
            }
            for id in ids {
                self.respond(id, ABANDONED, &[]);
            }
        }
        unsafe {
            cv_free(self.raw);
            drop(Box::from_raw(self.inbox));
        }
    }
}

/// The name the site knows a game by, made from the game itself.
pub fn hash(console: u32, rom: &[u8]) -> Option<String> {
    let mut out = [0u8; 33];
    let found = unsafe {
        cv_hash(
            out.as_mut_ptr() as *mut c_char,
            console,
            rom.as_ptr(),
            rom.len(),
        )
    };
    let text = CStr::from_bytes_until_nul(&out).ok()?.to_str().ok()?;
    (found != 0).then(|| text.to_string())
}

/// What to post to sign in with a password.
pub fn login_post(user: &str, password: &str) -> Option<String> {
    let (user, password) = (CString::new(user).ok()?, CString::new(password).ok()?);
    let mut post: Option<String> = None;
    let out = &raw mut post as *mut c_void;
    let ok = unsafe { cv_login_request(user.as_ptr(), password.as_ptr(), out, keep_text) };
    (ok == 0).then_some(post).flatten()
}

/// What to post for an achievement that was earned `seconds` ago.
pub fn award_post(user: &str, token: &str, id: u32, hash: &str, seconds: u32) -> Option<String> {
    let user = CString::new(user).ok()?;
    let token = CString::new(token).ok()?;
    let hash = CString::new(hash).ok()?;
    let mut post: Option<String> = None;
    let ok = unsafe {
        cv_award_request(
            user.as_ptr(),
            token.as_ptr(),
            id,
            hash.as_ptr(),
            seconds,
            &raw mut post as *mut c_void,
            keep_text,
        )
    };
    (ok == 0).then_some(post).flatten()
}
