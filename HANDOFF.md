# DL · Deepwoken Launcher

**16 December 2026 · v0.1.0 · Windows 10/11 x64.** DL is an open-source launcher for Deepwoken (place `4111023553`). It runs the official Roblox Player in a dedicated installation with separate graphics profiles.

## Current state

- `release/` contains the rebuilt `DL.exe`, `DL_0.1.0_x64-setup.exe`, `LICENSE`, `THIRD_PARTY_NOTICES.md` and `SHA256SUMS.txt`. Both binaries are unsigned. The temporary per-user NSIS install, installed UI and removal passed. Releases are distributed on GitHub. DL 0.1.0 has no in-app launcher updater.
- The final `release\DL.exe --launch` reached character selection on Default. Verified the dedicated executable’s Roblox Corporation signature and production version `0.751.0.7511591`. No character was selected. DL returned to Ready. Both DL and the Player were closed after testing.
- The earlier Default → Low-End PC → Default comparison showed softer tree bark on Low-End PC. The last two sessions saved duration, CPU and peak RAM locally. No FPS capture or performance improvement was established. Default is restored and recording is off.
- No conventional standard Player was installed. Both Roblox protocols pointed to Froststrap. Its older signed Player was left closed. The separate executable, overrides and shared `GlobalBasicSettings_13.xml` hashes were unchanged across the comparison. Roblox may share settings, caches and sign-in.

## 0.1.1 (draft release built by GitHub Actions)

- **FastFlags** has three tabs. *Reviewed* keeps the earlier controls. *Use at your own risk* enables gray sky, paused voxelizer (No fog preset), grass distance and motion, and geometry distances with whole-number ranges validated in `core/src/flags.rs`. *Editor* is a Froststrap-style raw editor with paste (JSON or single lines), JSON file import and export, and copy. Only the 18 allowlisted identifiers are kept. DirectX 12 stays unavailable because no allowlisted selector exists.
- **Deepbind**: Settings → General can find or choose `Deepbind*.exe` with a native dialog (never through IPC) and open it after the Player starts. A Deepbind failure never fails the launch.
- **Home artwork and palette.** `assets/deepwoken.webp` is Deepwoken's primary thumbnail (universe 1359573625, image 115017775757320, artist SudoMesh) from the Roblox thumbnails API at its maximum 768×432. The hero text sits on the right so the characters stay visible, and the credit is shown. The teal palette was recolored to cold slate with an ember accent (`#e0907a`) taken from the cloak. Warning and error colors are unchanged. A saved accent equal to the old teal default migrates to the new default on startup. The logo and Windows icons were regenerated. The AI-made `tide.webp` was removed.
- Checked on Linux only: `npm run check`, `npm run build`, `cargo check --workspace --tests --target x86_64-pc-windows-msvc`, a scratch run of the new validation rules and a mocked-bridge render of the new views. `cargo test`, the packaged UI test (new risk and editor steps) and a live launch with Deepbind still need a Windows run. No new flag has visual evidence in Deepwoken.

- **Release 0.1.1.** Versions are bumped to 0.1.1. `.github/workflows/release.yml` builds on `windows-latest` for pushes to `main`, `claude/**` and `v*` tags: check, frontend build, `cargo test`, NSIS build, packaged UI test, checksums, then, for a tag or a commit message containing `[release]`, a **draft** release with notes from `.github/release-notes/`. On hosted runners the packaged UI test cannot connect to WebView2 (no interactive desktop), so that step is non-blocking there: run `npm test` on a Windows desktop and do a launch check before publishing the draft by hand. README screenshots are `verification/readme-*.webp`, rendered from the built UI with sample data.

## 0.1.2

- **Share codes** in Profiles (`shareCode`/`readShareCode` in `web/model.ts`), validated by the existing Rust `import`.
- **More risk presets**: Clean view, Short grass, Reduced geometry distance and Potato mode. All eight presets pass Rust validation. Their in-game effect is unverified.

## Unreleased

