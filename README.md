# GitHub Release Tracker (Rust edition)

A small, portable Windows app that tracks the latest release of the projects you care about (GitHub, GitLab, Codeberg, Gitea / Forgejo and self-hosted servers) and tells you when a new one appears. No account, no login, and no token needed.

> **Rewrite notice:** this project is a complete rewrite, in Rust with a native Win32 interface, of my earlier Python / tkinter app **[github-release-tracker](https://github.com/santosasarno-code/github-release-tracker)**. It has the same features and uses the same `projects.json`, so you can switch between the two without losing your list. The Python version stays available.

It ships as one small `.exe` with nothing to install.

🇮🇩 [Baca dalam Bahasa Indonesia](README.id.md)

## Features

- Add a project by pasting a GitHub URL or `owner/repo`
- **Other hosts, same way.** Paste the URL of a project on **GitLab** (`gitlab.com` or your own server, including groups and subgroups), **Codeberg**, **Gitea**, **Forgejo** or any self-hosted server of those. Public repositories only, no token. Only **official releases** are tracked: a project that has just tags (or nothing yet) is refused when you add it
- See the project name, repository, current release, publish date and status at a glance
- **Check for updates** refreshes every project; a newer release is highlighted as `Update available: v1.0 -> v1.1`
- **Mark as seen** clears the highlight once you have dealt with an update
- Double-click a project row (or use **Open release page**) to open its release page in your browser; double-clicking the **Project** name renames it instead
- **Rename** a project: click the pencil that appears when you hover it, or select it and press **F2**, or right-click > Rename, or double-click the name. *Reset name* brings the GitHub name back
- Click the **Project**, **Repository**, **Source**, **Published** or **Status** header to sort (click again to reverse)
- The **Source** column tells where each project lives (GitHub, GitLab, Codeberg, or your own server's address); click its header to sort by it. The search box matches it too.
- **Filter** the list: type in the search box (Ctrl+F jumps there, Esc clears it) to show only projects whose name or repository contains every word you typed, and/or pick *Show:* All projects / ★ Favorites / Updates available / Errors / Up to date / No releases. It only changes what is listed; nothing is removed or saved differently. The box shows "n of m".
- **Favorites**: right-click > *Add to favorites* (works on several selected rows; *Remove from favorites* when all selected already are). Favorites show a ★ before the name; the star is only drawn, so renaming, sorting and searching use the plain name. Show only them with *Show:* ★ Favorites.
- **Check selected** (right-click): re-check only the selected projects. *Check for updates* still checks all.
- **Copy version** (right-click, or **Ctrl+C**): copies the *Current release* text of the selected projects, one line each (for example `v1.2.3`, `v1.2.3 (pre-release)` or `v1.2.3 (tag)`). Projects without a release are skipped.
- A project that pushed a **tag before publishing its Release** shows `(tag)` and `(release not published yet)` until the Release exists, then updates by itself on the next check.
- A project whose repository was **deleted or made private** shows a red *Not found (deleted or private)* error, keeps its last known release, and recovers by itself when the repository is back. A server that is down shows *Server down (HTTP 5xx). Try later.*
- When the **GitHub rate limit** is reached the run stops, no single project is marked as an error, and the status bar says how many projects were not checked and when the limit resets. Add a token in Settings for a higher limit.
- The window **remembers its size, position (also which monitor) and maximized state**. If that monitor is gone it opens on the main one. To reset it, close the app and delete the `"window"` entry under `"settings"` in `projects.json`.
- **Import / Export** the list as `.json` (merge or replace on import; the token is never exported)
- **Light / dark** mode: click the moon / sun icon at the bottom right (starts with your Windows theme)
- Columns resize in proportion when you resize the window; drag a column border to change the proportions
- Per-monitor DPI aware; thin separator lines between rows and columns
- Portable: one `.exe`, no installer, no registry entries. Data is `projects.json` next to the exe (falls back to `%APPDATA%\GitHubReleaseTracker` if that folder is read-only)

The app only reads release information. It never downloads or installs anything.

## Keyboard and mouse

### Adding and filtering
| Action | How |
|---|---|
| Add the project in the top box | **Enter**, or the *Add project* button |
| Jump to the Filter box | **Ctrl+F** |
| Clear the filter (text and status) | **Esc** in the Filter box, or the *Clear* button |

### Selecting projects
| Action | How |
|---|---|
| Select one | Click a row |
| Add or remove one row from the selection | **Ctrl+click** |
| Select a range | **Shift+click**, or **Shift+Up / Down** |
| Jump to the first / last project | **Home** / **End** |
| Move the selection | **Up / Down** |
| Select every listed project | **Ctrl+A** |

Only the rows you can see are selected, so with a filter on, *Remove* and *Mark as seen* act on those rows only.

### Working with projects
| Action | How |
|---|---|
| Rename the selected project | **F2**, or double-click the **Project** name, or the pencil that appears when you hover a row, or right-click > Rename |
| Save / cancel a rename | **Enter** / **Esc** |
| Open the release page | Double-click any column except **Project**, or *Open release page* |
| Remove the selected projects | **Delete**, or *Remove* (always asks first) |
| Copy the current release text | **Ctrl+C**, or right-click > *Copy version* |
| Row menu | **Right-click** a row: Open release page, Open repository, Check selected, Copy version, Mark as seen, Add to favorites, Rename, Reset name, Include pre-releases, Remove. Right-clicking a row that is not selected selects it first |

### The list and window
| Action | How |
|---|---|
| Sort | Click the **Project**, **Repository**, **Source**, **Published** or **Status** header; click again to reverse |
| Resize a column | Drag the border in the header |
| Scroll | Mouse wheel |
| Copy the status text | **Right-click** the status bar > Copy |
| Text boxes | Right-click for Cut / Copy / Paste / Select all |
| Switch dark / light | The moon / sun button at the bottom right |

## What you need

| I want to... | You need |
|---|---|
| **Just use the app** | Windows 10 or 11 and an internet connection. Nothing else. |
| **Build the `.exe` myself** (`build.bat`) | [Rust](https://rustup.rs) (default "MSVC" option) and **Build Tools for Visual Studio** with the workload *Desktop development with C++* (it includes the Windows SDK). Internet for the first build (downloads a few crates). |

## Google Drive backup

Settings > **Drive backup...** keeps dated copies of your project list in your own Google Drive, so a lost PC does not lose the list. It is manual: **Back up now**, and **Restore...** (pick one of the last 10, then Merge or Replace like Import). The app only sees files it created itself (`drive.file` scope). Your GitHub token is never in a backup. The Google sign-in is stored encrypted for your Windows user in `google-drive.dat` (useless on another PC or Windows user: click Connect again there).

The app has no shared Google account of its own, so you create a free Google Cloud "OAuth client" once. Google changes its console now and then; the names below are what it showed at the time of writing.

### One-time setup

1. Open **https://console.cloud.google.com** and sign in with the Google account whose Drive you want to use. If you have no project yet, Google creates one called *My First Project*; you can use it (or make a new one with the project picker at the top).
2. **Enable the Drive API.** Menu **APIs & Services > Library**, search `Google Drive API`, open the result named exactly that and click **Enable**. The page should then show Status **Enabled** (a banner saying "you may need to create credentials" can be ignored).
3. **Configure the consent screen.** Open **Google Auth Platform** (menu, or search for it). Click **Get started** and fill in: App name (e.g. `GitHub Release Tracker`), User support email, Audience **External**, Contact email, accept the policy, **Create**. Google confirms with "OAuth configuration created!".
4. **Add yourself as a test user.** Google Auth Platform > **Audience**: the publishing status is *Testing*. Under *Test users* click **Add users**, enter the Google account you will sign in with, **Save**. Without this Google refuses the sign-in ("Access blocked").
5. **Create the client.** Google Auth Platform > **Clients** > **Create client**. Application type **Desktop app**, any name (e.g. `release-tracker-desktop`), **Create**.
6. **Download the JSON now.** In the dialog that appears click **Download JSON**. Google shows the client secret only once: later the client page only shows the end of it (`****ABCD`) and says that viewing and downloading secrets is no longer available. If you missed it, open the client and click **Add secret**, then download or copy the new secret when it appears. Keep the old secret enabled until the new one works.
7. **Install the file.** Rename the downloaded file to exactly `google-oauth.json` and put it next to `projects.json` (or next to the exe). If you only have the id and secret as text, create the file yourself:
   ```json
   { "client_id": "1234-abcd.apps.googleusercontent.com", "client_secret": "GOCSPX-..." }
   ```
8. Start the app: Settings > **Drive backup...**. It should say "Not connected". Click **Connect**; the browser opens. Pick your account. Because this is your own unverified Google project you will probably see "Google hasn't verified this app": that is expected, choose **Continue** (or **Advanced**, then continue). Allow access. The browser says you can close the tab and the window shows **Connected**.
9. Click **Back up now**, then look in your Drive for the folder **GitHub Release Tracker**.

Windows Firewall may ask once about the app: the sign-in uses a temporary local port (`127.0.0.1`) only to receive Google's answer. Allowing private networks is enough.

### Keep `google-oauth.json` safe, and reuse it on a new PC

- The file holds your client id and secret. It is not tied to one PC, so **the same file works on any of your computers**: no need to create a new client.
- **Keep a copy in a safe place** you control (a password manager, an encrypted folder or a USB drive). Do not put it on GitHub, in a public or shared folder, or in a chat. It is listed in `.gitignore`, which only protects against committing it by accident.
- **New PC:** copy `google-oauth.json` next to `projects.json` (or the exe), open Drive backup... > **Connect**, sign in again, then **Restore...** and choose Replace. `google-drive.dat` cannot be copied; connecting again creates a new one.
- **Lost or leaked?** Open the client in the console > **Add secret**, put the new secret into `google-oauth.json`, check that Connect works, then disable or delete the old secret.
- Without this file the Drive backup window only explains what is missing; nothing else in the app changes.

### Good to know

- While the Google project is in *Testing* status, Google may expire the sign-in after about 7 days; then click **Connect** again. Your backups stay in your Drive.
- Unused OAuth clients can be deleted by Google after about 6 months of inactivity (the console shows a notice); backing up now and then counts as use.
- To revoke the app completely: Google account > Security > third-party access > remove it. **Disconnect** in the app does this for you: it tells Google to revoke the access, then deletes the local sign-in (`google-drive.dat`). If Google cannot be reached, nothing changes and the app tells you.

### Problems

| What you see | Likely cause |
|---|---|
| "google-oauth.json was not found" | Wrong name (e.g. `client_secret_...json`) or not next to `projects.json` / the exe |
| "is not usable: client_id ..." | Not a Desktop-app client, or the file is incomplete |
| Google: "Access blocked" | Your account is not in *Test users* (step 4) |
| "Google rejected the client id or secret" | Old or wrong secret: use **Add secret** and update the file |
| "Google Drive API is not enabled in your Google Cloud project" | Step 2 was done in another project, or not at all |
| "Sign-in timed out" | The browser sign-in was not finished within 5 minutes: try again |
| "Google sign-in expired" | Click **Connect** again (see Testing status above) |
| "Could not connect to Google" | No internet, or a firewall / proxy blocks the app |

## Build it

1. Install the two things above, then open a **new** window.
2. Double-click `build.bat`.
3. The result is in `dist\`:
   - `GitHubReleaseTracker.exe`
   - `GitHubReleaseTracker.exe.sha256`
   - `release-notes-vX.Y.Z.md` (paste into the GitHub release)

See [RELEASING.md](RELEASING.md) for the release steps, including the GitHub Actions option.

By hand: `cargo test --lib` runs the logic tests, `cargo build --release` builds `target\release\github-release-tracker.exe`.

## Troubleshooting

| Problem | What to do |
|---|---|
| "Network error: cannot verify the server's security certificate" (also shown for a certificate problem on any check) | Windows does not trust the certificate GitHub presented. Usual causes: antivirus "HTTPS scanning" or a VPN / proxy that re-signs traffic, a wrong date or time on the PC, or Windows missing a root certificate it normally downloads on demand. Try: set the correct date and time, run Windows Update, open https://github.com once in Microsoft Edge, then check again. The app never turns certificate checks off, so there is no "ignore" option. |
| "A project shows `(release not published yet)`" | Its newest entry is only a tag; the Release has not been published yet. It updates by itself on a later check. |

## Settings and data

- `projects.json` is compatible with the Python version in both directions (custom names are ignored by Python versions older than 1.1.0).
- The optional GitHub token (Settings) is stored encrypted for your Windows user in `github-token.dat` next to `projects.json` (not inside `projects.json`), and is never exported or backed up. A token from an older `projects.json` is moved there automatically. Copied to another PC or Windows user the file is useless: enter the token again. The Python edition (1.7.0 and later) reads and writes the same file. Normal use does not need it: releases are read from GitHub's public feed. It is sent to `github.com` only, never to another host.
- Projects on other hosts are read through that host's public API (GitLab: `/api/v4/projects/<path>/releases`, Gitea / Forgejo / Codeberg: `/api/v1/repos/<owner>/<repo>/releases`). Draft releases and GitLab "upcoming" releases are ignored. For a server it does not know, the app tries the Gitea / Forgejo API first and then GitLab's, once, when you add the project. No token is ever sent to these hosts (the optional GitHub token is used for `github.com` only).
- Links stored in your data are only opened if they point to the project's own host.
- Other hosts: public repositories only (no token), official releases only (not bare tags), and there is no pre-release marker on GitLab. A self-hosted server with a certificate Windows does not trust is refused (the app never turns certificate checks off). A `http://` address is used only if you type it that way.
- Older versions (before this one) do not understand projects from other hosts: they skip them when reading `projects.json` and drop them when saving. Use the new version everywhere you share the file.

## Project layout

| Path | What it is |
|---|---|
| `src/lib.rs` | All logic without Windows code: parsing, release lookup, update detection, import/export, sorting. Unit-tested (`src/tests.rs`) |
| `src/ui.rs`, `src/dialogs.rs` | The Win32 windows |
| `src/http.rs` | HTTPS with WinHTTP |
| `app.rc`, `app.manifest`, `icon.ico`, `build.rs` | Icon, version info, DPI and modern-controls manifest |
| `build.bat`, `tools/release-notes.ps1` | Local build and release notes |
| `.github/workflows/build.yml` | Manual cloud build |

## License

MIT. See [LICENSE](LICENSE).
