use crate::{Achievement, CoreMemory, Event, Request};

pub enum Client {}

impl Client {
    pub fn new(_host: Option<&str>) -> Option<Client> {
        None
    }
    /// # Safety
    /// Nothing is read.
    pub unsafe fn map(&mut self, _console: u32, _memory: &CoreMemory) -> usize {
        match *self {}
    }
    pub fn load(&mut self, _user: &str, _token: &str, _hash: &str) {}
    pub fn take_requests(&mut self) -> Vec<Request> {
        match *self {}
    }
    pub fn respond(&mut self, _id: u64, _status: i32, _body: &[u8]) {}
    pub fn take_events(&mut self) -> Vec<Event> {
        match *self {}
    }
    pub fn frame(&mut self) {}
    pub fn idle(&mut self) {}
    pub fn reset(&mut self) {}
    pub fn jumped(&mut self) {}
    pub fn loaded(&self) -> bool {
        match *self {}
    }
    pub fn read(&self, _address: u32, _out: &mut [u8]) -> usize {
        match *self {}
    }
    pub fn game(&self) -> Option<(u32, String)> {
        match *self {}
    }
    pub fn beaten(&self) -> bool {
        match *self {}
    }
    pub fn achievements(&mut self) -> Vec<Achievement> {
        match *self {}
    }
}

pub fn hash(_console: u32, _rom: &[u8]) -> Option<String> {
    None
}

pub fn login_post(_user: &str, _password: &str) -> Option<String> {
    None
}

pub fn award_post(
    _user: &str,
    _token: &str,
    _id: u32,
    _hash: &str,
    _seconds: u32,
) -> Option<String> {
    None
}
