//! "Drive backup..." window (opened from Settings): connect a Google account, back up the project
//! list to the user's own Google Drive, restore from one of the last backups.
//!
//! The network work runs on a worker thread; it leaves its result in an inbox that a timer on the
//! window polls, so the window never freezes (the browser sign-in can take minutes).

use crate::dialogs::{child, make_dialog, run_modal, Dlg};
use crate::ui::App;
use crate::winutil::*;
use github_release_tracker::cloud::{self, BackupFile, BackupResult, ClientConfig, CloudError, DriveInfo};
use std::path::PathBuf;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const ID_FIRST: i32 = 601;
pub const ID_LAST: i32 = 610;
pub const TIMER: usize = 901;
const ID_STATUS: i32 = 600;
const ID_CONNECT: i32 = 601;
const ID_BACKUP: i32 = 602;
const ID_RESTORE: i32 = 603;
const ID_CLOSE: i32 = 604;
const ID_FOLDER: i32 = 605;
const ID_NOTE: i32 = 302; // the dialog procedure draws this id in the muted colour
const BS_PUSHBUTTON: u32 = 0;
const MENU_BASE: u32 = 700;
const CONFIG_FILE: &str = "google-oauth.json";
const TOKEN_FILE: &str = "google-drive.dat";

enum Msg {
    Connected(String),
    Revoked(Result<(), CloudError>),
    Folder(Option<String>), // browser address of the backup folder, None = there is none yet
    Backed(BackupResult),
    Listed(Vec<BackupFile>),
    Fetched(String, String), // label, text
    Failed(CloudError),
}

pub struct Cloud {
    pub cancel: Arc<AtomicBool>,
    inbox: Arc<Mutex<Option<Msg>>>,
    busy: std::cell::Cell<bool>,
    listed: std::cell::RefCell<Vec<BackupFile>>,
}

impl Default for Cloud {
    fn default() -> Self {
        Cloud { cancel: Arc::new(AtomicBool::new(false)), inbox: Arc::new(Mutex::new(None)), busy: std::cell::Cell::new(false), listed: Default::default() }
    }
}

// ---------------------------------------------------------------------------
// Files next to projects.json
// ---------------------------------------------------------------------------
fn dir_of(app: &App) -> PathBuf {
    app.data_path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

/// google-oauth.json is looked for next to projects.json, then next to the exe.
fn load_client(app: &App) -> Result<ClientConfig, String> {
    let mut places = vec![dir_of(app).join(CONFIG_FILE)];
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join(CONFIG_FILE))) {
        places.push(d);
    }
    for p in &places {
        if let Ok(text) = std::fs::read_to_string(p) {
            return cloud::parse_client_config(&text).map_err(|e| format!("{} is not usable: {}.", CONFIG_FILE, e));
        }
    }
    Err(format!("{} was not found next to the app. See \"Google Drive backup\" in the README for the one-time setup.", CONFIG_FILE))
}

fn load_refresh(app: &App) -> Option<String> {
    let blob = std::fs::read(dir_of(app).join(TOKEN_FILE)).ok()?;
    String::from_utf8(dpapi(&blob, false)?).ok().filter(|s| !s.is_empty())
}

fn save_refresh(app: &App, token: &str) -> Result<(), String> {
    let blob = dpapi(token.as_bytes(), true).ok_or("Windows could not encrypt the sign-in.")?;
    std::fs::write(dir_of(app).join(TOKEN_FILE), blob).map_err(|e| e.to_string())
}

fn forget_refresh(app: &App) {
    let _ = std::fs::remove_file(dir_of(app).join(TOKEN_FILE));
}

/// Time and folder of the last backup made from this PC (google-drive-info.json).
fn read_info(app: &App) -> DriveInfo {
    std::fs::read_to_string(dir_of(app).join(cloud::INFO_FILE)).map(|t| cloud::parse_info(&t)).unwrap_or_default()
}

fn write_info(app: &App, info: &DriveInfo) {
    let _ = std::fs::write(dir_of(app).join(cloud::INFO_FILE), cloud::info_text(info));
}