- **Build notebook.** `Notebook(Load|Save)` reads and validates `Configuration/notebook.json` (`desktop/src/notebook.rs`: 100 builds, the 16 attributes named on the wiki, 0 to 100 each). `web/notebook.ts` queues saves and DL waits for them before quitting. Share codes (`DLB1-`) are bounded on import and validated again in Rust on save. DL does not check game requirements or read characters from the game.
- **Compare.** `web/compare.ts` reads the character export that the user copies from Deepwoken and pastes. It matches talent and mantra names and is never saved or sent. An export can also become a build. Attributes are not read because `Stats` was empty in the only sample seen. Deepwoken Builder links are not supported: `api.deepwoken.co` answered 401 (API key required) or 404 for public build ids on 21 December 2026.
- Settings backups now include `notebook`. Older files without it still import. DL 0.1.7 and earlier reject files that contain it.

## 0.1.7

- **Modules page and Deepwoken Wiki.** Off by default (`Preferences.wiki`, `wikiKey`). `core/src/wiki.rs` calls the MediaWiki API on the fixed host `deepwoken.fandom.com`. `Wiki(Search|Page|Open)` accepts only a term or a title, needs the module on and runs outside the operation lock. `web/wiki.ts` turns the returned HTML into text blocks through an inert `DOMParser` document. No remote HTML, script, image or style is inserted, and the CSP is unchanged. Text is credited as CC BY-SA.
- **Wiki key.** `desktop/src/hotkey.rs` registers one key from a fixed list with `RegisterHotKey` (no keyboard hook) and only while the module is on. `configure` rolls back if the key is taken. `toggle_wiki` in `src-tauri/src/main.rs` shows DL on the wiki, or minimizes it when it already has focus.
- Modules are built in. DL does not load third-party module code.
- Checked with live API responses rendered in Chromium through a mocked bridge. The WinHTTP request, the key and focus over a running game have not been tried on a Windows desktop. An exclusive fullscreen game may cover or minimize.

## 0.1.6

- **Clean cache.** `Cache(Measure|Clear)`. `Installation::leftovers` lists `.staging`, `.previous` and complete `Versions/version-<16 hex>` folders other than the current build, and nothing while `transaction.json` waits for recovery. `desktop/src/cache.rs` adds `Packages/<32 hex>[.part]` and `Updates/DL_<semver>_x64-setup.exe[.part]` from DL's home. `storage::size` never follows reparse points. Measure is read-only and runs outside the operation lock. Clear needs the Player closed. The standard `%LOCALAPPDATA%\Roblox` is never read or changed.
- **Settings backup.** `Backup(Export|Import)`. `config::Backup` (`format: "dl-settings-1"`) holds the library, preferences, Deepbind and programs, not the Player location or allowlist records. Import uses the native dialog only, keeps the local `seen` value, drops program paths that fail `accepted`/`accepted_program` on this PC, writes the current settings to Exports first and validates the whole config before saving.
- **What's new.** `scripts/build.mjs` embeds `.github/release-notes/v*.md` (without the Files table) as `__NOTES__`. `readNotes` in `web/model.ts` renders headings, bullets, bold and code without HTML, and link targets are dropped. `Preferences.seen` records the last version shown. The page opens once after an update, not on a first run or a `--launch` start.
- Checked on Linux: `npm run check`, `npm run build`, `cargo check --workspace --locked --tests --target x86_64-pc-windows-msvc` and a mocked-bridge render at 1280×800 and 760×530. The new Rust tests and the packaged UI steps run on Windows.

## 0.1.5

- **Portable self-update.** Without `uninstall.exe` beside the executable, DL downloads `DL.exe` from the release next to itself as `.DL-<version>-update.exe`, checks size and SHA-256, renames the running file to `<name>.old`, moves the new file into place (rolling back if that fails), and starts it with `--updated <pid>`. `dl_desktop::finish_update` makes the new copy wait up to 30 s for that process before the single-instance check, then deletes the `.old` file. A folder DL cannot write to gives a clear error. Checked only by compiling and the temp-directory rename test, not yet on a real Windows update.

## 0.1.4

