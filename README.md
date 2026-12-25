<div align="center">
  <img src="assets/icon.png" width="88" alt="DL logo">

  <h1>DL · Deepwoken Launcher</h1>

  <p>A Windows and experimental Linux launcher for Deepwoken with a dedicated Roblox Player and per-profile graphics settings.</p>

  <p><a href="https://github.com/omnizito/dl/releases/latest"><strong>Download</strong></a> · <a href="FASTFLAGS.md">FastFlags guide</a> · <a href="BUILD.md">Build from source</a></p>

  <img src="assets/deepwoken.webp" width="800" alt="Official Deepwoken thumbnail by SudoMesh: two travelers above a ruined city in the snow">
</div>

## Download

DL runs on **Windows 10 and 11 x64**. **Linux x64** support is [experimental](#linux). All builds are unsigned. The portable Windows build requires the Microsoft Edge WebView2 Runtime.

| Download | Use it to |
| --- | --- |
| [Windows installer](https://github.com/omnizito/dl/releases/download/v0.1.10/DL_0.1.10_x64-setup.exe) | Install DL for the current Windows user. |
| [Portable executable](https://github.com/omnizito/dl/releases/download/v0.1.10/DL.exe) | Run DL directly from a folder of your choice. Keep the executable in a stable location if you create shortcuts. |
| [Linux AppImage](https://github.com/omnizito/dl/releases/download/v0.1.10/DL_0.1.10_amd64.AppImage) | Run DL on Linux without installing it. Experimental. |
| [Linux .deb package](https://github.com/omnizito/dl/releases/download/v0.1.10/DL_0.1.10_amd64.deb) | Install DL on Ubuntu 24.04 or a compatible newer system. Experimental. |
| [SHA-256 checksums](https://github.com/omnizito/dl/releases/download/v0.1.10/SHA256SUMS.txt) | Verify the downloaded files. |

## Get started

1. Close any running Roblox Player and open DL. If you want to install the dedicated Player on another drive, choose a parent folder in **Settings → Roblox installation**. DL creates its own subfolder.
2. Select **Default** and click **Launch Deepwoken**. DL downloads or verifies the current signed Roblox Player and opens Deepwoken. This requires internet access and access to the experience.
3. Sign in through the official Roblox Player if prompted. When you change a graphics setting, click **Save** and relaunch the Player to apply it.

## What you can configure

- **Graphics profiles** with built-in presets, custom profiles, JSON import and export, and a side-by-side comparison.
- **Quality level from 1 to 21**, texture tiers, MSAA, DPI scaling, and fullscreen behavior. Graphics, FastFlags, and Optimization share the same profile.
- **FastFlag editor** in **FastFlags → Editor**. Add, edit and delete flags, paste a JSON object or single lines such as `Name=Value`, import or export a `.json` file, or copy the profile as JSON or lines. Only flags on the Roblox allowlist are kept, because Roblox ignores the rest.
- **Use at your own risk** flags in **FastFlags**: presets No fog, No grass, Still grass, Short grass, Clean view, Lowest and Reduced geometry detail, and Potato mode, plus grass and geometry distance fields. Their effect in Deepwoken is unverified, and they can hide visual cues.
- **Share profiles by code.** In **Profiles**, **Copy share code** copies a `DL1-…` code. A friend uses **Import code** to add it. DL validates every flag first.
- **DL updates itself.** On startup DL checks the latest GitHub release. In **Settings → General**, **Install** downloads the update and checks it against the release's `SHA256SUMS.txt`. The installed version runs the new installer. The portable `DL.exe` replaces itself in its folder and restarts. You can turn the startup check off.
- **Launch with another profile** from the menu under **Launch Deepwoken**, without changing the active profile.
- **Other programs** such as Discord or OBS can open with Deepwoken. Add up to 8 in **Settings → General**.
- **Deepbind** can open alongside Deepwoken. Set it up in **Settings → General**. (https://github.com/wodasher/deepbind)
- **Modules** adds optional tools inside DL. The first is the **Deepwoken Wiki**: search and read the community wiki as text, without ads or scripts. A key you choose (F8 by default) opens it while you play and returns to the game. It is off until you turn it on.
- **Build notebook** in **Modules**. Keep builds with attributes, Oath, weapon, armor, mantras, talents and notes, and share one with a `DLB1-…` code. **Import build** also reads the file from **Download JSON** in [Deepwoken Builder](https://deepwoken.co/builder). **Compare** checks a build against your character export from Deepwoken, a Builder file, a build code or another saved build. DL does not contact the Builder, and builds are stored on your PC.
- **Clean cache** in **Settings → Roblox installation** shows how much space DL's own downloads and older Player builds use, then deletes them. The current build and the standard Roblox folders are kept.
- **Back up DL settings** in **Settings → Advanced**. Export profiles, preferences, builds, Deepbind and other programs to one file and import it on another PC. DL saves your current settings in Exports before an import.
- **What's new** shows the release notes for each version, and opens once after DL updates.
- **Renderer preferences** for DirectX 11, Vulkan, and OpenGL, alongside Automatic. Roblox can choose to fall back. DL displays the requested renderer in the interface.
- **Installation management** with update checks, cancellation, file verification, repair, and removal of the dedicated Player.
- **Local diagnostics** with optional session duration, Player CPU, and peak RAM. Attach a matching PresentMon CSV for frame statistics.
- **Windows integration** with startup, a tray icon, and an optional Deepwoken desktop shortcut.

In **Profiles**, choose a preset or duplicate it to make your own. Use **Preview raw JSON** to see what the profile will write. **Ctrl+S** saves edits, and **Alt+1** through **Alt+7** switch views.

| Preset | Texture request | MSAA request |
| --- | --- | --- |
| Default | Roblox default | Roblox default |
| Competitive | High | 1× |
| Balanced | High | 2× |
| Maximum FPS | Low | 1× |
| Low-End PC | Low | Roblox default |
| Visual Quality | Highest | 4× |
| Custom | Roblox default | Roblox default |

Preset names describe the settings they request. Performance varies with hardware, drivers, and the Roblox Player version. The FastFlags guide lists available controls and live verification results. [FastFlags guide](FASTFLAGS.md)

## Linux

Linux x64 support is experimental. Installing and verifying Sober has been tested. Starting it, signing in and joining Deepwoken have not.

Roblox has no Linux Player. DL runs [Sober](https://sober.vinegarhq.org), a closed-source community app that Roblox does not support. DL installs its own copy from Flathub, with separate files, settings and sign-in, and leaves any Sober you already use unchanged.

- **Requirements:** Flatpak, and a distribution at least as recent as Ubuntu 24.04. The `.deb` package uses the system WebKitGTK. The AppImage carries its own.
- **Updates:** the AppImage updates itself. With the `.deb`, DL opens the release page.
- **Wiki key:** works on X11. On Wayland, bind a key to `DL --wiki` in your desktop settings.
- **Not available:** Deepbind, DirectX, frame CSV files and cache cleanup.
- **Data:** `~/.local/share/DeepwokenLauncher`.

## Screenshots

| Home | FastFlag editor |
| --- | --- |
| ![Home with the Launch Deepwoken button over the official snow thumbnail](verification/readme-home.webp) | ![FastFlag editor listing name and value rows with add, paste, import and export controls](verification/readme-editor.webp) |
| **Use at your own risk** | **Compact Graphics layout** |
| ![Use at your own risk tab with the No fog, No grass and Still grass presets](verification/readme-risk.webp) | ![The Graphics page in the compact layout, showing renderer preferences](verification/readme-compact.webp) |

Screenshots use sample data.

## Installation and data

DL installs the current production Roblox Player in a dedicated location and writes overrides inside that copy. Roblox can share sign-in state, caches, and some in-game settings across installations. DL stores its profiles, diagnostic records, and exports locally under `%LOCALAPPDATA%\DeepwokenLauncher`.

To move or remove the dedicated Player, close it and use **Settings → Roblox installation → Uninstall**. To remove the launcher itself, first turn off its Windows startup option and remove the optional Deepwoken shortcut if you created it. Then use Windows Installed Apps or remove the portable executable.

## Development

DL uses Rust and Tauri 2 for the application and Svelte 5 for the interface. [Build instructions](BUILD.md) · [Architecture](ARCHITECTURE.md) · [Testing](TESTING.md) · [Contributor guide](AGENTS.md)

DL is an independent project. Roblox and Deepwoken belong to their respective owners. [MIT license](LICENSE) · Third-party notices for [Windows](THIRD_PARTY_NOTICES.md) and [Linux](THIRD_PARTY_NOTICES_LINUX.md)
