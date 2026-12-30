//! Keeps the KoboToolbox token and the key for Claude in the operating system's password store.
//! Computers without one (some Linux desktops) get files only the person's own account can read.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

// The first name of the app, as in tauri.conf.json: with another one, nobody's token would be found again.
const SERVICE: &str = "app.koboexcel.builder";

/// The account of the key for Claude. The others are servers of KoboToolbox.
pub const CLAUDE: &str = "claude";

pub struct Secrets {
    folder: PathBuf,
}

impl Secrets {
    pub fn new(data_dir: &Path) -> Self {
        Self { folder: data_dir.to_owned() }
    }

    fn file(&self, account: &str) -> PathBuf {
        self.folder.join(if account == CLAUDE { "claude-key" } else { "token" })
    }

    /// Saves the token; `true` when it went to the password store. Blocks: call it off the main thread.
    pub fn save(&self, account: &str, token: &str) -> Result<bool> {
        let stored = keyring::Entry::new(SERVICE, account).and_then(|e| {
            e.set_password(token)?;
            // Some stores accept a password and lose it.
            e.get_password()
        });
        match stored {
            Ok(back) if back == token => {
                let _ = fs::remove_file(self.file(account));
                return Ok(true);
            }
            Ok(_) => log::warn!("the password store did not keep what it was given"),
            Err(e) => log::warn!("no password store: {e}"),
        }
        write_private(&self.file(account), token)?;
        Ok(false)
    }

    pub fn load(&self, account: &str) -> Result<Option<String>> {
        if let Ok(token) = keyring::Entry::new(SERVICE, account).and_then(|e| e.get_password()) {
            return Ok(Some(token));
        }
        match fs::read_to_string(self.file(account)) {
            Ok(token) => Ok(Some(token)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn forget(&self, account: &str) -> Result<()> {
        match keyring::Entry::new(SERVICE, account).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => log::warn!("password store: {e}"),
        }
        match fs::remove_file(self.file(account)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::Io(e)),
            _ => Ok(()),
        }
    }
}

fn write_private(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let _ = fs::remove_file(path);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())?;
    Ok(())
}
