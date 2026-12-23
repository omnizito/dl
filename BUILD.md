# Build DL

The first sections cover Windows x64. For Linux, see [Build on Linux](#build-on-linux).

Run the PowerShell commands from the workspace root. Use the checked-in `Cargo.lock`, `package-lock.json`, frontend assets and notices. No global Tauri CLI is needed.

## Toolchain

Use the MSVC Rust toolchain for x86-64 Windows, Visual Studio C++ Build Tools with a Windows SDK, Node.js with npm, and the Microsoft Edge WebView2 Runtime. This build used Rust and Cargo 1.100.1, Node 26.15.0, npm 11.21.3 and the project’s Tauri CLI 2.13.1. Those are tested versions, not minimums.

The original workstation keeps the toolchain outside the default rustup location. This setup also works with a normal Rust installation already on PATH.

```powershell
$localRust = Join-Path $env:LOCALAPPDATA 'LumeDevelopment\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin'
if (Test-Path -LiteralPath (Join-Path $localRust 'cargo.exe')) {
    $env:Path = "$localRust;$env:Path"
}
$env:CARGO_HOME = Join-Path $PWD '.local\cargo'
rustc -V
cargo -V
node --version
npm.cmd --version
```

On a fresh checkout, install the locked packages. The first dependency fetch and first NSIS build need network access. Preserve `.local\history`, the separate original Git history. Do not clear `.local` to troubleshoot dependency issues.

```powershell
npm.cmd ci
if ($LASTEXITCODE) { throw 'npm install failed' }
cargo fetch --target x86_64-pc-windows-msvc --locked
if ($LASTEXITCODE) { throw 'Cargo fetch failed' }
```

## Check and build

Close other DL instances before packaging or running the UI suite. Build the frontend before invoking Cargo directly. The resulting `dist\index.html` embeds the Svelte application, Tailwind utilities, artwork and font. Opening that file in a browser does not provide the native bridge.

```powershell
npm.cmd run check
if ($LASTEXITCODE) { throw 'Svelte check failed' }
npm.cmd run build
if ($LASTEXITCODE) { throw 'Frontend build failed' }
cargo test --workspace --locked
if ($LASTEXITCODE) { throw 'Rust tests failed' }
npm.cmd run tauri -- build --bundles nsis --ci -- --locked
if ($LASTEXITCODE) { throw 'Windows build failed' }
node scripts/notices.mjs --check
if ($LASTEXITCODE) { throw 'Review the dependency notices' }
npm.cmd test
if ($LASTEXITCODE) { throw 'Packaged UI tests failed' }
```

The final `-- --locked` forwards the lockfile requirement to Cargo. Tauri also runs the frontend build hook. For a development window use `npm.cmd run tauri -- dev -- --locked`. The built app uses the normal local DL data unless a test explicitly gives it disposable directories.

## Notices and artifacts

Tauri copies `LICENSE` and `THIRD_PARTY_NOTICES.md` alongside the installed app. The checked-in notices allow the first build to run before Tauri populates its NSIS cache. The generator uses the locked Windows Cargo metadata, installed frontend packages, Inter license, the vendored webview2-rs license and Tauri’s local NSIS 3.13 and nsis_tauri_utils 0.6.1 notices. After a dependency change, review the list and upstream licenses, run `node scripts/notices.mjs`, inspect the result and rebuild the installer. If Tauri changes its cached tools, review their new versions before changing the generator.

Run the [installer and live checks](TESTING.md) separately. For a verified v0.1.10 build, stage only the two unsigned binaries and their notices. The commands below replace those generated files and the checksum list without clearing the folder.

```powershell
$ErrorActionPreference = 'Stop'
$setup = 'DL_0.1.10_x64-setup.exe'
$files = @('target\release\DL.exe',"target\release\bundle\nsis\$setup",'LICENSE','THIRD_PARTY_NOTICES.md')
New-Item -ItemType Directory -Path 'release' -Force | Out-Null
$sums = foreach ($source in $files) {
    $name = Split-Path -Leaf $source
    $dest = Join-Path 'release' $name
    Copy-Item -LiteralPath $source -Destination $dest -Force
    $hash = (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash
    if ($hash -ne (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash) { throw "Copy failed for $name" }
    "$($hash.ToLowerInvariant())  $name"
}
Set-Content -LiteralPath 'release\SHA256SUMS.txt' -Value $sums -Encoding Ascii
```

Distribute the notices with the portable build. Keep `release`, `dist`, `target`, dependency caches and personal test data out of source control. The checksum list identifies these specific artifacts. It does not authenticate a publisher.

## Build on Linux

Build on Ubuntu 24.04 x64. The packages then need that glibc version or a newer one. Use a current stable Rust toolchain and Node.js 22 or newer.

```bash
sudo apt-get install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev patchelf flatpak webkit2gtk-driver xdotool xvfb dbus-x11 busybox-static gnupg
```

```bash
npm ci && cargo fetch --locked
```

```bash
npm run check && npm run build && xvfb-run -a dbus-run-session -- cargo test --workspace --locked
```

```bash
npm run tauri -- build --ci -- --locked
```

```bash
node scripts/notices.mjs --linux --check
```

The `.deb` and AppImage are written to `target/release/bundle`. The first AppImage build downloads Tauri's packaging tools from GitHub. Without FUSE, set `APPIMAGE_EXTRACT_AND_RUN=1`. The AppImage includes Ubuntu libraries, so [tauri.linux.conf.json](src-tauri/tauri.linux.conf.json) adds the copyright files that the packaging tool leaves out and the common license texts.

## Release files

The [release workflow](.github/workflows/release.yml) builds each system in its own job. A last job writes one `SHA256SUMS.txt` for all files and creates the draft. Self-update finds its file by name in the release and in that list, so keep the Windows and Linux files in the same release.
