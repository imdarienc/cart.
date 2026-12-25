//! A stand-in for RetroAchievements that knows one game.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

pub const TOKEN: &str = "a-token";

#[derive(Default)]
pub struct Said {
    /// The forms that were posted, in order.
    pub forms: Vec<String>,
    /// The achievements the site has for the player.
    pub earned: Vec<u32>,
    /// Closes every connection without a word, as a dead network would.
    pub down: bool,
    /// No longer takes the token.
    pub expired: bool,
}

pub struct FakeSite {
    pub host: String,
    pub said: Arc<Mutex<Said>>,
}

impl FakeSite {
    /// `achievements` are an id, a title and the condition in the site's own notation. Earning
    /// one titled "The End" beats the game.
    pub fn start(achievements: &[(u32, &str, &str)]) -> FakeSite {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = format!("http://{}", listener.local_addr().unwrap());
        let said = Arc::new(Mutex::new(Said::default()));
        let list: Vec<Value> = achievements
            .iter()
            .map(|(id, title, when)| {
                let kind = match *title {
                    "The End" => "win_condition",
                    _ => "",
                };
                json!({
                    "ID": id, "Title": title, "Description": format!("About {title}"), "Flags": 3,
                    "Points": 5, "MemAddr": when, "Author": "someone",
                    "BadgeName": format!("{id:05}"), "Created": 1, "Modified": 1, "Type": kind,
                })
            })
            .collect();
        let game = json!({
            "Success": true, "GameId": 77, "Title": "A Game", "ConsoleId": 7,
            "ImageIconUrl": "http://localhost/a.png", "RichPresenceGameId": 77,
            "RichPresencePatch": "",
            "Sets": [{
                "AchievementSetId": 1, "GameId": 77, "Title": null, "Type": "core",
                "ImageIconUrl": "http://localhost/a.png", "Achievements": list, "Leaderboards": [],
            }],
        });
        let heard = said.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (heard, game) = (heard.clone(), game.clone());
                std::thread::spawn(move || answer(stream, &heard, &game));
            }
        });
        FakeSite { host, said }
    }

    pub fn set_down(&self, down: bool) {
        self.said.lock().unwrap().down = down;
    }

    pub fn earned(&self) -> Vec<u32> {
        self.said.lock().unwrap().earned.clone()
    }

    pub fn forms(&self, kind: &str) -> Vec<String> {
        let said = self.said.lock().unwrap();
        let start = format!("r={kind}&");
        let mine = said.forms.iter().filter(|f| f.starts_with(&start));
        mine.cloned().collect()
    }
}

pub fn field<'a>(form: &'a str, key: &str) -> &'a str {
    form.split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == key)
        .map_or("", |(_, v)| v)
}

fn answer(mut stream: TcpStream, said: &Mutex<Said>, game: &Value) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = n.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let form = String::from_utf8(body).unwrap();
    let mut said = said.lock().unwrap();
    if said.down {
        return;
    }
    let (status, kind, out) = if first.starts_with("GET /Badge/") {
        ("200 OK", "image/png", badge())
    } else {
        said.forms.push(form.clone());
        let (status, v) = reply(&mut said, &form, game);
        (status, "application/json", v.to_string().into_bytes())
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        out.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&out);
}

fn reply(said: &mut Said, form: &str, game: &Value) -> (&'static str, Value) {
    let refused = json!({
        "Success": false, "Status": 401, "Code": "invalid_credentials",
        "Error": "Invalid user/password combination. Please try again.",
    });
    let kind = field(form, "r");
    let known = match kind {
        "login2" if form.contains("&p=") => ["right", "q"].contains(&field(form, "p")),
        _ => field(form, "t") == TOKEN && !said.expired,
    };
    if !known {
        return ("401 Unauthorized", refused);
    }
    let v = match kind {
        "login2" => json!({
            "Success": true, "User": "Player", "Token": TOKEN, "Score": 0, "SoftcoreScore": 0,
        }),
        "achievementsets" => game.clone(),
        "startsession" => {
            let unlocks: Vec<Value> = said
                .earned
                .iter()
                .map(|id| json!({"ID": id, "When": 1000}))
                .collect();
            json!({"Success": true, "Unlocks": unlocks, "HardcoreUnlocks": [], "ServerNow": 2000})
        }
        "awardachievement" => {
            let id: u32 = field(form, "a").parse().unwrap();
            if said.earned.contains(&id) {
                let why = "User already has this achievement awarded.";
                json!({"Success": false, "Error": why, "AchievementID": id})
            } else {
                said.earned.push(id);
                json!({"Success": true, "Score": 5, "AchievementID": id})
            }
        }
        _ => json!({"Success": true}),
    };
    ("200 OK", v)
}

/// A red square, as a badge.
pub fn badge() -> Vec<u8> {
    let mut out = Vec::new();
    let mut png = png::Encoder::new(&mut out, 64, 64);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    let mut writer = png.write_header().unwrap();
    writer
        .write_image_data(&[200, 30, 30].repeat(64 * 64))
        .unwrap();
    writer.finish().unwrap();
    out
}
