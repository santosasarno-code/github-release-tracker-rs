//! Google Drive backup: Google's OAuth 2.0 for desktop apps (loopback redirect + PKCE) and the few
//! Drive calls needed to keep dated copies of the project list.
//!
//! Everything here is independent of Windows: the HTTP layer is the `HttpClient` trait (WinHTTP in
//! the app, a fake in the tests), so the logic is covered by unit tests. Only `scope=drive.file` is
//! used: the app can see just the files it created itself, never the rest of the Drive.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const DRIVE: &str = "https://www.googleapis.com/drive/v3";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3";
pub const FOLDER_NAME: &str = "GitHub Release Tracker";
pub const KEEP_BACKUPS: usize = 10;
const MAX_BACKUP_BYTES: usize = 5 * 1024 * 1024;
const BOUNDARY: &str = "grt_boundary_7f3a91c2d4";

#[derive(Debug, Clone, PartialEq)]
pub struct CloudError {
    pub msg: String,
    /// True when the stored sign-in no longer works and the user must connect again.
    pub reauth: bool,
}

impl CloudError {
    fn new(msg: impl Into<String>) -> Self {
        CloudError { msg: msg.into(), reauth: false }
    }
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.msg)
    }
}

pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait HttpClient {
    /// One HTTPS request. Err = the network failed (text for the user); an HTTP error status is Ok.
    fn request(&self, method: &str, url: &str, headers: &[(String, String)], body: &[u8]) -> Result<HttpResponse, String>;
}

// ---------------------------------------------------------------------------
// Client id / secret of the user's own Google Cloud project
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct ClientConfig {
    pub client_id: String,
    pub client_secret: String,
}

/// Reads `google-oauth.json`: either {"client_id", "client_secret"} or the file Google lets you
/// download for a Desktop client ({"installed": {...}}).
pub fn parse_client_config(text: &str) -> Result<ClientConfig, String> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("not valid JSON: {}", e))?;
    let o = v.get("installed").unwrap_or(&v);
    let get = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let (id, secret) = (get("client_id"), get("client_secret"));
    if id.is_empty() || !id.ends_with(".apps.googleusercontent.com") {
        return Err("client_id is missing or does not look like a Google client id".into());
    }
    Ok(ClientConfig { client_id: id, client_secret: secret })
}

// ---------------------------------------------------------------------------
// Small helpers: SHA-256, base64url, URL encoding, randomness
// ---------------------------------------------------------------------------
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// base64url without padding (RFC 4648 section 5).
pub fn b64url(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        if c.len() > 1 {
            out.push(T[(n >> 6) as usize & 63] as char);
        }
        if c.len() > 2 {
            out.push(T[n as usize & 63] as char);
        }
    }
    out
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn urldecode(s: &str) -> String {
    fn hexv(c: u8) -> Option<u8> {
        (c as char).to_digit(16).map(|d| d as u8)
    }
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'+' {
            out.push(b' ');
        } else if b[i] == b'%' && i + 2 < b.len() {
            match (hexv(b[i + 1]), hexv(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 2;
                }
                _ => out.push(b'%'),
            }
        } else {
            out.push(b[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v))).collect::<Vec<_>>().join("&")
}

#[cfg(windows)]
pub fn random_bytes(n: usize) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    let mut buf = vec![0u8; n];
    let st = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), n as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if st != 0 {
        return Err("The system random generator failed.".into());
    }
    Ok(buf)
}

#[cfg(not(windows))]
pub fn random_bytes(n: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; n];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut buf)).map_err(|e| e.to_string())?;
    Ok(buf)
}

// ---------------------------------------------------------------------------
// PKCE and the browser sign-in (loopback redirect)
// ---------------------------------------------------------------------------
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    pub fn from_bytes(bytes: &[u8]) -> Pkce {
        let verifier = b64url(bytes);
        let challenge = b64url(&sha256(verifier.as_bytes()));
        Pkce { verifier, challenge }
    }
}

pub fn auth_url(c: &ClientConfig, redirect: &str, challenge: &str, state: &str) -> String {
    format!(
        "{}?{}",
        AUTH_URL,
        form(&[
            ("client_id", &c.client_id),
            ("redirect_uri", redirect),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ])
    )
}

pub struct Loopback {
    listener: TcpListener,
    pub port: u16,
}

const PAGE: &str = "<!doctype html><meta charset=utf-8><title>GitHub Release Tracker</title><body style=\"font-family:Segoe UI,sans-serif;margin:3em\"><h2>%TITLE%</h2><p>You can close this tab and return to the app.</p></body>";

fn reply(stream: &mut TcpStream, status: &str, title: &str) {
    let body = PAGE.replace("%TITLE%", title);
    let _ = write!(stream, "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", status, body.len(), body);
    let _ = stream.flush();
}

