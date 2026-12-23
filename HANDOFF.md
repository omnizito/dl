# DL handoff

Updated 23 December 2026. Latest release: **v0.1.9** (`6ddb7f0`, Windows only). Linux support is in progress on branch `claude/beautiful-dirac-qvcba2`, not merged or released.

## Objectives and current state

DL is an open-source launcher for Deepwoken (place `4111023553`) with separate FastFlag profiles and player tools. Stack: Tauri 2, Rust, Svelte 5, strict TypeScript.

- **Windows 10/11 x64:** released. Runs the official Roblox Player from its own installation.
- **Linux x64:** the user asked for support and for everything to work. The code is written and works against test repositories. **It cannot install the real Sober yet**, because `core/src/linux/flathub.gpg` holds a throwaway test key. It has never run Sober or Deepwoken.

## Completed

**Windows (v0.1.9):** Player install, update, verify, repair and launch; FastFlag editor, presets and share codes; self-update; settings backup; wiki with a global key; build notebook and **Compare**; companion programs. Better matchmaking ships off by default and has no effect yet.

**Linux (branch):**

- Private Sober install, update, verify, repair, launch and removal through Flatpak.
- HTTPS transport, storage rules, hardware report, CPU/RAM recording, login entry, applications menu entry, X11 wiki key, `DL --wiki` for Wayland, AppImage self-update.
- Linux wording in the UI. Deepbind, DirectX, frame CSV and cache cleanup are hidden or marked unavailable.
- `.deb` (4 MB) and AppImage (79 MB) both build.

| Linux check | Result |
| --- | --- |
| Core tests; lifecycle test with real Flatpak and a signed local repository | Passed |
| X11 key test; `npm run check` | Passed |
| `npm run test:linux` on the release binary, with a stand-in for `flatpak` | Passed |
| Desktop tests | One failed on a non-executable fixture. Fixed, full suite not rerun |
| Windows cross-check | `core` and `desktop` passed. `src-tauri` not checked since its edits |
| Built `.deb` and AppImage | Never installed or started |

## Pending

**Linux**

- Replace the test key with Flathub's real public key.
- Run Sober for real: install, sign-in, join, FastFlags, server link.
- `THIRD_PARTY_NOTICES_LINUX.md` is a placeholder. `scripts/notices.mjs` only covers Windows.
- `.github/workflows/release.yml` has no Linux job. Linux files must be in the same release and in its `SHA256SUMS.txt`, or self-update cannot find them.
- README, BUILD, TESTING, ARCHITECTURE and AGENTS still describe Windows only.
- Test AppImage self-update, Wayland, tray, file dialogs, clipboard and NVIDIA. Review the Linux screenshots.

**Windows, not confirmed on a real PC**

- Launch with better matchmaking off and on, wiki requests and key over a running game, **Compare** with a complete export, both self-update paths, companion programs, cache cleanup, settings import.
- `npm test` since v0.1.1 and `node scripts/notices.mjs --check`.
- Older gaps: startup after a real sign-in, a matching PresentMon capture, coexistence with a current standard Roblox.

## Architectural decisions

- **Isolation.** DL manages only a folder with its marker. Windows replacements are staged and journaled.
- **Sober on Linux.** Sources agree that Roblox has no Linux Player and that its anti-cheat blocks the Windows one under Wine. Sober is closed source and unofficial, and the UI says so.
- **Private Flatpak.** `FLATPAK_USER_DIR` and `HOME` point inside the marked folder, so the user's own Sober, sign-in and link handlers stay untouched. Flathub must be the only source, with signature checks on.
- **Sober configuration.** DL owns only `fflags` and `use_opengl` in its `config.json` and keeps other options.
- **Same module interface per platform.** `lib.rs` selects Linux files by path, so `player.rs` and the UI are mostly shared.
- **Narrow IPC and fixed hosts.** Requests never carry paths, URLs, hosts or arguments. Redirects are off, except one to a GitHub asset host for self-update.
- **Allowlist only.** `core/registry.json` holds the 18 FastFlags Roblox accepts, shared by Rust and the UI.
- **Unsigned DL binaries.** Self-update checks size and SHA-256, which proves an intact download, not the publisher. On Linux only the AppImage replaces itself; other copies open the release page.
- **Modules.** Built in only. Wiki HTML is reduced to text. Character exports are pasted by the user and not saved unless turned into a build.
- **Matchmaking.** Roblox lists servers, RoValra gives regions, ipinfo.io the approximate location. Only a validated server UUID reaches the link.

