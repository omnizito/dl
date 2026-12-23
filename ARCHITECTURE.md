# How DL opens Deepwoken

DL is a single-instance desktop application. The frontend edits profiles, the desktop service owns durable state, and the core installs and starts a dedicated Player. This page describes Windows. [Linux](#linux) lists what differs. No component needs a Roblox password, session cookie, authentication ticket or game log.

## Request path

| Boundary | Responsibilities |
| --- | --- |
| [Svelte frontend](web/App.svelte) and [typed model](web/model.ts) | Seven English views share a draft and a registry. A snapshot holds committed state. A Tauri channel carries operation progress, visibility and Player exit events. |
| [Tauri host](src-tauri/src/main.rs) | Creates the main WebView, handles tray commands and secondary instances, and checks the calling window and origin. Only the exact `--launch` argument requests direct launch. |
| [Desktop service](desktop/src/lib.rs) | Deserializes a closed set of requests, validates settings and profiles, serializes operations and supplies snapshots. Native pickers handle folder selection and frame CSV input. |
| [Player workflow](desktop/src/player.rs) | Resolves production, coordinates recovery, installation, verification and launch, then watches the child process. |
| [Core](core/src/lib.rs) | Enforces storage boundaries, parses manifests and ZIPs, verifies packages, generates reviewed settings, searches for a server when asked and builds the fixed command. |

The [build script](scripts/build.mjs) embeds the Svelte output, CSS, font, mark and background in one local HTML file. The host checks for the `main` window and the `tauri.localhost` origin on HTTP or HTTPS with no extra port, at `/` or `/index.html`. It denies new windows. The frontend has no generic shell, arbitrary URL, file path or launch argument command. Source links are named entries from the registry.

The host uses Tauri’s blocking worker pool for service work. The operation mutex rejects competing changes. Snapshot and cancel requests bypass that mutex. Cancellation is cooperative, so an in-flight network or Windows call may need to return before progress stops. Closing DL during a busy operation restores the window and asks the user to wait or cancel. A separate watcher observes the child after launch.

## Storage boundaries

DL’s home is `%LOCALAPPDATA%\DeepwokenLauncher`. A custom parent changes only the dedicated Player location.

| Path under DL home | Data and lifetime |
| --- | --- |
| `Configuration\settings.json` | Preferences, profile library, selected parent and compatibility check. Written via a synced temporary file and replacement. |
| `Configuration\sessions.json` | Up to 50 completed local recordings, newest first. |
| `Logs\activity.json` | Up to 80 launcher activity messages. No Player log ingestion. |
| `Exports\` | Timestamped JSON profiles and CSV summaries. |
| `Packages\` | Content-addressed package cache and partial downloads. |
| `Roblox\` | Default dedicated root. A custom root is always `<chosen parent>\DL-Roblox`. |

[Storage checks](core/src/storage.rs) reject parent traversal, ambiguous components, network prefixes, links and junctions. [Installation location checks](core/src/install.rs) reject overlap with the standard local Roblox tree. An empty root can receive the `.dl-owned-v1` marker. Existing nonempty directories must already have the exact marker. The selected parent never becomes a deletion target.

The installer may **read** a matching package under standard `Roblox\Downloads`, copy it to DL and revalidate the copy. Diagnostics checks for version-shaped directories with a Player executable in the standard local Versions directory. Third-party managers may install elsewhere. DL does not redirect protocols, move standard installs or write to their configuration. Roblox may share other per-user state.

## Install, verify and recover

1. [Version resolution](core/src/version.rs) uses the [WindowsPlayer production endpoint](https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer). The upload ID must have a fixed prefix and 16 hexadecimal digits. The package manifest comes from `setup.rbxcdn.com`. Names map to fixed destinations. Duplicate, unknown, incomplete or oversized sets fail. The standard installer executable is skipped.
2. [WinHTTP](core/src/network.rs) uses three fixed HTTPS hosts for version, packages and the Roblox forum. Redirects are disabled. The [downloader](core/src/download.rs) checks size and manifest MD5 before use and tries a download at most three times. MD5 here matches the package manifest. Windows publisher trust is checked separately.
3. [Archive extraction](core/src/archive.rs) creates new files in `.staging` and validates ZIP bounds, names, methods, expanded sizes and CRCs. Only zero-length directory markers receive the production leading-slash normalization. Absolute file entries remain invalid.
4. [Integrity checks](core/src/integrity.rs) verify the Player’s Authenticode chain and Roblox Corporation publisher. The staged build gets a content-path configuration if missing, then a SHA-256 inventory in `.dl-files.json`. The receipt itself and version-local override file are excluded. DL rechecks production and single-Player status before committing.
5. The deployment journal `transaction.json` records the intended version. A same-version repair moves the old version to `.previous`, renames staging into place and replaces `current.json`. The journal allows recovery across the separate renames. A missing target can be restored from the previous directory. A promoted target must have a matching receipt and Player before recovery advances the pointer. Launch still requires verification.
6. Dedicated removal checks ownership and targets only known managed entries and DL cache names. It keeps unrelated root siblings and launcher state. The Windows NSIS package manages the launcher executable and license files separately.

## Launch and recording

[Self-update](core/src/selfupdate.rs) checks the project's latest GitHub release, follows one redirect to GitHub's asset hosts and verifies the installer against the release checksums before starting it. [Profiles](core/src/profiles.rs) and [flags](core/src/flags.rs) enforce the [reviewed choices](FASTFLAGS.md) in Rust. [Configuration](desktop/src/config.rs) also checks the most recent successful allowlist result. Automatic updates can be disabled. A stale build then requires a manual update.

The optional [wiki module](core/src/wiki.rs) reads text from one more fixed host, `deepwoken.fandom.com`, only while it is turned on. The [reader](web/wiki.ts) keeps text and page titles, never remote markup. Its [key](desktop/src/hotkey.rs) uses `RegisterHotKey`, not a keyboard hook.

[Isolation](core/src/isolation.rs) writes and reads back `Versions\<upload ID>\ClientSettings\ClientAppSettings.json` inside the active owned root. [Launch](core/src/launch.rs) locks the executable for reading, verifies its publisher again and checks for other Players before spawning it with its own working directory and exactly `--app --deeplink roblox://placeId=4111023553`. When better matchmaking finds a server, the link is `roblox://experiences/start?placeId=4111023553&gameInstanceId=<server UUID>` instead. There is no old-build selector or automatic gameplay input.

[Better matchmaking](core/src/matchmaking.rs) is optional and off by default. After verification and before launch, it uses three more fixed hosts, contacted only while it is on:

| Host | Use |
| --- | --- |
| `games.roblox.com` | Public list of open servers, up to eight pages. |
| `apis.rovalra.com` | Community service. Supplies the region list for the picker and the datacenter of each listed server. |
| `ipinfo.io` | Approximate location of the connection, only when the region is **Auto**. |

The search ranks servers by free places, then by distance from the chosen region or from the approximate location, then by player count. It starts no new page or region lookup after 20 seconds and keeps the best server found. If the chosen region has none, the nearest region with an open server is used. The saved region name is only compared with the region list and never sent. The server ID must be a plain UUID before it reaches the launch link. No request carries account data. Cancelling stops the launch. Any other failure starts the Player with the normal link, and Roblox chooses the server.

On 23 December 2026 RoValra had no region data for Deepwoken's servers, so the search finds no match there. Joining a chosen server is untested on Windows, and Deepwoken can move the player to another server after the menu.

[Windows integration](desktop/src/platform.rs) writes only the quoted current executable to the launcher’s startup value. Its shortcut worker uses a COM apartment and publishes a new link without replacing an existing name. Startup opens DL. The optional shortcut requests launch.

[Session recording](desktop/src/sessions.rs) samples Windows process time and peak working set every two seconds when enabled. The watcher writes the completed record after exit. PresentMon data enters only through a user-selected CSV. See [Testing](TESTING.md) for formulas and evidence limits.

## Linux

Linux support is experimental: starting Sober and joining Deepwoken are untested. The UI, requests, profiles, wiki, notebook and matchmaking are shared. [lib.rs](core/src/lib.rs) selects the files in [core/src/linux](core/src/linux) and [desktop/src/linux](desktop/src/linux) in place of the Windows modules with the same names.

Roblox has no Linux Player, so DL runs the Sober Flatpak (`org.vinegarhq.Sober`). Sober is closed source and unofficial.

| Part | Behavior on Linux |
| --- | --- |
| DL home | `$XDG_DATA_HOME/DeepwokenLauncher`, normally `~/.local/share/DeepwokenLauncher`. |
| Dedicated Player | One marked folder with mode 0700. `flatpak/` is a private Flatpak installation and `home/` is the home folder Sober sees. Shared Flatpak folders and links are rejected. |
| Source | [Installation](core/src/linux/install.rs) allows one remote, Flathub, with commit and summary signature checks on. DL checks this again before each update lookup and verification. |
| Verification | The deployed commit must match `current.json`, and `flatpak repair --dry-run` must report no damage. |
| Recovery | Flatpak keeps the previous build until a new one is complete. DL has no journal of its own here. |
| FastFlags | [Isolation](core/src/linux/isolation.rs) changes only `fflags` and `use_opengl` in the private Sober `config.json` and reads the file back. The Direct3D preference is not sent. |
| Launch | [Launch](core/src/linux/launch.rs) runs the private copy with the same fixed links. Any running Sober, including the user's own, blocks a launch. |
| Requests | [Transport](core/src/linux/transport.rs) uses the same fixed host list over rustls, with redirects off. |
| Self-update | Only the AppImage replaces itself. Other copies open the release page. |
| Wiki key | A key grab on X11. On Wayland, the desktop can run `DL --wiki`. |

Programs that DL starts from the AppImage do not inherit its library paths ([host.rs](core/src/linux/host.rs)).