impl Loopback {
    pub fn bind() -> std::io::Result<Loopback> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        Ok(Loopback { listener, port })
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Waits for the browser to come back with `?code=...&state=...`. Other requests (favicon,
    /// port scanners, a wrong state) are answered and ignored.
    pub fn wait_for_code(&self, state: &str, cancel: &AtomicBool, timeout: Duration) -> Result<String, CloudError> {
        let end = Instant::now() + timeout;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CloudError::new("Sign-in cancelled."));
            }
            if Instant::now() > end {
                return Err(CloudError::new("Sign-in timed out. Try again."));
            }
            let mut stream = match self.listener.accept() {
                Ok((s, _)) => s,
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 2048];
            while buf.len() < 16 * 1024 && !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buf.extend_from_slice(&chunk[..n]),
                }
            }
            let text = String::from_utf8_lossy(&buf).into_owned();
            let line = text.lines().next().unwrap_or("");
            let target = line.strip_prefix("GET ").and_then(|r| r.split(' ').next()).unwrap_or("");
            let query = target.split_once('?').map(|x| x.1).unwrap_or("");
            let get = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|(n, _)| *n == k).map(|(_, v)| urldecode(v));
            if get("state").as_deref() != Some(state) {
                reply(&mut stream, "404 Not Found", "Not found");
                continue;
            }
            if let Some(e) = get("error") {
                reply(&mut stream, "200 OK", "Sign-in was not completed");
                return Err(CloudError::new(if e == "access_denied" { "Sign-in was cancelled.".to_string() } else { format!("Google refused the sign-in ({}).", e) }));
            }
            if let Some(code) = get("code") {
                reply(&mut stream, "200 OK", "Signed in");
                return Ok(code);
            }
            reply(&mut stream, "404 Not Found", "Not found");
        }
    }
}

// ---------------------------------------------------------------------------
// Token endpoint
// ---------------------------------------------------------------------------
/// A request that did not get an answer at all. The two common cases get a plain sentence.
fn net(e: String) -> CloudError {
    CloudError::new(if e.contains("cannot reach the server") {
        "Could not connect to Google. Check your internet connection (or firewall / proxy) and try again.".to_string()
    } else if e.contains("timed out") {
        "Google did not answer in time. Try again in a moment.".to_string()
    } else {
        e
    })
}

fn json_of(r: &HttpResponse) -> Value {
    serde_json::from_slice(&r.body).unwrap_or(Value::Null)
}