fn forget_info(app: &App) {
    let _ = std::fs::remove_file(dir_of(app).join(cloud::INFO_FILE));
}

// ---------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------
pub fn show(app: &App, parent: HWND) {
    unsafe {
        let st = Dlg::new(app);
        // Tall enough for 4 lines of status and of note: the text wraps differently at every DPI and
        // font size, and a box that is too short cuts the last line off.
        let dlg = make_dialog(app, parent, "Google Drive backup", 440, 292, &st);
        if dlg.is_null() {
            return;
        }
        child(dlg, app, "STATIC", "Keep dated copies of your project list in your own Google Drive.", 0, 0, 610, 14, 14, 412, 18);
        child(dlg, app, "STATIC", "", 0, 0, ID_STATUS, 14, 40, 412, 66);
        child(dlg, app, "BUTTON", "Connect", WS_TABSTOP | BS_PUSHBUTTON, 0, ID_CONNECT, 14, 112, 124, 28);
        child(dlg, app, "BUTTON", "Back up now", WS_TABSTOP | BS_PUSHBUTTON, 0, ID_BACKUP, 144, 112, 124, 28);
        child(dlg, app, "BUTTON", "Restore...", WS_TABSTOP | BS_PUSHBUTTON, 0, ID_RESTORE, 274, 112, 124, 28);
        child(dlg, app, "BUTTON", "Open Drive folder", WS_TABSTOP | BS_PUSHBUTTON, 0, ID_FOLDER, 14, 146, 154, 28);
        child(
            dlg, app, "STATIC",
            "Only files this app creates are visible to it. The last 10 backups are kept. The sign-in is stored encrypted for your Windows user (google-drive.dat) and is never part of a backup.",
            0, 0, ID_NOTE, 14, 184, 412, 66,
        );
        child(dlg, app, "BUTTON", "Close", WS_TABSTOP | BS_PUSHBUTTON, 0, ID_CLOSE, 426 - 84, 258, 84, 24);
        refresh_ui(app, &st, dlg, None);
        SetTimer(dlg, TIMER, 200, None);
        run_modal(parent, dlg, &st, app);
    }
}

/// Sets the buttons and the status line. `text` replaces the status when given.
unsafe fn refresh_ui(app: &App, st: &Dlg, dlg: HWND, text: Option<&str>) {
    let cfg_ok = load_client(app);
    let connected = load_refresh(app).is_some();
    let busy = st.cloud.busy.get();
    let status = match text {
        Some(t) => t.to_string(),
        None => match &cfg_ok {
            Err(e) => e.clone(),
            Ok(_) if connected => {
                let last = cloud::last_backup_label(&read_info(app).last_backup);
                format!(
                    "Connected to Google Drive. Backups go to the folder \"GitHub Release Tracker\".\n{}",
                    if last.is_empty() { "No backup made from this PC yet.".to_string() } else { format!("Last backup from this PC: {}.", last) }
                )
            }
            Ok(_) => "Not connected. Click Connect to sign in with your Google account in the browser.".to_string(),
        },
    };
    SetWindowTextW(GetDlgItem(dlg, ID_STATUS), w(&status).as_ptr());
    SetWindowTextW(GetDlgItem(dlg, ID_CONNECT), w(if connected { "Disconnect" } else { "Connect" }).as_ptr());
    // Disconnect must work even when google-oauth.json is gone
    EnableWindow(GetDlgItem(dlg, ID_CONNECT), ((cfg_ok.is_ok() || connected) && !busy) as i32);
    EnableWindow(GetDlgItem(dlg, ID_FOLDER), (connected && !busy) as i32);
    EnableWindow(GetDlgItem(dlg, ID_BACKUP), (cfg_ok.is_ok() && connected && !busy) as i32);
    EnableWindow(GetDlgItem(dlg, ID_RESTORE), (cfg_ok.is_ok() && connected && !busy) as i32);
}