- **Launch with another profile.** `LaunchAs(name)` launches a saved profile once without changing the active one. The profile is validated like a normal launch.
- **Other programs.** `config.programs` holds up to 8 executables chosen only through the native dialog (`Program(Add|Remove|Enable)` never carries a path). Roblox Player file names and DL itself are refused. Each starts after the Player unless a process with the same file name runs. A failure is reported without failing the launch. Programs are started without arguments, so launchers that need arguments (Discord's `Update.exe`) should be replaced by the program itself.

## 0.1.3

- **DL self-update.** `core/src/selfupdate.rs` reads `api.github.com/repos/omnizito/dl/releases/latest`, requires a final release with `DL_<version>_x64-setup.exe` and `SHA256SUMS.txt`, follows one redirect only to `release-assets.githubusercontent.com` or `objects.githubusercontent.com`, checks size and SHA-256, saves to `%LOCALAPPDATA%\DeepwokenLauncher\Updates`, starts the installer and closes DL. The binaries are unsigned, so the checksum proves an intact download from the release, not the publisher. The startup check (`dlUpdates`, default on) is read-only and can run beside a Player operation. Parsing was checked against the real v0.1.1 release. The full download and install path was not run on Windows yet.

## Architecture

- `src-tauri/src/main.rs` owns the Tauri 2 window, local-origin checks, tray and single-instance handling. `desktop/src/lib.rs` validates typed requests and persists state under `%LOCALAPPDATA%\DeepwokenLauncher`. `player.rs` serializes installation and launch work. `platform.rs` and `sessions.rs` handle Windows integration and optional diagnostics.
- `core/src/` downloads current production packages, verifies checksums and signatures, stages replacements and recovers interrupted updates. `launch.rs` sends only the fixed Deepwoken link. `isolation.rs` writes overrides under `Roblox\Versions\<build>\ClientSettings` inside DL’s installation.
- `web/App.svelte` and `web/model.ts` connect seven views to Rust. Both use `core/registry.json` for reviewed flags. Keep the English Svelte 5, strict TypeScript, Tailwind and Lucide UI.

## Verification and fixes

Quality level offers a slider with every whole number from 1 through 21. The UI test covers the endpoints, saving an intermediate value and clearing it. The comparison between 1 and 21 showed post-processing and lighting differences at character selection. The effect of geometry presets and both grass controls remains unverified. See [FASTFLAGS.md](FASTFLAGS.md).

Vulkan and OpenGL are now selectable preferences in Graphics and FastFlags. The packaged UI test covers switching and clearing preferences while preserving texture settings. Both live launches reached character selection. Module inspection showed Vulkan loading and a likely Direct3D 11 fallback with OpenGL. The actual frame presentation API remains unverified. See [FASTFLAGS.md](FASTFLAGS.md).

Thirteen offline Rust tests, the isolated volatile registry test and both live checks passed. The shortcut test reads a real Shell Link in a temporary directory. Packaged WebView2 tests covered three window sizes, profile round-trips, tray restoration, cancellation, repair, verification and removal in disposable folders. The separate installer test accounts for Tauri’s three-byte NSIS marker and checks the installed files and UI. See [TESTING.md](TESTING.md) for scope and commands.

Fixed the Svelte select warning with reactive state. Production ZIPs failed on leading backslashes in empty directory records. `archive.rs` now normalizes only those markers and rejects absolute file paths.

## Remaining verification

1. If a separate current standard installation becomes available, verify its launch with the dedicated Player closed. Do not change handlers or launch the older third-party deployment.
2. The Windows tests used a disposable key and shortcut folder. A real Windows sign-in cycle, placement on a real desktop, interactive installer upgrade and a matching PresentMon capture were not tested. No individual override beyond the texture comparison has visual evidence.
3. Use [BUILD.md](BUILD.md) for locked rebuilds and [TESTING.md](TESTING.md) for checks. [README.md](README.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [FASTFLAGS.md](FASTFLAGS.md) cover use, internals and research. Preserve uncommitted changes and `.local/history`, the separate Git history.

**Constraints.** Follow `AGENTS.md`. Manage only marked DL files. Never alter standard Roblox, shortcuts or protocol handlers. Use current signed production files and reviewed allowlisted overrides. No concurrent Players, credentials, cookies, game logs, injection, bypasses, automation of gameplay, telemetry, ads or invented metrics.
