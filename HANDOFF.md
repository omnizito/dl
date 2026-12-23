# DL handoff

Updated 23 December 2026. Latest release: **v0.1.9**.

## Objectives and current state

DL is an open-source Windows 10/11 x64 launcher for Deepwoken (place `4111023553`). It runs the official Roblox Player from its own installation, with separate FastFlag profiles, and adds tools for players. Stack: Tauri 2, Rust, Svelte 5 and strict TypeScript.

v0.1.9 is drafted by GitHub Actions and published by the user. Better matchmaking is included but has no effect in Deepwoken yet. See Known problems.

## Completed

- **Player:** install, update, verify, repair, remove, cache cleanup, launch with any profile, and up to 8 companion programs plus Deepbind.
- **FastFlags:** reviewed controls, at-your-own-risk presets, raw editor, JSON and line import/export, profile share codes (`DL1-`).
- **DL itself:** self-update for installed and portable copies, settings backup, What's new page.
- **Modules:** Deepwoken Wiki with a global key (F8 by default), build notebook with share codes (`DLB1-`), and comparison with a pasted Deepwoken character export.

## Pending

Not yet confirmed on a real Windows PC:

- Wiki requests through WinHTTP, and the wiki key over a running game. Exclusive fullscreen may cover DL or minimize the game.
- **Compare** with a complete character export. Only a shortened sample was tested.
- The full self-update flow, installed and portable.
- Companion programs, cache cleanup and settings import in normal use.
- The packaged UI test (`npm test`) since v0.1.1.
- `node scripts/notices.mjs --check`, which needs Windows paths.

Older gaps: a real Windows sign-in cycle for the startup option, a matching PresentMon capture, and coexistence with a current standard Roblox installation.

## Architectural decisions

- **Isolation.** DL manages only a folder carrying its marker. Replacements are staged and journaled, so an interrupted update recovers.
- **Narrow IPC.** Requests are typed in Rust. They never carry paths, URLs, hosts or launch arguments. Files and programs come from native dialogs.
- **Fixed hosts.** All traffic uses the `Host` list in `core/src/network.rs`, with redirects off. Self-update follows one redirect to a GitHub asset host.
- **Allowlist only.** `core/registry.json` is the shared source for Rust and the UI. It holds the 18 FastFlags that Roblox accepts. Others are rejected because the Player ignores them.
- **Unsigned binaries.** Self-update checks size and SHA-256 against the release. This proves an intact download, not the publisher. A copy is portable when no `uninstall.exe` sits beside it.
- **Wiki as text.** Remote HTML is parsed in an inert document and reduced to text blocks. No remote markup, script or image reaches the page, and the CSP stays closed.
- **Built-in modules only.** Third-party module code is not loaded. Shared content must be data that DL validates.
- **Hotkey.** `RegisterHotKey` with a fixed key list, active only while the wiki module is on. No keyboard hook.
- **User-supplied game data.** The character export is pasted by the user, compared in memory and never saved or sent, unless the user turns it into a build.

## Relevant files

| Path | Purpose |
| --- | --- |
| `core/src/install.rs`, `download.rs`, `launch.rs` | Dedicated Player: staging, recovery, packages, launch |
| `core/src/flags.rs`, `profiles.rs`, `core/registry.json` | Flag rules and profiles |
| `core/src/network.rs`, `selfupdate.rs`, `wiki.rs` | Fixed-host requests, DL updates, wiki API |
| `desktop/src/lib.rs` | `Request` contract and dispatch |
| `desktop/src/config.rs`, `notebook.rs` | Saved settings, backup format, builds |
| `desktop/src/player.rs`, `companion.rs`, `cache.rs`, `hotkey.rs` | Player operations, companion programs, cleanup, wiki key |
| `src-tauri/src/main.rs` | Window, tray, single instance, wiki key action |
| `web/App.svelte`, `web/model.ts` | Main UI, types and shared helpers |
| `web/Modules.svelte`, `wiki.ts`, `Notebook.svelte`, `notebook.ts`, `compare.ts` | Modules |
| `scripts/build.mjs` | Bundles the UI, assets and release notes into `dist/index.html` |
| `tests/ui.mjs`, `tests/installer.ps1` | Packaged UI and installer tests |
| `.github/workflows/release.yml`, `.github/release-notes/` | CI, test builds, draft releases |

User data is in `%LOCALAPPDATA%\DeepwokenLauncher`. See [ARCHITECTURE.md](ARCHITECTURE.md), [FASTFLAGS.md](FASTFLAGS.md), [BUILD.md](BUILD.md) and [TESTING.md](TESTING.md) for detail.

## Known problems and attempted solutions

- **UI test in CI.** Hosted runners have no desktop, so the test cannot reach WebView2 even with a 60 s timeout. The step does not block the build, and its green mark proves nothing. Run it on a Windows desktop.
- **Render distance.** With a fixed quality level, the in-game slider does not change render distance. The user confirmed that quality changes but distance does not. No allowlisted flag controls it. Streaming or a renderer change is likely but unproven.
- **Always daytime.** Not possible. The server sets the time of day and no allowlisted flag changes it.
- **Deepwoken Builder links.** `api.deepwoken.co` returned 401 (API key required) or 404 for public builds on 21 December 2026. Pasted exports and talent lists replace links. Do not bypass the key.
- **Attributes from exports.** `Stats` was empty in the only sample, so attributes are typed by hand.
- **Discord.** Programs start without arguments. Choose `Discord.exe`, not `Update.exe`.
- **Better matchmaking.** Off by default and without effect in Deepwoken. On 23 December 2026 RoValra returned no region for any of the 21 public servers of place `4111023553`, so `core/src/matchmaking.rs` finds no match and Roblox chooses. The same code path works with simulated data. The server link and ipinfo.io were not tested on Windows. Most players are in other places of the game, so a region choice may only affect the menu server.
- **Backup compatibility.** DL 0.1.7 and earlier reject settings files that contain builds.
- **Risk presets.** Their effect in Deepwoken is unverified.

## Next steps

1. Ask the user how the wiki key and **Compare** behaved in game, and fix what failed.
2. Run the pending Windows checks above.
3. Wait for the user to choose the next module. Suggested first: saved characters from exports, with a view of what changed since the last one. Wiki favorites would fit the same release. Other ideas offered: equipment summary, talent requirements, quick notes, timers and a session journal. None is approved.

The user dropped progress checklists. Do not add them back unless asked.

## Constraints and requirements

- Follow [AGENTS.md](AGENTS.md). Never touch standard Roblox files, protocol handlers or shortcuts. No passwords, game logs, injection, bypasses, gameplay automation, telemetry or ads.
- Keep the launcher in English. The user writes in Portuguese, so reply in Portuguese.
- State unverified effects as unverified.
- Preserve `.local/history` and untracked user files. Do not commit binaries or `release-download/`.
- Merge to `main` or release only when the user asks. The user publishes drafts by hand.

**Release steps:** set the version in `package.json`, `package-lock.json` (two entries), `tauri.conf.json`, the three crate `Cargo.toml` files and `Cargo.lock`. Update the links in `README.md` and `BUILD.md`, and add `.github/release-notes/v<version>.md`. Push a commit with `[release]` in its message, wait for the draft, then fast-forward `main`. Every CI run also uploads `DL-test-build` for 14 days.

**Checks without Windows:** `npm run check`, `npm run build`, and `cargo check --workspace --locked --tests --target x86_64-pc-windows-msvc`. Rust tests need Windows, so CI runs them.
