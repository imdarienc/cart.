use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::gba::header_title_code;
use crate::platform::Platform;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cart {
    pub platform: Platform,
    pub stem: String,
    pub rom: PathBuf,
    /// The folder the game was put in to keep it apart, which is the shelf it stands on.
    pub folder: Option<String>,
    pub label: Option<PathBuf>,
    pub title: String,
    pub code: String,
    pub shell: Option<crate::ShellChoice>,
    pub tags: Vec<String>,
    /// What has happened to this copy, for its front to show.
    pub marks: crate::Marks,
}

impl Cart {
    pub fn read_header(&mut self) {
        match self.platform.hardware() {
            Platform::Gba => {
                if let Some((title, code)) = header_title_code(&self.rom) {
                    self.title = title;
                    self.code = code;
                }
            }
            p if p.added() => {}
            _ => {
                if let Some(title) = crate::gb::title(&self.rom) {
                    self.title = title;
                }
            }
        }
    }
}

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

pub fn scan(root: &Path) -> Result<Vec<Cart>, StoreError> {
    scan_of(root, &Platform::ALL)
}

pub fn scan_platform(root: &Path, platform: Platform) -> Result<Vec<Cart>, StoreError> {
    scan_of(root, &[platform])
}

fn scan_of(root: &Path, platforms: &[Platform]) -> Result<Vec<Cart>, StoreError> {
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap_or_default();
    let shells = crate::cart_shell::layered(
        &read(crate::CART_SHELL_FILE),
        &read(crate::LABELS_SHELL_FILE),
    );
    let labels: HashMap<Platform, (PathBuf, HashMap<String, String>)> = platforms
        .iter()
        .map(|p| {
            let dir = root.join("Labels").join(p.dir_name());
            let files = listing(&dir);
            (*p, (dir, files))
        })
        .collect();
    let mut carts = Vec::new();
    let mut taken: HashSet<(Platform, String)> = HashSet::new();
    for file in game_files(root, platforms) {
        let Some(name) = file.rom.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let platform = file.platform;
        let stem = own_stem(name, &file, &mut taken);
        let (dir, files) = &labels[&platform];
        carts.push(Cart {
            platform,
            title: String::new(),
            code: String::new(),
            shell: shells.get(&crate::cart_shell::key(&stem)).copied(),
            tags: Vec::new(),
            marks: Default::default(),
            label: files
                .get(&format!("{stem}.png").to_lowercase())
                .map(|name| dir.join(name)),
            stem,
            rom: file.rom,
            folder: file.folder,
        });
    }
    carts.sort_by(|a, b| {
        (a.platform as u8, sort_key(&a.stem)).cmp(&(b.platform as u8, sort_key(&b.stem)))
    });
    tell_twins_apart(&mut carts);
    Ok(carts)
}

/// How many folders deep a game can lie inside a folder of its own.
const FOLDER_DEPTH: usize = 4;

/// A game's file in `Games`, and the folder it was put in if it is not loose in its system's.
pub struct GameFile {
    pub platform: Platform,
    pub rom: PathBuf,
    pub folder: Option<String>,
}

/// Every game's file for these systems. The ones straight in `Games/<system>` come first, then the
/// ones in folders in there, then the ones in other folders of `Games`, told apart by extension.
pub fn game_files(root: &Path, platforms: &[Platform]) -> Vec<GameFile> {
    let mut loose = Vec::new();
    let mut kept = Vec::new();
    for platform in platforms.iter().copied() {
        let (files, folders) = entries_of(&games_dir(root, platform));
        loose.extend(
            files
                .into_iter()
                .filter(|rom| platform.accepts(rom))
                .map(|rom| GameFile {
                    platform,
                    rom,
                    folder: None,
                }),
        );
        for dir in folders {
            let of = |rom: &Path| platform.accepts(rom).then_some(platform);
            walk(&dir, &of, &mut kept);
        }
    }
    let games = match cfg!(target_os = "android") {
        true => folded(root, &["Games"]),
        false => root.join("Games"),
    };
    let systems = |dir: &Path| {
        dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            Platform::ALL
                .iter()
                .any(|p| p.dir_name().eq_ignore_ascii_case(n))
        })
    };
    let of = |rom: &Path| Platform::of_file(rom).filter(|p| platforms.contains(p));
    for dir in entries_of(&games).1.iter().filter(|d| !systems(d)) {
        walk(dir, &of, &mut kept);
    }
    loose.extend(kept);
    loose
}

fn walk(dir: &Path, of: &dyn Fn(&Path) -> Option<Platform>, out: &mut Vec<GameFile>) {
    let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let mut dirs = vec![(dir.to_path_buf(), 1)];
    while let Some((dir, depth)) = dirs.pop() {
        let (files, folders) = entries_of(&dir);
        out.extend(files.into_iter().filter_map(|rom| {
            Some(GameFile {
                platform: of(&rom)?,
                rom,
                folder: Some(name.to_string()),
            })
        }));
        if depth < FOLDER_DEPTH {
            dirs.extend(folders.into_iter().rev().map(|d| (d, depth + 1)));
        }
    }
}

