# DL development plan

1. Restrict all destructive work to a marked installation. Stage a full build, verify it and commit atomically.
2. Resolve the public production channel, interpret its package manifest, validate packages and support retry, repair and cancellation.
3. Keep a version-local JSON override file. Never borrow the standard configuration.
4. Send only the fixed Deepwoken link to the dedicated signed Player. Respect the single-instance restriction.
5. Define a shared reviewed registry and enforce types, supported values and mutually exclusive choices in Rust.
6. Build renderer controls and grouped optimizations on the same underlying settings.
7. Save built-in and custom profiles, preview and compare them.
8. Build the Svelte shell, local artwork, Windows integration and accessibility modes.
9. Add hardware reporting and optional session recording.
10. Exercise the core, UI and packaged Windows application. Record evidence separately from unverified behavior.

The December 11 Roblox guidance permits custom locations and allowlisted settings. The public WindowsPlayer response observed on December 16 was 0.751.0.7511591. The installer will resolve it at runtime. Shared account data, caches and in-game settings are outside DL's control. There will be no temporary writes to the standard installation. See FASTFLAGS.md for the research record.
