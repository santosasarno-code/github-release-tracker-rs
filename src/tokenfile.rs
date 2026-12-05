//! Where the GitHub token lives: `github-token.dat`, next to `projects.json`, instead of inside it.
//!
//! The file is one line of text, the same in the Rust and the Python edition so that both can read
//! what the other wrote when they share a folder:
//!
//! ```text
//! GRTTOKEN1 dpapi <hex>      hex of the Windows DPAPI blob of the UTF-8 token (no extra entropy)
//! GRTTOKEN1 plain <token>    the token as is (Python edition on Linux/macOS, file mode 600)
//! ```
//!
//! The encryption is passed in as functions, so this module has no Windows code and is tested on
//! any system. Older versions never read this file; they simply see no token.

use std::path::{Path, PathBuf};

pub const FILE: &str = "github-token.dat";
const MAGIC: &str = "GRTTOKEN1";

/// Encrypt or decrypt a byte string; None when that is not possible.
pub type Crypt<'a> = &'a dyn Fn(&[u8]) -> Option<Vec<u8>>;

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if s.is_empty() || s.len() & 1 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// The file text for an encrypted blob.
pub fn encode_dpapi(blob: &[u8]) -> String {
    format!("{} dpapi {}\n", MAGIC, to_hex(blob))
}

/// What a token file holds, before any decryption.
#[derive(Debug, PartialEq)]
pub enum Content {
    Dpapi(Vec<u8>),
    Plain(String),
}

pub fn decode(text: &str) -> Option<Content> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let line = text.lines().next()?.trim_end();
    let rest = line.strip_prefix(MAGIC)?.strip_prefix(' ')?;
    if let Some(h) = rest.strip_prefix("dpapi ") {
        return from_hex(h.trim()).map(Content::Dpapi);
    }
    if let Some(t) = rest.strip_prefix("plain ") {
        let t = t.trim();
        return if t.is_empty() || t.len() > 400 { None } else { Some(Content::Plain(t.to_string())) };
    }
    None
}

#[derive(Debug, PartialEq)]
pub enum Loaded {
    /// No token file.
    Missing,
    Token(String),
    /// The file exists but cannot be used here (another Windows user or PC, damaged, other format).
    Unreadable,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn load(dir: &Path, unprotect: Crypt) -> Loaded {
    let text = match std::fs::read(path(dir)) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
        Err(_) => return Loaded::Unreadable,
    };
    match decode(&text) {
        Some(Content::Plain(t)) => Loaded::Token(t),
        Some(Content::Dpapi(blob)) => match unprotect(&blob).and_then(|b| String::from_utf8(b).ok()).filter(|s| !s.is_empty()) {
            Some(t) => Loaded::Token(t),
            None => Loaded::Unreadable,
        },
        None => Loaded::Unreadable,
    }
}

/// Stores the token encrypted. The file is written whole, then read back and compared; only then is
/// it Ok. An empty token removes the file.
pub fn save(dir: &Path, token: &str, protect: Crypt, unprotect: Crypt) -> Result<(), String> {
    let target = path(dir);
    if token.is_empty() {
        return match std::fs::remove_file(&target) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    let blob = protect(token.as_bytes()).ok_or_else(|| "Windows could not encrypt the token.".to_string())?;
    let mut tmp = target.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, encode_dpapi(&blob)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    match load(dir, unprotect) {
        Loaded::Token(t) if t == token => Ok(()),
        _ => Err("The token file could not be read back.".to_string()),
    }
}

/// What the app starts with.
#[derive(Debug, PartialEq)]
pub struct Startup {
    /// The token to use (may be empty).
    pub token: String,
    /// True when `projects.json` held a token that is now safely in the token file: the app then
    /// rewrites `projects.json` without it. False leaves projects.json as it is.
    pub moved: bool,
    /// Something the user should be told.
    pub note: Option<String>,
}

/// `legacy` is the token found inside projects.json (written by an older version), or empty. New
/// versions never write a token there, so a non-empty one is the most recent entry and wins over an
/// existing token file. It is removed from projects.json only after the file was written and read
/// back successfully.
pub fn startup(dir: &Path, legacy: &str, protect: Crypt, unprotect: Crypt) -> Startup {
    let legacy = legacy.trim();
    if !legacy.is_empty() {
        return match save(dir, legacy, protect, unprotect) {
            Ok(()) => Startup { token: legacy.to_string(), moved: true, note: None },
            Err(e) => Startup {
                token: legacy.to_string(),
                moved: false,
                note: Some(format!("The GitHub token could not be moved to {} ({}). It stays in projects.json for now.", FILE, e)),
            },
        };
    }
    match load(dir, unprotect) {
        Loaded::Missing => Startup { token: String::new(), moved: false, note: None },
        Loaded::Token(t) => Startup { token: t, moved: false, note: None },
        Loaded::Unreadable => Startup {
            token: String::new(),
            moved: false,
            note: Some(format!("The saved GitHub token ({}) could not be read here, it was saved by another Windows user or on another computer. Enter it again in Settings.", FILE)),
        },
    }
}