fn start<F>(app: &App, st: &Dlg, dlg: HWND, text: &str, work: F)
where
    F: FnOnce() -> Msg + Send + 'static,
{
    st.cloud.busy.set(true);
    st.cloud.cancel.store(false, Ordering::Relaxed);
    unsafe { refresh_ui(app, st, dlg, Some(text)) };
    let inbox = st.cloud.inbox.clone();
    std::thread::spawn(move || {
        let m = work();
        if let Ok(mut g) = inbox.lock() {
            *g = Some(m);
        }
    });
}

pub fn on_command(app: &App, st: &Dlg, dlg: HWND, id: i32) {
    if id == ID_CLOSE {
        st.done.set(true);
        return;
    }
    if st.cloud.busy.get() {
        return;
    }
    // These two do not need google-oauth.json.
    if id == ID_CONNECT {
        if let Some(refresh) = load_refresh(app) {
            // Disconnect: Google is told first, so that the access does not stay behind unnoticed
            let net = app.net.clone();
            start(app, st, dlg, "Disconnecting: telling Google to remove this app's access...", move || Msg::Revoked(cloud::revoke(&*net, &refresh)));
            return;
        }
    }
    if id == ID_FOLDER {
        let info = read_info(app);
        if !info.folder.is_empty() {
            shell_open(&cloud::folder_url(&info.folder));
            return;
        }
        let (cfg, refresh) = match (load_client(app), load_refresh(app)) {
            (Ok(c), Some(r)) => (c, r),
            (Err(e), _) => {
                unsafe { refresh_ui(app, st, dlg, Some(&e)) };
                return;
            }
            _ => return,
        };
        let net = app.net.clone();
        start(app, st, dlg, "Looking for the backup folder...", move || match cloud::open_folder(&*net, &cfg, &refresh) {
            Ok(u) => Msg::Folder(u),
            Err(e) => Msg::Failed(e),
        });
        return;
    }
    let cfg = match load_client(app) {
        Ok(c) => c,
        Err(e) => {
            unsafe { refresh_ui(app, st, dlg, Some(&e)) };
            return;
        }
    };
    let net = app.net.clone();
    match id {
        ID_CONNECT => {
            let cancel = st.cloud.cancel.clone();
            start(app, st, dlg, "Waiting for the sign-in in your browser... (closing this window cancels it)", move || {
                // the cancel flag is created by start() before the thread runs
                match cloud::sign_in(&*net, &cfg, &|url| shell_open(url), &cancel, Duration::from_secs(300)) {
                    Ok(t) => Msg::Connected(t),
                    Err(e) => Msg::Failed(e),
                }
            });
        }
        ID_BACKUP => {
            let refresh = match load_refresh(app) {
                Some(r) => r,
                None => return,
            };
            if app.data.borrow().projects.is_empty() {
                unsafe { refresh_ui(app, st, dlg, Some("There are no projects to back up yet.")) };
                return;
            }
            let content = app.export_text();
            let stamp = now_iso().replace(['-', ':'], "").replace('T', "-");
            start(app, st, dlg, "Backing up to Google Drive...", move || match cloud::backup(&*net, &cfg, &refresh, &content, &stamp) {
                Ok(r) => Msg::Backed(r),
                Err(e) => Msg::Failed(e),
            });
        }
        ID_RESTORE => {
            let refresh = match load_refresh(app) {
                Some(r) => r,
                None => return,
            };
            start(app, st, dlg, "Looking for backups...", move || match cloud::list(&*net, &cfg, &refresh) {
                Ok(l) => Msg::Listed(l),
                Err(e) => Msg::Failed(e),
            });
        }
        _ => {}
    }
}

