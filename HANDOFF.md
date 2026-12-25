# DL handoff

Updated 23 December 2026. Latest release: **v0.1.10**, drafted from `claude/sweet-ride-z0hlo7` and merged to `main`. It is published and is the first release with Linux files, marked experimental. The user publishes drafts by hand: this session type cannot. After it, the branch gained Deepwoken Builder import and build-to-build comparison (`web/builder.ts`), not merged or released.

## Objectives and current state

DL is an open-source launcher for Deepwoken (place `4111023553`) with separate FastFlag profiles and player tools. Stack: Tauri 2, Rust, Svelte 5, strict TypeScript.

- **Windows 10/11 x64:** released. Runs the official Roblox Player from its own installation.
- **Linux x64:** the user asked for support and for everything to work. DL installs, verifies and removes the real Sober from Flathub. **It has never started Sober or joined Deepwoken**, which needs a Linux desktop with a GPU and a Roblox account.

## Completed

**Windows:** Player install, update, verify, repair and launch; FastFlag editor, presets and share codes; self-update; settings backup; wiki with a global key; build notebook and **Compare**; companion programs. Better matchmaking ships off by default and has no effect yet.

**Linux:**

- Private Sober install, update, verify, repair, launch and removal through Flatpak.
- HTTPS transport, storage rules, hardware report, CPU/RAM recording, login entry, applications menu entry, X11 wiki key, `DL --wiki` for Wayland, AppImage self-update.
- Linux wording in the UI. Deepbind, DirectX, frame CSV and cache cleanup are hidden or marked unavailable.
- `.deb` (4 MB) and AppImage (79 MB), dependency notices, documentation, and a CI job that puts both systems in one release with one checksum list.

| Linux check on 23 December 2026 | Result |
| --- | --- |
| Full workspace tests, X11 key test, lifecycle test with real Flatpak and a local signed repository | Passed |
| `production_install`: real Sober from Flathub, never started | Passed in about a minute. Verification took 9 to 12 s |
| UI test on the plain binary, the installed `.deb` and the AppImage, with a stand-in for `flatpak` | Passed |
| Windows cross-check of the whole workspace, with tests | Passed |
| CI: Windows, Linux and combined checksum jobs | Passed at the first commit with the new workflow. Drafting a release is untested |

## Pending

**Linux**

- Start Sober for real: sign-in, join, FastFlags, server link.
- Test AppImage self-update, Wayland, tray, file dialogs, clipboard and NVIDIA on a real desktop.
- Remove the experimental wording in README, ARCHITECTURE and the release notes once a real launch works.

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

- **Flathub key.** `core/src/linux/flathub.gpg` has fingerprint `6E5C05D979C76DAF93C081354184DD4D907A7CAE`, matched against Flathub and unrelated GitHub projects. It expires on 14 June 2027. Before then, download it again and update the hash test in `install.rs`.
- **Sober versions.** Flathub gives Sober no version number, so DL shows the build date and a short commit.
- **FastFlags in Sober.** Its documentation lists `fflags` and `use_opengl` but calls `fflags` experimental and unsupported.
- **AppImage licenses.** linuxdeploy leaves out some copyright files. `tauri.linux.conf.json` adds them. Check again if the bundled libraries change.
- **Flatpak behavior already handled.** `flatpak ps` lists a closed app for about a second, so the idle check waits up to 3 s. `flatpak info` renames the commit label when an update is known. Deleting a remote loses its installed refs, so it is corrected in place. `repair --dry-run` always exits 0, so its text is read.
- **Better matchmaking.** RoValra had no region for the listed Deepwoken servers on 23 December 2026. Using the Roblox session cookie was proposed, not approved and not built.
- **UI test in Windows CI.** Hosted runners have no desktop. The step does not block, and its green mark proves nothing.
- **Game limits.** No allowlisted flag controls render distance at a fixed quality level or the time of day. Risk presets are unverified in Deepwoken.
- **Deepwoken Builder.** `api.deepwoken.co` needs a key. Some tools use the site's own proxy to avoid it; do not. Builder links are refused with instructions, and the user opens the file from the site's **Download JSON** button instead. Tested with invented data in the format the site's code defines, not yet with a real file. The site's robots.txt blocks Claude's crawler, so do not fetch it.
- **Character data.** `Stats` was empty in the only export sample.
- **Discord on Windows.** Choose `Discord.exe`, not `Update.exe`.
- **Backups.** DL 0.1.7 and earlier reject files with builds. DL 0.1.8 and earlier reject files from 0.1.9.

## Next steps

1. Ask the user to try the Linux files from v0.1.10 on a Linux PC with a GPU: install, sign-in, a Deepwoken launch, then a visible texture change.
2. Fix what fails, then ask whether to release.
3. Continue the Windows checks above.
4. No new module is approved. Suggested first: saved characters from exports.

## Constraints and requirements

- Follow [AGENTS.md](AGENTS.md).
- Never touch standard Roblox or Sober files, protocol handlers or existing shortcuts. No passwords, game logs, injection, bypasses, gameplay automation, telemetry or ads.
- No code uses account cookies or tokens. Ask before adding any use.
- Keep the launcher in English. State unverified effects as unverified.
- Reply in the language the user writes in (Portuguese earlier, English in the Linux request).
- The user dropped progress checklists. Do not add them back unless asked.
- Preserve `.local/history` and untracked user files. Do not commit binaries.
- Merge to `main` or release only when the user asks. The user publishes drafts by hand.

**Release:** update the version in `package.json`, `package-lock.json` (two entries), `tauri.conf.json`, three crate `Cargo.toml` files and `Cargo.lock`, plus links in `README.md` and `BUILD.md`. Add `.github/release-notes/v<version>.md`, push a commit with `[release]`, wait for the draft, then fast-forward `main`.

**Linux build and test packages (Ubuntu 24.04):** `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libxdo-dev`, `patchelf`, `flatpak`, `webkit2gtk-driver`, `xdotool`, `xvfb`, `dbus-x11`, `busybox-static`, `gnupg`. The Flatpak lifecycle test also needs a system D-Bus and `XDG_RUNTIME_DIR`.