/// The files and the folders in a folder, by name, without the hidden ones.
fn entries_of(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(d) => d,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("slot: scan: {}: {e}", dir.display());
            }
            return Default::default();
        }
    };
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    for entry in entries.flatten() {
        let path = entry.path();
        if is_hidden(&path) {
            continue;
        }
        if is_file(&entry) {
            files.push(path);
        } else if entry.file_type().is_ok_and(|t| t.is_dir()) {
            folders.push(path);
        }
    }
    files.sort();
    folders.sort();
    (files, folders)
}

/// The name a game's saves, states and label go by. That is its file's name, unless another game
/// for the system already goes by it: then the folder is added, so neither overwrites the other.
fn own_stem(name: &str, file: &GameFile, taken: &mut HashSet<(Platform, String)>) -> String {
    let folder = file.folder.as_deref().unwrap_or_default();
    std::iter::once(name.to_string())
        .chain(std::iter::once(format!("{name} ({folder})")))
        .chain((2..).map(|n| format!("{name} ({folder} {n})")))
        .find(|stem| {
            file.folder.is_none() || !taken.contains(&(file.platform, stem.to_lowercase()))
        })
        .inspect(|stem| {
            taken.insert((file.platform, stem.to_lowercase()));
        })
        .unwrap_or_default()
}

pub fn games_dir(root: &Path, platform: Platform) -> PathBuf {
    match cfg!(target_os = "android") {
        true => folded(root, &["Games", platform.dir_name()]),
        false => root.join("Games").join(platform.dir_name()),
    }
}

pub fn folded(root: &Path, parts: &[&str]) -> PathBuf {
    parts.iter().fold(root.to_path_buf(), |dir, part| {
        let exact = dir.join(part);
        if exact.is_dir() {
            return exact;
        }
        std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name())
            .find(|n| n.to_str().is_some_and(|n| n.eq_ignore_ascii_case(part)))
            .map_or(exact, |name| dir.join(name))
    })
}

fn tell_twins_apart(carts: &mut [Cart]) {
    let mut twins: HashMap<(Platform, String), Vec<usize>> = HashMap::new();
    for (i, c) in carts.iter().enumerate() {
        twins
            .entry((c.platform, clean_label(&c.stem).to_lowercase()))
            .or_default()
            .push(i);
    }
    for group in twins.values().filter(|g| g.len() > 1) {
        let all: Vec<Vec<String>> = group.iter().map(|&i| label_tags(&carts[i].stem)).collect();
        for (&i, tags) in group.iter().zip(&all) {
            carts[i].tags = tags
                .iter()
                .filter(|t| !all.iter().all(|other| other.contains(t)))
                .cloned()
                .collect();
        }
    }
}

pub fn listing(dir: &Path) -> HashMap<String, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .map(|name| (name.to_lowercase(), name))
        .collect()
}

fn is_file(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(t) if t.is_symlink() => entry.path().is_file(),
        Ok(t) => t.is_file(),
        Err(_) => false,
    }
}

pub fn sort_key(stem: &str) -> (u8, String) {
    (group_of(stem), stem.to_uppercase())
}

fn group_of(stem: &str) -> u8 {
    match stem.chars().find(|c| !c.is_whitespace()) {
        Some(c) if c.is_ascii_digit() => 0,
        Some(c) if c.is_alphabetic() => 1,
        _ => 2,
    }
}

pub fn initial(stem: &str) -> char {
    match group_of(stem) {
        1 => stem
            .chars()
            .find(|c| !c.is_whitespace())
            .and_then(|c| c.to_uppercase().next())
            .unwrap_or('#'),
        _ => '#',
    }
}

pub fn is_hidden(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.'))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardNameFault {
    Empty,
    TrailingSpaceOrDot,
    BadChar,
}

pub fn card_name_fault(name: &str) -> Option<CardNameFault> {
    if name.is_empty() {
        Some(CardNameFault::Empty)
    } else if name.ends_with([' ', '.']) {
        Some(CardNameFault::TrailingSpaceOrDot)
    } else if name
        .chars()
        .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
    {
        Some(CardNameFault::BadChar)
    } else {
        None
    }
}

pub fn clean_label(stem: &str) -> String {
    let mut bare = String::with_capacity(stem.len());
    let mut depth = 0u32;
    for ch in stem.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => bare.push(ch),
            _ => {}
        }
    }

    let mut out = String::with_capacity(bare.len());
    for word in bare.split_whitespace().filter(|w| *w != "-") {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        stem.to_string()
    } else {
        out
    }
}

pub fn label_tags(stem: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0u32;
    let mut cur = String::new();
    for ch in stem.chars() {
        match ch {
            '(' | '[' => {
                depth += 1;
                if depth == 1 {
                    cur.clear();
                    continue;
                }
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let t = cur.trim();
                    if !t.is_empty() {
                        out.push(t.to_string());
                    }
                    continue;
                }
            }
            _ => {}
        }
        if depth >= 1 {
            cur.push(ch);
        }
    }
    out
}