## Relevant files

| Path | Purpose |
| --- | --- |
| `core/src/{install,download,launch,isolation,version}.rs` | Windows Player |
| `core/src/linux/` | Linux counterparts, `host.rs` (clean environment for other programs), `transport.rs` (HTTPS), `tests.rs` |
| `core/src/{paths,winhttp,windows_tests}.rs` | Windows code split out of shared files |
| `core/src/{flags,profiles,network,selfupdate,matchmaking,wiki}.rs` | Shared logic |
| `desktop/src/{lib,player,config,sessions,companion}.rs` | Requests, Player workflow, settings, recording |
| `desktop/src/{platform,hotkey}.rs`, `desktop/src/linux/` | Desktop integration for each platform |
| `src-tauri/src/main.rs`, `tauri.conf.json`, `tauri.linux.conf.json` | Window, tray, arguments, packaging |
| `web/` | UI. `App.svelte` and `model.ts` are the entry points |
| `tests/ui.mjs`, `tests/installer.ps1` | Windows UI and installer tests |
| `tests/ui-linux.mjs`, `tests/flatpak-stub.sh` | Linux UI test |

User data: `%LOCALAPPDATA%\DeepwokenLauncher` or `~/.local/share/DeepwokenLauncher`.

## Known problems and attempted solutions

- **Blocked hosts.** The cloud environment refused `sober.vinegarhq.org`, `dl.flathub.org` and `clientsettingscdn.roblox.com`. The user wants them requested with `update_environment` once work that does not need them is done. Not requested yet.
- **Flatpak behavior already handled.** `flatpak ps` lists a closed app for about a second, so the idle check waits up to 3 s. `flatpak info` renames the commit label when an update is known. Deleting a remote loses its installed refs, so it is corrected in place. `repair --dry-run` always exits 0, so its text is read.
- **Better matchmaking.** RoValra had no region for the listed Deepwoken servers on 23 December 2026. Using the Roblox session cookie was proposed, not approved and not built.
- **UI test in Windows CI.** Hosted runners have no desktop. The step does not block, and its green mark proves nothing.
- **Game limits.** No allowlisted flag controls render distance at a fixed quality level or the time of day. Risk presets are unverified in Deepwoken.
- **Character data.** `api.deepwoken.co` needs a key; do not bypass it. `Stats` was empty in the only export sample.
- **Discord on Windows.** Choose `Discord.exe`, not `Update.exe`.
- **Backups.** DL 0.1.7 and earlier reject files with builds. DL 0.1.8 and earlier reject files from 0.1.9.

## Next steps

1. Finish what needs no blocked host: rerun the desktop tests, cross-check the whole workspace for Windows, start the built packages, then do the Linux notices, CI job and documentation.
2. Request the three hosts. Replace the test key, checking it against a second source, and run the ignored `production_install` test in `core/src/linux/tests.rs`. Check how long verification takes on the full runtime.
3. Ask the user to try sign-in and a Deepwoken launch on a Linux PC with a GPU.
4. Continue the Windows checks above.
5. No new module is approved. Suggested first: saved characters from exports.

## Constraints and requirements

- Follow [AGENTS.md](AGENTS.md). Its "current signed WindowsPlayer" rule cannot apply on Linux; adjust the wording with the documentation.
- Never touch standard Roblox or Sober files, protocol handlers or existing shortcuts. No passwords, game logs, injection, bypasses, gameplay automation, telemetry or ads.
- No code uses account cookies or tokens. Ask before adding any use.
- Keep the launcher in English. State unverified effects as unverified.
- Reply in the language the user writes in (Portuguese earlier, English in the Linux request).
- The user dropped progress checklists. Do not add them back unless asked.
- Preserve `.local/history` and untracked user files. Do not commit binaries.
- Merge to `main` or release only when the user asks. The user publishes drafts by hand.

**Release:** update the version in `package.json`, `package-lock.json` (two entries), `tauri.conf.json`, three crate `Cargo.toml` files and `Cargo.lock`, plus links in `README.md` and `BUILD.md`. Add `.github/release-notes/v<version>.md`, push a commit with `[release]`, wait for the draft, then fast-forward `main`.

**Linux build and test packages (Ubuntu 24.04):** `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `patchelf`, `flatpak`, `webkit2gtk-driver`, `xdotool`, `xvfb`, `dbus-x11`, `busybox-static`, `gnupg`. The Flatpak lifecycle test also needs a system D-Bus and `XDG_RUNTIME_DIR`.
