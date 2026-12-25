use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use slot_store::Cart;

pub fn rom_crc(path: &Path) -> std::io::Result<u32> {
    let mut file = std::fs::File::open(path)?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("smd"))
    {
        let mut raw = Vec::new();
        file.read_to_end(&mut raw)?;
        return Ok(crc32fast::hash(&plain_smd(&raw)));
    }
    if copier_header(path, file.metadata()?.len()) {
        file.seek(SeekFrom::Start(COPIER_HEADER))?;
    }
    let mut hasher = crc32fast::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hasher.finalize());
        }
        hasher.update(&buf[..n]);
    }
}

const COPIER_HEADER: u64 = 512;

/// A Super Nintendo dump can carry a 512 byte header from the copier that made it, which the
/// checksum lists leave out.
fn copier_header(path: &Path, len: u64) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("smc") || e.eq_ignore_ascii_case("sfc"))
        && len % 1024 == COPIER_HEADER
}

/// The game in a Genesis `.smd` dump, which has a header and holds each 16 KB as its odd bytes and
/// then its even ones.
fn plain_smd(raw: &[u8]) -> Vec<u8> {
    const HALF: usize = 8 * 1024;
    let head = COPIER_HEADER as usize;
    if raw.len() % 1024 != head {
        return raw.to_vec();
    }
    let mut out = Vec::with_capacity(raw.len());
    for block in raw[head..].chunks(2 * HALF) {
        let (odd, even) = block.split_at(block.len() / 2);
        out.extend(even.iter().zip(odd).flat_map(|(e, o)| [*e, *o]));
    }
    out
}

const CRC_CACHE: &str = "Cache/art/crc.txt";

type Known = HashMap<String, (u64, u64, u32)>;

static KNOWN: Mutex<Option<HashMap<PathBuf, Known>>> = Mutex::new(None);

fn load(path: &Path) -> Known {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(parse_line)
        .collect()
}

fn with_known<T>(path: &Path, f: impl FnOnce(&mut Known) -> T) -> T {
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = all
        .get_or_insert_with(HashMap::new)
        .entry(path.to_path_buf())
        .or_insert_with(|| load(path));
    f(known)
}

pub fn cached_crc(root: &Path, rom: &Path) -> std::io::Result<u32> {
    let meta = std::fs::metadata(rom)?;
    let len = meta.len();
    let secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let key = rom
        .strip_prefix(root)
        .unwrap_or(rom)
        .to_string_lossy()
        .into_owned();
    let path = root.join(CRC_CACHE);
    let hit = with_known(&path, |k| {
        k.get(&key)
            .filter(|&&(l, s, _)| l == len && s == secs)
            .map(|&(_, _, crc)| crc)
    });
    if let Some(crc) = hit {
        return Ok(crc);
    }
    let crc = rom_crc(rom)?;
    with_known(&path, |k| {
        let line = format!("{key}\t{len}\t{secs}\t{crc:08x}\n");
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?
            .write_all(line.as_bytes())?;
        k.insert(key, (len, secs, crc));
        Ok(crc)
    })
}

fn parse_line(line: &str) -> Option<(String, (u64, u64, u32))> {
    let mut parts = line.split('\t');
    let (Some(k), Some(l), Some(s), Some(c), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    let crc = u32::from_str_radix(c, 16).ok()?;
    Some((k.to_string(), (l.parse().ok()?, s.parse().ok()?, crc)))
}

/// Whether a label is one the first builds of cart. cropped from box art, before there were scans.
/// Those are the only RGB pictures of exactly the label's size with no note of what they are.
fn cropped_from_box(label: &Path, cart: &Cart) -> bool {
    if !cart.platform.added() {
        return false;
    }
    let mut head = [0; 41];
    let read = std::fs::File::open(label).and_then(|mut f| f.read_exact(&mut head));
    let at = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    const RGB: u8 = 2;
    read.is_ok()
        && head[25] == RGB
        && &head[37..41] == b"IDAT"
        && slot_ui::house_label::FIRST_ADDED_SIZES.contains(&(at(16), at(20)))
}

/// The games that want a label.
pub fn missing_art(root: &Path) -> Vec<Cart> {
    slot_store::scan(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.label.as_deref().is_none_or(|l| cropped_from_box(l, c)))
        .collect()
}