fn http_error(r: &HttpResponse) -> CloudError {
    let v = json_of(r);
    let detail = v
        .pointer("/error/message")
        .or_else(|| v.get("error_description"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let reason = v.pointer("/error/errors/0/reason").and_then(|x| x.as_str()).unwrap_or("");
    match r.status {
        401 => CloudError { msg: "Google sign-in expired. Connect again.".into(), reauth: true },
        403 if reason == "accessNotConfigured" || detail.contains("has not been used") || detail.contains("is disabled") => {
            CloudError::new("Google Drive API is not enabled in your Google Cloud project. Enable \"Google Drive API\" there and try again.")
        }
        403 if reason == "storageQuotaExceeded" => CloudError::new("Your Google Drive is full."),
        403 | 429 if reason.contains("ate") || reason.contains("uota") => CloudError::new("Google is limiting requests right now. Try later."),
        s if s >= 500 => CloudError::new(format!("Server down (HTTP {}). Try later.", s)),
        s => CloudError::new(if detail.is_empty() { format!("Google returned HTTP {}.", s) } else { format!("Google returned HTTP {}: {}", s, detail) }),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
}

fn token_call(http: &dyn HttpClient, pairs: &[(&str, &str)]) -> Result<Tokens, CloudError> {
    let body = form(pairs);
    let hdr = vec![("Content-Type".to_string(), "application/x-www-form-urlencoded".to_string())];
    let r = http.request("POST", TOKEN_URL, &hdr, body.as_bytes()).map_err(net)?;
    let v = json_of(&r);
    if r.status != 200 {
        let e = v.get("error").and_then(|x| x.as_str()).unwrap_or("");
        if e == "invalid_grant" {
            return Err(CloudError { msg: "Google sign-in expired or was revoked. Connect again.".into(), reauth: true });
        }
        if e == "invalid_client" || e == "unauthorized_client" {
            return Err(CloudError::new("Google rejected the client id or secret in google-oauth.json."));
        }
        let d = v.get("error_description").and_then(|x| x.as_str()).unwrap_or("");
        return Err(if r.status >= 500 { http_error(&r) } else { CloudError::new(format!("Google sign-in failed: {} {}", e, d).trim().to_string()) });
    }
    let access = v.get("access_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if access.is_empty() {
        return Err(CloudError::new("Google did not return an access token."));
    }
    Ok(Tokens { access, refresh: v.get("refresh_token").and_then(|x| x.as_str()).map(|s| s.to_string()) })
}

pub fn exchange_code(http: &dyn HttpClient, c: &ClientConfig, code: &str, verifier: &str, redirect: &str) -> Result<Tokens, CloudError> {
    let mut pairs = vec![("code", code), ("client_id", c.client_id.as_str()), ("redirect_uri", redirect), ("grant_type", "authorization_code"), ("code_verifier", verifier)];
    if !c.client_secret.is_empty() {
        pairs.push(("client_secret", c.client_secret.as_str()));
    }
    token_call(http, &pairs)
}

pub fn refresh_access(http: &dyn HttpClient, c: &ClientConfig, refresh: &str) -> Result<String, CloudError> {
    let mut pairs = vec![("refresh_token", refresh), ("client_id", c.client_id.as_str()), ("grant_type", "refresh_token")];
    if !c.client_secret.is_empty() {
        pairs.push(("client_secret", c.client_secret.as_str()));
    }
    token_call(http, &pairs).map(|t| t.access)
}

/// Tells Google to forget this sign-in. Ok also when Google says it was already revoked or expired
/// (there is nothing left to revoke). Err when Google could not be reached or did not confirm: the
/// caller then keeps the sign-in, so that the access is not left behind unnoticed.
pub fn revoke(http: &dyn HttpClient, refresh: &str) -> Result<(), CloudError> {
    let hdr = vec![("Content-Type".to_string(), "application/x-www-form-urlencoded".to_string())];
    let r = http.request("POST", REVOKE_URL, &hdr, form(&[("token", refresh)]).as_bytes()).map_err(net)?;
    if r.status == 200 {
        return Ok(());
    }
    if r.status == 400 && json_of(&r).get("error").and_then(|x| x.as_str()) == Some("invalid_token") {
        return Ok(());
    }
    if r.status >= 500 {
        return Err(http_error(&r));
    }
    Err(CloudError::new(format!("Google did not confirm that the access was removed (HTTP {}).", r.status)))
}

/// The whole browser sign-in. `open_browser` is given the address to open. Returns the refresh token.
pub fn sign_in(http: &dyn HttpClient, c: &ClientConfig, open_browser: &dyn Fn(&str), cancel: &AtomicBool, timeout: Duration) -> Result<String, CloudError> {
    let lb = Loopback::bind().map_err(|e| CloudError::new(format!("Could not open a local port for the sign-in: {}", e)))?;
    let pkce = Pkce::from_bytes(&random_bytes(32).map_err(CloudError::new)?);
    let state = b64url(&random_bytes(16).map_err(CloudError::new)?);
    let redirect = lb.redirect_uri();
    open_browser(&auth_url(c, &redirect, &pkce.challenge, &state));
    let code = lb.wait_for_code(&state, cancel, timeout)?;
    let t = exchange_code(http, c, &code, &pkce.verifier, &redirect)?;
    t.refresh.ok_or_else(|| CloudError::new("Google did not return a refresh token. Remove this app's access in your Google account and connect again."))
}

// ---------------------------------------------------------------------------
// Drive
// ---------------------------------------------------------------------------
fn auth_header(access: &str) -> Vec<(String, String)> {
    vec![("Authorization".to_string(), format!("Bearer {}", access))]
}

fn drive_json(http: &dyn HttpClient, access: &str, method: &str, url: &str, body: Option<&Value>) -> Result<Value, CloudError> {
    let mut h = auth_header(access);
    let bytes = match body {
        Some(b) => {
            h.push(("Content-Type".into(), "application/json; charset=UTF-8".into()));
            b.to_string().into_bytes()
        }
        None => Vec::new(),
    };
    let r = http.request(method, url, &h, &bytes).map_err(net)?;
    if !(200..300).contains(&r.status) {
        return Err(http_error(&r));
    }
    Ok(json_of(&r))
}

/// Id of the backup folder, or None when there is none yet. Only folders made by this app are visible.
pub fn find_folder(http: &dyn HttpClient, access: &str) -> Result<Option<String>, CloudError> {
    let q = format!("name='{}' and mimeType='application/vnd.google-apps.folder' and trashed=false", FOLDER_NAME);
    let url = format!("{}/files?q={}&fields={}&pageSize=10", DRIVE, urlencode(&q), urlencode("files(id,name)"));
    let v = drive_json(http, access, "GET", &url, None)?;
    Ok(v.pointer("/files/0/id").and_then(|x| x.as_str()).map(|s| s.to_string()))
}

/// The address of a Drive folder in the browser.
pub fn folder_url(id: &str) -> String {
    format!("https://drive.google.com/drive/folders/{}", urlencode(id))
}

/// Id of the backup folder (created when missing).
pub fn ensure_folder(http: &dyn HttpClient, access: &str) -> Result<String, CloudError> {
    if let Some(id) = find_folder(http, access)? {
        return Ok(id);
    }
    let v = drive_json(http, access, "POST", &format!("{}/files?fields=id", DRIVE), Some(&json!({"name": FOLDER_NAME, "mimeType": "application/vnd.google-apps.folder"})))?;
    v.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()).ok_or_else(|| CloudError::new("Google Drive did not return a folder id."))
}

// ---------------------------------------------------------------------------
// What the app remembers about the last backup (google-drive-info.json, next to projects.json;
// the same file in the Python edition). Nothing secret in it.
// ---------------------------------------------------------------------------
pub const INFO_FILE: &str = "google-drive-info.json";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DriveInfo {
    /// Local time of the last backup made from this PC, "2026-12-04T14:49:00".
    pub last_backup: String,
    /// Id of the Drive folder, so that "Open Drive folder" needs no network lookup.
    pub folder: String,
}

/// Reads the info file leniently: anything unusable is simply "nothing known".
pub fn parse_info(text: &str) -> DriveInfo {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Value::Null);
    let get = |k: &str, max: usize| v.get(k).and_then(|x| x.as_str()).map(|s| s.trim().chars().take(max).collect::<String>()).unwrap_or_default();
    let folder = get("folder", 200);
    DriveInfo {
        last_backup: get("last_backup", 40),
        folder: if folder.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { folder } else { String::new() },
    }
}

pub fn info_text(i: &DriveInfo) -> String {
    serde_json::to_string_pretty(&json!({"last_backup": i.last_backup, "folder": i.folder})).unwrap_or_default()
}

/// "2026-12-04 14:49" from the stored time, or "" when there is none.
pub fn last_backup_label(iso: &str) -> String {
    iso.chars().take(16).collect::<String>().replace('T', " ")
}

/// `projects-YYYYMMDD-HHMMSS.json` from a stamp like "20261125-132405".
pub fn backup_file_name(stamp: &str) -> String {
    format!("projects-{}.json", stamp)
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackupFile {
    pub id: String,
    pub name: String,
}

impl BackupFile {
    /// "2026-11-25 13:24:05" from the name, or the name itself when it does not match.
    pub fn label(&self) -> String {
        let s = self.name.strip_prefix("projects-").and_then(|r| r.strip_suffix(".json")).unwrap_or("");
        let b = s.as_bytes();
        if b.len() == 15 && b[8] == b'-' && s.bytes().enumerate().all(|(i, c)| i == 8 || c.is_ascii_digit()) {
            format!("{}-{}-{} {}:{}:{}", &s[0..4], &s[4..6], &s[6..8], &s[9..11], &s[11..13], &s[13..15])
        } else {
            self.name.clone()
        }
    }
}

pub fn list_backups(http: &dyn HttpClient, access: &str, folder: &str) -> Result<Vec<BackupFile>, CloudError> {
    let q = format!("'{}' in parents and trashed=false", folder);
    let url = format!("{}/files?q={}&fields={}&pageSize=200", DRIVE, urlencode(&q), urlencode("files(id,name)"));
    let v = drive_json(http, access, "GET", &url, None)?;
    let mut out: Vec<BackupFile> = v
        .get("files")
        .and_then(|f| f.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|f| Some(BackupFile { id: f.get("id")?.as_str()?.to_string(), name: f.get("name")?.as_str()?.to_string() }))
                .filter(|f| f.name.starts_with("projects-") && f.name.ends_with(".json"))
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.name.cmp(&a.name)); // newest first: the names carry the time
    Ok(out)
}

pub fn upload_backup(http: &dyn HttpClient, access: &str, folder: &str, name: &str, content: &str) -> Result<String, CloudError> {
    let meta = json!({"name": name, "parents": [folder], "mimeType": "application/json"});
    let body = format!(
        "--{b}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{m}\r\n--{b}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{c}\r\n--{b}--",
        b = BOUNDARY, m = meta, c = content
    );
    let mut h = auth_header(access);
    h.push(("Content-Type".into(), format!("multipart/related; boundary={}", BOUNDARY)));
    let r = http.request("POST", &format!("{}/files?uploadType=multipart&fields=id", UPLOAD), &h, body.as_bytes()).map_err(net)?;
    if !(200..300).contains(&r.status) {
        return Err(http_error(&r));
    }
    json_of(&r).get("id").and_then(|x| x.as_str()).map(|s| s.to_string()).ok_or_else(|| CloudError::new("Google Drive did not confirm the upload."))
}

pub fn download(http: &dyn HttpClient, access: &str, id: &str) -> Result<String, CloudError> {
    let r = http.request("GET", &format!("{}/files/{}?alt=media", DRIVE, urlencode(id)), &auth_header(access), &[]).map_err(net)?;
    if !(200..300).contains(&r.status) {
        return Err(http_error(&r));
    }
    if r.body.len() > MAX_BACKUP_BYTES {
        return Err(CloudError::new("The backup file is larger than 5 MB."));
    }
    String::from_utf8(r.body).map_err(|_| CloudError::new("The backup file is not text."))
}

pub fn delete_file(http: &dyn HttpClient, access: &str, id: &str) -> Result<(), CloudError> {
    let r = http.request("DELETE", &format!("{}/files/{}", DRIVE, urlencode(id)), &auth_header(access), &[]).map_err(net)?;
    if (200..300).contains(&r.status) || r.status == 404 {
        Ok(())
    } else {
        Err(http_error(&r))
    }
}

// ---------------------------------------------------------------------------
// The three things the app does
// ---------------------------------------------------------------------------
#[derive(Debug, PartialEq)]
pub struct BackupResult {
    pub name: String,
    pub kept: usize,
    pub deleted: usize,
    /// Id of the Drive folder the backup went to.
    pub folder: String,
}

/// Uploads a new dated copy, then deletes the oldest ones beyond KEEP_BACKUPS. The upload comes
/// first, so a failure never costs an existing backup.
pub fn backup(http: &dyn HttpClient, c: &ClientConfig, refresh: &str, content: &str, stamp: &str) -> Result<BackupResult, CloudError> {
    let access = refresh_access(http, c, refresh)?;
    let folder = ensure_folder(http, &access)?;
    let name = backup_file_name(stamp);
    upload_backup(http, &access, &folder, &name, content)?;
    let all = list_backups(http, &access, &folder)?;
    let mut deleted = 0;
    for old in all.iter().skip(KEEP_BACKUPS) {
        if delete_file(http, &access, &old.id).is_ok() {
            deleted += 1;
        }
    }
    Ok(BackupResult { name, kept: all.len().min(KEEP_BACKUPS), deleted, folder })
}

pub fn list(http: &dyn HttpClient, c: &ClientConfig, refresh: &str) -> Result<Vec<BackupFile>, CloudError> {
    let access = refresh_access(http, c, refresh)?;
    let folder = ensure_folder(http, &access)?;
    list_backups(http, &access, &folder)
}

/// Browser address of the backup folder; None when it does not exist yet (nothing was backed up).
pub fn open_folder(http: &dyn HttpClient, c: &ClientConfig, refresh: &str) -> Result<Option<String>, CloudError> {
    let access = refresh_access(http, c, refresh)?;
    Ok(find_folder(http, &access)?.map(|id| folder_url(&id)))
}

pub fn fetch(http: &dyn HttpClient, c: &ClientConfig, refresh: &str, id: &str) -> Result<String, CloudError> {
    let access = refresh_access(http, c, refresh)?;
    download(http, &access, id)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{:02x}", x)).collect()
    }

    #[test]
    fn sha256_and_pkce_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1000];
        assert_eq!(hex(&sha256(&long)), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
        // RFC 7636 appendix B
        let c = b64url(&sha256(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"));
        assert_eq!(c, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(b64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(b64url(b"f"), "Zg");
        assert_eq!(Pkce::from_bytes(&[7u8; 32]).verifier.len(), 43);
    }

    #[test]
    fn url_helpers() {
        assert_eq!(urlencode("a b/c~d-e_f.g&h=ü"), "a%20b%2Fc~d-e_f.g%26h%3D%C3%BC");
        assert_eq!(urldecode("4%2F0AbC%20d+e%zz%"), "4/0AbC d e%zz%");
        assert_eq!(urldecode(&urlencode("ü /&=")), "ü /&=");
    }

    #[test]
    fn client_config_files() {
        let id = "123-abc.apps.googleusercontent.com";
        assert_eq!(parse_client_config(&format!("{{\"client_id\":\"{}\",\"client_secret\":\"s\"}}", id)).unwrap().client_secret, "s");
        let g = format!("\u{feff}{{\"installed\":{{\"client_id\":\"{}\",\"client_secret\":\"GOCSPX-x\",\"redirect_uris\":[\"http://localhost\"]}}}}", id);
        assert_eq!(parse_client_config(&g).unwrap(), ClientConfig { client_id: id.into(), client_secret: "GOCSPX-x".into() });
        assert!(parse_client_config("{\"client_id\":\"nope\"}").is_err());
        assert!(parse_client_config("not json").is_err());
        assert_eq!(parse_client_config(&format!("{{\"client_id\":\"{}\"}}", id)).unwrap().client_secret, "");
    }

    #[test]
    fn auth_url_has_everything() {
        let c = ClientConfig { client_id: "cid.apps.googleusercontent.com".into(), client_secret: String::new() };
        let u = auth_url(&c, "http://127.0.0.1:5555", "CHAL", "ST");
        for part in ["client_id=cid.apps.googleusercontent.com", "redirect_uri=http%3A%2F%2F127.0.0.1%3A5555", "response_type=code", "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.file", "code_challenge=CHAL", "code_challenge_method=S256", "state=ST", "access_type=offline", "prompt=consent"] {
            assert!(u.contains(part), "{} missing in {}", part, u);
        }
        assert!(u.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
    }

    // ---- loopback ----
    fn browser(port: u16, path: &'static str) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(s, "GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", path).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        })
    }

    #[test]
    fn loopback_returns_the_code_and_ignores_noise() {
        let lb = Loopback::bind().unwrap();
        let cancel = AtomicBool::new(false);
        let port = lb.port;
        let h = std::thread::spawn(move || {
            let a = browser(port, "/favicon.ico").join().unwrap();
            assert!(a.starts_with("HTTP/1.1 404"));
            let b = browser(port, "/?code=evil&state=WRONG").join().unwrap();
            assert!(b.starts_with("HTTP/1.1 404"));
            browser(port, "/?state=ST&code=4%2F0AbC").join().unwrap()
        });
        let code = lb.wait_for_code("ST", &cancel, Duration::from_secs(10)).unwrap();
        assert_eq!(code, "4/0AbC");
        assert!(h.join().unwrap().starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn loopback_denied_cancel_and_timeout() {
        let lb = Loopback::bind().unwrap();
        let port = lb.port;
        let h = browser_later(port, "/?state=ST&error=access_denied");
        let e = lb.wait_for_code("ST", &AtomicBool::new(false), Duration::from_secs(10)).unwrap_err();
        assert_eq!(e.msg, "Sign-in was cancelled.");
        h.join().unwrap();
        let lb = Loopback::bind().unwrap();
        assert_eq!(lb.wait_for_code("ST", &AtomicBool::new(true), Duration::from_secs(5)).unwrap_err().msg, "Sign-in cancelled.");
        assert_eq!(lb.wait_for_code("ST", &AtomicBool::new(false), Duration::from_millis(250)).unwrap_err().msg, "Sign-in timed out. Try again.");
    }

    fn browser_later(port: u16, path: &'static str) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            browser(port, path).join().unwrap()
        })
    }

    // ---- fake Google ----
    struct Fake {
        calls: RefCell<Vec<(String, String, String)>>, // method, url, body
        files: RefCell<Vec<(String, String)>>,         // id, name
        folder_exists: bool,
        token_status: u16,
        token_body: String,
        list_status: u16,
        revoke: Result<(u16, String), String>,
    }

    impl Fake {
        fn new() -> Fake {
            Fake { calls: RefCell::new(vec![]), files: RefCell::new(vec![]), folder_exists: true, token_status: 200, token_body: "{\"access_token\":\"AT\",\"refresh_token\":\"RT\",\"expires_in\":3599}".into(), list_status: 200, revoke: Ok((200, "{}".into())) }
        }
        fn log(&self) -> Vec<String> {
            self.calls.borrow().iter().map(|c| format!("{} {}", c.0, c.1.split('?').next().unwrap())).collect()
        }
    }

    impl HttpClient for Fake {
        fn request(&self, method: &str, url: &str, headers: &[(String, String)], body: &[u8]) -> Result<HttpResponse, String> {
            let body_s = String::from_utf8_lossy(body).into_owned();
            self.calls.borrow_mut().push((method.into(), url.into(), body_s.clone()));
            let ok = |v: Value| Ok(HttpResponse { status: 200, body: v.to_string().into_bytes() });
            if url == TOKEN_URL {
                return Ok(HttpResponse { status: self.token_status, body: self.token_body.clone().into_bytes() });
            }
            if url == REVOKE_URL {
                return match &self.revoke {
                    Ok((status, text)) => Ok(HttpResponse { status: *status, body: text.clone().into_bytes() }),
                    Err(e) => Err(e.clone()),
                };
            }
            // everything below needs the bearer token
            if !headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer AT") {
                return Ok(HttpResponse { status: 401, body: b"{}".to_vec() });
            }
            if url.starts_with(&format!("{}/files?q=", DRIVE)) {
                if self.list_status != 200 {
                    return Ok(HttpResponse { status: self.list_status, body: b"{\"error\":{\"message\":\"Boom\",\"errors\":[{\"reason\":\"backendError\"}]}}".to_vec() });
                }
                let q = urldecode(url.split("q=").nth(1).unwrap().split('&').next().unwrap());
                if q.contains("mimeType") {
                    return ok(if self.folder_exists { json!({"files": [{"id": "FOLDER", "name": FOLDER_NAME}]}) } else { json!({"files": []}) });
                }
                assert!(q.contains("'FOLDER' in parents"), "{}", q);
                let f: Vec<Value> = self.files.borrow().iter().map(|(i, n)| json!({"id": i, "name": n})).collect();
                return ok(json!({"files": f}));
            }
            if method == "POST" && url == format!("{}/files?fields=id", DRIVE) {
                assert!(body_s.contains("application/vnd.google-apps.folder"));
                return ok(json!({"id": "NEWFOLDER"}));
            }
            if method == "POST" && url.starts_with(UPLOAD) {
                assert!(headers.iter().any(|(k, v)| k == "Content-Type" && v == &format!("multipart/related; boundary={}", BOUNDARY)));
                let name = body_s.split("\"name\":\"").nth(1).unwrap().split('"').next().unwrap().to_string();
                let id = format!("id-{}", name);
                self.files.borrow_mut().push((id.clone(), name));
                return ok(json!({"id": id}));
            }
            if method == "GET" && url.contains("alt=media") {
                return Ok(HttpResponse { status: 200, body: "{\"projects\":[]}".as_bytes().to_vec() });
            }
            if method == "DELETE" {
                let id = url.rsplit('/').next().unwrap();
                self.files.borrow_mut().retain(|(i, _)| i != id);
                return Ok(HttpResponse { status: 204, body: vec![] });
            }
            Ok(HttpResponse { status: 400, body: b"{}".to_vec() })
        }
    }

    fn cfg() -> ClientConfig {
        ClientConfig { client_id: "cid.apps.googleusercontent.com".into(), client_secret: "sec".into() }
    }

    #[test]
    fn sign_in_end_to_end() {
        let fake = Fake::new();
        let opened = RefCell::new(String::new());
        let result = std::thread::scope(|_| {
            // the "browser": reads the auth address, calls the loopback back with the right state
            let open = |url: &str| {
                *opened.borrow_mut() = url.to_string();
                let q = url.split('?').nth(1).unwrap();
                let get = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|(n, _)| *n == k).map(|(_, v)| urldecode(v)).unwrap();
                let port: u16 = get("redirect_uri").rsplit(':').next().unwrap().parse().unwrap();
                let state = get("state");
                let path: &'static str = Box::leak(format!("/?code=THECODE&state={}", urlencode(&state)).into_boxed_str());
                browser_later(port, path);
            };
            sign_in(&fake, &cfg(), &open, &AtomicBool::new(false), Duration::from_secs(10))
        });
        assert_eq!(result.unwrap(), "RT");
        let calls = fake.calls.borrow();
        let (m, u, b) = &calls[0];
        assert_eq!((m.as_str(), u.as_str()), ("POST", TOKEN_URL));
        for part in ["code=THECODE", "grant_type=authorization_code", "client_secret=sec", "client_id=cid.apps.googleusercontent.com"] {
            assert!(b.contains(part), "{} missing in {}", part, b);
        }
        // the verifier sent matches the challenge in the opened address
        let verifier = b.split('&').find_map(|p| p.strip_prefix("code_verifier=")).unwrap();
        let chal = b64url(&sha256(verifier.as_bytes()));
        assert!(opened.borrow().contains(&format!("code_challenge={}", chal)));
    }

    #[test]
    fn token_errors() {
        let mut f = Fake::new();
        f.token_status = 400;
        f.token_body = "{\"error\":\"invalid_grant\"}".into();
        let e = refresh_access(&f, &cfg(), "RT").unwrap_err();
        assert!(e.reauth && e.msg.contains("Connect again"));
        f.token_body = "{\"error\":\"invalid_client\"}".into();
        assert!(refresh_access(&f, &cfg(), "RT").unwrap_err().msg.contains("client id or secret"));
        f.token_status = 200;
        f.token_body = "{\"access_token\":\"AT\"}".into(); // no refresh token
        assert_eq!(exchange_code(&f, &cfg(), "c", "v", "r").unwrap().refresh, None);
        let mut c = cfg();
        c.client_secret.clear();
        let f = Fake::new();
        refresh_access(&f, &c, "RT").unwrap();
        assert!(!f.calls.borrow()[0].2.contains("client_secret"));
    }

    #[test]
    fn backup_uploads_then_prunes_to_ten() {
        let f = Fake::new();
        for i in 1..=12 {
            f.files.borrow_mut().push((format!("old{}", i), format!("projects-202611{:02}-100000.json", i)));
        }
        f.files.borrow_mut().push(("other".into(), "notes.txt".into())); // never touched
        let r = backup(&f, &cfg(), "RT", "{\"projects\":[1]}", "20261125-132405").unwrap();
        assert_eq!(r, BackupResult { name: "projects-20261125-132405.json".into(), kept: 10, deleted: 3, folder: "FOLDER".into() });
        let left: Vec<String> = f.files.borrow().iter().map(|x| x.1.clone()).collect();
        assert_eq!(left.len(), 11);
        assert!(left.contains(&"notes.txt".to_string()) && left.contains(&"projects-20261125-132405.json".to_string()));
        assert!(!left.contains(&"projects-20261103-100000.json".to_string()) && left.contains(&"projects-20261104-100000.json".to_string()));
        // refresh first, upload before any delete
        let log = f.log();
        assert_eq!(log[0], format!("POST {}", TOKEN_URL));
        let up = log.iter().position(|l| l.starts_with(&format!("POST {}", UPLOAD))).unwrap();
        let del = log.iter().position(|l| l.starts_with("DELETE")).unwrap();
        assert!(up < del);
        assert!(f.calls.borrow()[up].2.contains("{\"projects\":[1]}") && f.calls.borrow()[up].2.contains("\"parents\":[\"FOLDER\"]"));
    }

    #[test]
    fn missing_folder_is_created_and_failed_upload_deletes_nothing() {
        let mut f = Fake::new();
        f.folder_exists = false;
        let a = refresh_access(&f, &cfg(), "RT").unwrap();
        assert_eq!(ensure_folder(&f, &a).unwrap(), "NEWFOLDER");
        // upload rejected (bad token): nothing is deleted
        let f = Fake::new();
        f.files.borrow_mut().push(("a".into(), "projects-20260101-000000.json".into()));
        let e = upload_backup(&f, "WRONG", "FOLDER", "x.json", "{}").unwrap_err();
        assert!(e.reauth);
        assert_eq!(f.files.borrow().len(), 1);
    }

    #[test]
    fn list_fetch_and_labels() {
        let f = Fake::new();
        f.files.borrow_mut().push(("1".into(), "projects-20261101-100000.json".into()));
        f.files.borrow_mut().push(("2".into(), "projects-20261125-132405.json".into()));
        f.files.borrow_mut().push(("3".into(), "readme.txt".into()));
        let l = list(&f, &cfg(), "RT").unwrap();
        assert_eq!(l.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["2", "1"]); // newest first, other files hidden
        assert_eq!(l[0].label(), "2026-11-25 13:24:05");
        assert_eq!(BackupFile { id: "x".into(), name: "weird.json".into() }.label(), "weird.json");
        assert_eq!(fetch(&f, &cfg(), "RT", "2").unwrap(), "{\"projects\":[]}");
    }

    #[test]
    fn drive_info_file() {
        let i = DriveInfo { last_backup: "2026-12-04T14:49:03".into(), folder: "1AbC_d-9".into() };
        assert_eq!(parse_info(&info_text(&i)), i);
        assert_eq!(last_backup_label(&i.last_backup), "2026-12-04 14:49");
        assert_eq!(last_backup_label(""), "");
        // damaged, foreign or hostile content gives "nothing known" (the folder id goes into an address)
        assert_eq!(parse_info("garbage"), DriveInfo::default());
        assert_eq!(parse_info("[]"), DriveInfo::default());
        assert_eq!(parse_info("{\"folder\":\"../../evil?x=1\",\"last_backup\":\"2026-12-04T14:49:03\"}").folder, "");
        assert_eq!(parse_info("{\"last_backup\":5}").last_backup, "");
    }

    #[test]
    fn disconnect_revokes_at_google() {
        let f = Fake::new();
        revoke(&f, "RT").unwrap();
        let calls = f.calls.borrow();
        assert_eq!((calls[0].0.as_str(), calls[0].1.as_str()), ("POST", REVOKE_URL));
        assert_eq!(calls[0].2, "token=RT");
        drop(calls);
        // already revoked / expired: nothing left to do
        let mut f = Fake::new();
        f.revoke = Ok((400, "{\"error\":\"invalid_token\"}".into()));
        assert!(revoke(&f, "RT").is_ok());
        // Google not reachable: an error, so the app keeps the sign-in
        let mut f = Fake::new();
        f.revoke = Err("Network error: cannot reach the server (code 12007). Check the internet connection, firewall or proxy.".into());
        assert_eq!(revoke(&f, "RT").unwrap_err().msg, "Could not connect to Google. Check your internet connection (or firewall / proxy) and try again.");
        f.revoke = Ok((500, "".into()));
        assert_eq!(revoke(&f, "RT").unwrap_err().msg, "Server down (HTTP 500). Try later.");
        f.revoke = Ok((403, "{}".into()));
        assert!(revoke(&f, "RT").unwrap_err().msg.contains("did not confirm"));
    }

    #[test]
    fn no_connection_messages_are_plain() {
        assert!(net("Network error: cannot reach the server (code 12029). Check the internet connection, firewall or proxy.".into()).msg.starts_with("Could not connect to Google."));
        assert_eq!(net("Network error: the request timed out (code 12002). Try again in a moment.".into()).msg, "Google did not answer in time. Try again in a moment.");
        // other texts (certificate explanations) pass through unchanged
        let t = "Network error: cannot verify the server's security certificate (code 12045). Usually...";
        assert_eq!(net(t.into()).msg, t);
    }

    #[test]
    fn the_folder_can_be_found_without_creating_it() {
        let mut f = Fake::new();
        f.folder_exists = false;
        assert_eq!(open_folder(&f, &cfg(), "RT").unwrap(), None);
        assert!(!f.log().iter().any(|l| l.starts_with(&format!("POST {}/files", DRIVE)))); // nothing created
        let f = Fake::new();
        assert_eq!(open_folder(&f, &cfg(), "RT").unwrap(), Some("https://drive.google.com/drive/folders/FOLDER".into()));
        assert_eq!(folder_url("a b"), "https://drive.google.com/drive/folders/a%20b");
    }

    #[test]
    fn drive_errors_are_readable() {
        let r = |status: u16, body: &str| http_error(&HttpResponse { status, body: body.as_bytes().to_vec() }).msg;
        assert!(r(403, "{\"error\":{\"message\":\"Google Drive API has not been used in project 1 before or it is disabled.\",\"errors\":[{\"reason\":\"accessNotConfigured\"}]}}").contains("not enabled"));
        assert_eq!(r(521, ""), "Server down (HTTP 521). Try later.");
        assert_eq!(r(403, "{\"error\":{\"errors\":[{\"reason\":\"storageQuotaExceeded\"}]}}"), "Your Google Drive is full.");
        assert_eq!(r(418, ""), "Google returned HTTP 418.");
        assert!(http_error(&HttpResponse { status: 401, body: vec![] }).reauth);
        let mut f = Fake::new();
        f.list_status = 500;
        assert_eq!(list(&f, &cfg(), "RT").unwrap_err().msg, "Server down (HTTP 500). Try later.");
    }
}