pub fn on_timer(app: &App, st: &Dlg, dlg: HWND) {
    let msg = match st.cloud.inbox.lock() {
        Ok(mut g) => g.take(),
        Err(_) => None,
    };
    let msg = match msg {
        Some(m) => m,
        None => return,
    };
    st.cloud.busy.set(false);
    unsafe {
        match msg {
            Msg::Connected(token) => match save_refresh(app, &token) {
                Ok(()) => refresh_ui(app, st, dlg, Some("Connected. You can back up now.")),
                Err(e) => refresh_ui(app, st, dlg, Some(&format!("Signed in, but the sign-in could not be saved: {}", e))),
            },
            Msg::Revoked(Ok(())) => {
                forget_refresh(app);
                forget_info(app);
                refresh_ui(app, st, dlg, Some("Disconnected. Google was told to remove this app's access."));
            }
            Msg::Revoked(Err(e)) => refresh_ui(
                app, st, dlg,
                Some(&format!(
                    "{} Nothing was changed: the app is still connected. Try again when you are online, or remove \"GitHub Release Tracker\" in your Google account under Security > Third-party access.",
                    e.msg
                )),
            ),
            Msg::Folder(Some(url)) => {
                shell_open(&url);
                refresh_ui(app, st, dlg, None);
            }
            Msg::Folder(None) => refresh_ui(app, st, dlg, Some("There is no backup folder in your Google Drive yet. Click Back up now first.")),
            Msg::Backed(r) => {
                write_info(app, &DriveInfo { last_backup: now_iso(), folder: r.folder.clone() });
                let text = format!("Backed up as {} ({} backup(s) kept{}).", r.name, r.kept, if r.deleted > 0 { format!(", {} older removed", r.deleted) } else { String::new() });
                app.set_status(&text);
                refresh_ui(app, st, dlg, Some(&text));
            }
            Msg::Listed(list) => {
                if list.is_empty() {
                    refresh_ui(app, st, dlg, Some("No backups found in your Google Drive yet."));
                    return;
                }
                refresh_ui(app, st, dlg, Some("Choose the backup to restore..."));
                let picked = pick(dlg, &list);
                *st.cloud.listed.borrow_mut() = list.clone();
                let file = match picked.and_then(|i| list.get(i)) {
                    Some(f) => f.clone(),
                    None => {
                        refresh_ui(app, st, dlg, None);
                        return;
                    }
                };
                let (cfg, refresh) = match (load_client(app), load_refresh(app)) {
                    (Ok(c), Some(r)) => (c, r),
                    _ => {
                        refresh_ui(app, st, dlg, None);
                        return;
                    }
                };
                let net = app.net.clone();
                let label = file.label();
                start(app, st, dlg, &format!("Downloading the backup of {}...", label), move || match cloud::fetch(&*net, &cfg, &refresh, &file.id) {
                    Ok(t) => Msg::Fetched(label, t),
                    Err(e) => Msg::Failed(e),
                });
            }
            Msg::Fetched(label, text) => {
                refresh_ui(app, st, dlg, Some(&format!("Downloaded the backup of {}.", label)));
                app.import_text(dlg, &text); // same checks and Merge / Replace question as Import
                refresh_ui(app, st, dlg, None);
            }
            Msg::Failed(e) => {
                if e.reauth {
                    forget_refresh(app);
                }
                refresh_ui(app, st, dlg, Some(&e.msg));
            }
        }
    }
}

/// Popup list of backups (newest first); returns the chosen index.
unsafe fn pick(dlg: HWND, list: &[BackupFile]) -> Option<usize> {
    let menu = CreatePopupMenu();
    for (i, f) in list.iter().enumerate() {
        let text = format!("{}{}", f.label(), if i == 0 { "  (newest)" } else { "" });
        AppendMenuW(menu, MF_STRING, MENU_BASE as usize + i, w(&text).as_ptr());
    }
    let mut rc: RECT = std::mem::zeroed();
    GetWindowRect(GetDlgItem(dlg, ID_RESTORE), &mut rc);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, rc.left, rc.bottom, 0, dlg, null());
    DestroyMenu(menu);
    if cmd >= MENU_BASE as i32 && ((cmd as u32 - MENU_BASE) as usize) < list.len() {
        Some((cmd as u32 - MENU_BASE) as usize)
    } else {
        None
    }
}
