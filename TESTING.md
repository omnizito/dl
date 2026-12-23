# Testing DL

Sections 1 to 4 cover Windows. For Linux, see [Linux checks](#5-linux-checks).

Run these checks from the workspace root with the [build environment](BUILD.md). Keep the real Player and DL closed during automated tests. Only use fresh, application-owned temporary directories for installation, recovery and removal tests. Never point a test at a real Roblox installation.

## 1. Local and packaged checks

```powershell
npm.cmd run check
npm.cmd run build
cargo test --workspace --locked
npm.cmd run tauri -- build --bundles nsis --ci -- --locked
node scripts/notices.mjs --check
npm.cmd test
```

Stop on any nonzero exit. The Rust suite exercises the fixed destination and host origin, profiles and value rejection, unsafe directories and ZIP entries, cancellation, recovery on both sides of the directory swap, isolation, removal, persistence, concurrent snapshot and cancel requests, blocked flags and frame sample validation. The Shell Link test writes a real `.lnk` into a temporary directory, reads its target and `--launch` argument through COM, and checks that a second request leaves it intact.

[tests/ui.mjs](tests/ui.mjs) launches `target\release\DL.exe` with temporary local and roaming data, a separate WebView2 profile and a temporary loopback debugging port. Playwright attaches to this instance only. It tests typed request rejection, tray restoration through a second process, profile edits and transfers, diagnostics, appearance, keyboard navigation and horizontal overflow. It also checks a synthetic standard settings file for changes.

The three client sizes are 1080 × 730, 864 × 584 and 760 × 530 at emulated scale factors 1, 1.25 and 1.5. Screenshots from the disposable profile go in [verification](verification/). A failure screenshot may be left from an earlier run. Use the current process exit status to judge a run. For an optional idle sample, set `$env:DL_IDLE_TEST = '1'` only for the test. The debugger and WebView2 children affect this measurement.

## 2. Windows integration

```powershell
cargo test --locked -p dl-desktop startup_only_removes_its_own_quoted_command -- --ignored --nocapture
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\tests\installer.ps1
```

The startup test needs access to a new volatile registry key under the current user. It checks enable, disable, repeated calls, exact quoting and refusal to replace a different command. It never uses the real Windows Run key. The regular setting uses `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` and the value `DL.DeepwokenLauncher`.

Run [the NSIS test](tests/installer.ps1) only on a test machine with WebView2 already available and no installed copy of DL. The script checks for existing DL registrations, common paths and links. It installs the local package silently with `/NS` into a new temporary directory with a space in its name. It checks current-user registration, version and file hashes before running the packaged UI suite on the installed executable.

The [Tauri bundle marker](https://docs.rs/tauri-utils/2.11.1/src/tauri_utils/platform.rs.html) changes from `__TAURI_BUNDLE_TYPE_VAR_UNK` to `__TAURI_BUNDLE_TYPE_VAR_NSS` in the NSIS payload. The test computes the expected hash using that single substitution in memory. All other bytes must match. Neither executable is edited.

Cleanup invokes the test copy’s uninstaller with `/S /UPDATE` to preserve user shortcuts, jump lists and startup values. It checks that the folder and uninstall registration are gone, then removes only the newly created install-location key after checking its contents. It never requests deletion of application data. This does not cover the interactive wizard, upgrade over an existing installation or real Windows sign-in.

## 3. Disposable network checks

These checks contact the public Roblox endpoints and can download a complete Player more than once. They do not start a Player or require an account.

```powershell
cargo test --locked -p dl-core -- --ignored --nocapture --test-threads=1
if ($LASTEXITCODE) { throw 'Live core checks failed' }
$env:DL_LIVE_TEST = '1'
try {
    npm.cmd test
    if ($LASTEXITCODE) { throw 'Live UI checks failed' }
} finally {
    Remove-Item Env:DL_LIVE_TEST
}
```

- **live_registry** checks the bundled identifiers against the official post. Review any missing identifiers before changing the registry. Never make a check pass by accepting unknown values.
- **production_install** resolves production, stages and verifies a fresh signed deployment, writes a non-default configuration, verifies it again, reinstalls from the cache and removes the disposable copy.
- **DL_LIVE_TEST** adds update lookup, cancellation, repair, inventory and publisher verification, and dedicated uninstall to the packaged UI test. Recovery tests that deliberately interrupt a swap use synthetic files only.

## 4. Real account session

Keep this exercise separate from automation. Use the normal launcher with no test environment variables. Sign in only through Roblox. Never read credentials, cookies, account tokens or game logs. Do not select a character or automate gameplay for the launcher test.

1. Record the original selected profile and recording option. Close other Players. For an isolation check, compare hashes of existing settings files before and after without opening their contents.
2. Launch **Default**. Check the actual running executable’s dedicated path, version and Roblox Corporation signature. Observe the Player window for the sign-in or join outcome. A PID or JSON read-back cannot establish a join.
3. Close the Player normally and wait for DL to report closure. If a separate current standard installation exists, check it independently with DL’s Player closed. Leave third-party handlers alone. Do not install an additional Player just for this check.
4. In **Diagnostics**, enable **Record next launches** for the test and leave DL open. Select **Low-End PC** to change only the requested texture tier. Compare a stable surface after assets load, then close the Player and repeat with **Default**. Keep display and in-game settings constant. A visible change is evidence for the observed scene only.
5. Check both completed records and restore the original settings. Keep personal screenshots, captures and exported records out of the repository.

### Reading session results

Duration includes process startup and can include up to one polling interval after exit. CPU is cumulative process user and kernel time divided by elapsed time and available logical parallelism. RAM is the largest reported peak working set in MiB. Neither measures rendering speed.

For frame times, select the recorded session as A and use **Attach frame CSV**. Provide one PresentMon CSV of at most 64 MiB with `Application`, `ProcessID`, `SwapChainAddress` and either `MsBetweenPresents` or `FrameTime` in milliseconds. Use only `RobloxPlayerBeta.exe` rows for the recorded PID, one swap chain and the correct run. A PID can be reused. The file must contain 2 to 1,000,000 valid intervals. Leading empty, NA, N/A or zero intervals are skipped.

Average FPS is 1,000 divided by the mean interval. The 1% and 0.1% lows use the slowest 1% and 0.1% of intervals, rounding the count up, with at least 100 and 1,000 samples respectively. The chart keeps the maximum interval in each consecutive group, up to 300 points. The built-in tests use synthetic CSV data. A real graphics API, GPU load or FPS value cannot be inferred from the requested settings.

## 5. Linux checks

Use the packages from [Build on Linux](BUILD.md#build-on-linux). The automated tests use temporary folders and never start Sober.

```bash
xvfb-run -a dbus-run-session -- cargo test --workspace --locked
```

```bash
dbus-run-session -- cargo test --locked -p dl-core -- --ignored private_flatpak
```

```bash
xvfb-run -a cargo test --locked -p dl-desktop -- --ignored x11_key
```

```bash
npm run test:linux
```

- **private_flatpak** runs the real `flatpak` against a signed repository that the test creates. It covers install, update, a changed file, repair, launch, a redirected source and removal. In a container, start a system D-Bus first.
- **x11_key** takes and releases the wiki key on a private X11 display.
- **test:linux** drives the packaged program through WebKitGTK's WebDriver with a [stand-in for flatpak](tests/flatpak-stub.sh). Pass a path to test another copy, such as `npm run test:linux -- /usr/bin/DL` or the AppImage. Screenshots go in `verification/linux-*.png` and are not committed.
- **production_install** contacts Flathub and downloads Sober with its runtime. It never starts Sober: `cargo test --locked -p dl-core -- --ignored --nocapture production_install`.

Sign-in, joining Deepwoken, FastFlag effects, Wayland, the tray and file dialogs need a real Linux desktop with a GPU. Follow section 4 there. Compare the user's own `~/.var/app/org.vinegarhq.Sober` before and after without opening its contents.

## Windows results on 16 December 2026

| Scope | Observation |
| --- | --- |
| Locked builds and tests | Svelte checks, frontend build and NSIS build passed. 13 offline Rust tests passed. The isolated registry test and both live core tests passed separately. |
| Packaged UI | Portable and temporarily installed binaries passed all seven views at three sizes. The disposable live UI flow also passed. |
| NSIS | The first raw portable hash comparison failed. Accounting for the three bundle-marker bytes produced an exact match. Both notice files matched. Current-user install and removal checks passed. |
| Production | The live endpoint returned `0.751.0.7511591` and `version-dd5930ab197f4590`. All 18 reviewed identifiers appeared in the forum post. The build remains runtime-selected. |
| Real launches | The previous direct Default launch, Low-End PC and Default via the UI, and the final rebuilt `release\DL.exe --launch` with Default all reached character selection. Low-End PC showed softer bark and Default restored detail. The running executables were in DL’s version folder with valid Roblox Corporation signatures. No character was selected. |
| Session recording | Both completed sessions showed about 28 seconds, CPU and peak RAM. GPU, FPS, lows and frame times remained unavailable. Recording was turned back off and Default restored. No benchmark or FPS gain was established. |
| Separate installation | No standard Player was present in the usual Roblox Versions locations. The registered handler belonged to Froststrap and its signed Player was older than production. It was not launched. Its executable and override hashes and the shared settings hash were unchanged across the comparison. |

The recorded comparison preceded the Windows test refactor and the inclusion of installer notices. The final portable launch used recording off and returned to Ready on exit. Actual Windows sign-in startup, placement on the user’s real desktop, an independent standard Player launch, a hardware PresentMon capture and other individual override effects remain unverified.
