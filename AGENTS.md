# DL contributor instructions

Read HANDOFF.md before resuming work. Follow PLAN.md and inspect only the files needed for the current change. Keep the launcher in English.

## Project map

- The executable, window origin checks, tray and single-instance handling live in src-tauri.
- desktop owns the typed request contract, durable local preferences, session data and desktop integration. desktop/src/linux holds the Linux side. Keep long operations off the UI thread. Allow cancellation and snapshots during an operation.
- core owns the production installer, integrity checks, profiles and isolation. core/src/linux replaces the Player modules on Linux. lib.rs selects them by path. core/registry.json supplies the reviewed choices to Rust and the Svelte UI.
- web contains Svelte 5 and strict TypeScript. scripts/build.mjs embeds local assets into dist/index.html. Rebuild the frontend before compiling the application directly with Cargo.

## Isolation

Only manage the dedicated, marked Player installation. Never edit standard Roblox files, protocol handlers or shortcuts. On Windows, use the current signed WindowsPlayer deployment. On Linux, use the current Sober build signed by Flathub, in DL's own private Flatpak installation. Never change the user's Flatpak installations, their Sober or its sign-in. Never accept arbitrary launch arguments, URLs, download hosts or executable paths through IPC. Keep the single-Player check, version-local settings, staged replacement and signature checks in place.

Do not access passwords or game logs. Use the official Player for sign-in. No client modification, injection, bypasses, gameplay automation, telemetry or ads. Show unavailable metrics honestly. A successful process start or JSON read-back does not establish a join or in-game effect.

## Checks

Use the locked build instructions in BUILD.md. Run npm run check, npm run build, cargo test --workspace --locked and the packaged UI test after changes (npm test on Windows, npm run test:linux on Linux). Check shared code for both systems. TESTING.md separates disposable live installer tests from a real account session. Only use temporary, application-owned directories for automated removal and recovery tests.

The original local Git history is in .local/history. Preserve it and the user's untracked files. Do not clear .local or commit generated installers, dependency caches or personal test data.
