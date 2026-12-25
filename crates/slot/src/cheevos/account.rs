use std::fs;
use std::io;
use std::path::Path;

pub const CONF: &str = "Config/achievements.conf";

/// Who is signed in. The password is never kept, only the token the site gives for it.
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    pub user: String,
    pub token: String,
}

impl Account {
    pub fn load(root: &Path) -> Option<Account> {
        let text = fs::read_to_string(root.join(CONF)).ok()?;
        let value = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        Some(Account {
            user: value("user")?,
            token: value("token")?,
        })
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = root.join(CONF);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = format!("user={}\ntoken={}\n", self.user, self.token);
        slot_store::atomic_write(&path, text.as_bytes())
    }

    /// Signs out. The stickers stay on the carts, and so does what is still to be sent.
    pub fn forget(root: &Path) {
        let _ = fs::remove_file(root.join(CONF));
        let _ = fs::remove_dir_all(root.join(super::site::CACHE));
    }
}
