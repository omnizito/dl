# Graphics profiles and FastFlags

Reviewed on 16 December 2026 for DL 0.1.0. DL resolves the current production deployment at launch. This review used WindowsPlayer `0.751.0.7511591`.

## What DL writes

[core/registry.json](core/registry.json) defines the groups, source links, disabled reasons and value tuples. The UI previews a draft. Rust validates the entire selected profile before applying it to the active **dedicated** version’s `ClientSettings\ClientAppSettings.json`. Values are JSON strings. A disabled setting is absent, and Default writes `{}`.

| Control | Identifiers | Accepted strings |
| --- | --- | --- |
| DirectX 11 preference | `FFlagDebugGraphicsPreferD3D11` | `"True"` |
| Vulkan preference | `FFlagDebugGraphicsPreferVulkan` | `"True"` |
| OpenGL preference | `FFlagDebugGraphicsPreferOpenGL` | `"True"` |
| Quality level | `DFIntDebugFRMQualityLevelOverride` | Whole numbers from `"1"` through `"21"` |
| Texture tier | `DFFlagTextureQualityOverrideEnabled` and `DFIntTextureQualityOverride` | `"True"` together with `"0"`, `"1"`, `"2"` or `"3"` for Low, Medium, High or Highest |
| MSAA | `FIntDebugForceMSAASamples` | `"1"` for single sampling, `"2"` or `"4"` |
| Disable DPI scaling | `DFFlagDisableDPIScale` | `"True"` |
| Alternate Alt+Enter handling | `FFlagHandleAltEnterFullscreenManually` | `"False"` |

### Use at your own risk

These groups are on the Roblox allowlist but change what the scene shows. They appear only in **FastFlags → Use at your own risk**, never in Graphics or the built-in profiles. Range groups accept each identifier on its own as a canonical whole number, so `"07"`, `"1.5"` and numbers outside the range fail.

| Control | Identifiers | Accepted strings |
| --- | --- | --- |
| Gray sky | `FFlagDebugSkyGray` | `"True"` |
| Pause voxelizer | `DFFlagDebugPauseVoxelizer` | `"True"` |
| Geometry switching distances | `DFIntCSGLevelOfDetailSwitchingDistance`, `…L12`, `…L23`, `…L34` | `"0"` through `"10000"` each |
| Grass rendering distance | `FIntFRMMinGrassDistance`, `FIntFRMMaxGrassDistance` | `"0"` through `"1000"` each |
| Grass motion | `FIntGrassMovementReducedMotionFactor` | `"0"` through `"1000"` |

Presets: **No fog** writes Gray sky and Pause voxelizer together, the combination commonly used by other launchers to remove fog. **No grass** sets both grass distances to `0`. **Still grass** sets the motion factor to `0`. **Lowest geometry detail** sets all four distances to `0`. **Clean view** combines No fog and Still grass. **Short grass** sets the distances to `0` and `60`. **Reduced geometry distance** sets `100`, `200`, `300` and `400`. **Potato mode** combines No fog, No grass, Still grass and Lowest geometry detail with quality level `1`, the Low texture tier and single sampling. Turning a preset off removes all of its identifiers, including ones another preset shares. None of these were tested in Deepwoken for this release. Paused voxel lighting can stay stale between areas. The ranges are DL's input bounds, not documented Roblox limits.

### Share codes

**Profiles → Copy share code** copies `DL1-` followed by base64url JSON `{"n":name,"f":flags}`. **Import code** decodes it and sends the same profile JSON through the Rust import validation used for files, so unreviewed names, invalid values and oversized input fail. Codes are limited to 16 KiB.

### FastFlag editor

**FastFlags → Editor** lists the active draft as name and value rows, similar to Froststrap's editor. Paste accepts a JSON object, a DL profile or single lines such as `Name=Value`, `Name: Value` or `"Name": "Value",`. JSON booleans and numbers become strings (`true` → `"True"`). Identifiers outside the 18 allowlisted names are skipped and counted, because Roblox ignores them. Rows with a value Rust would reject show the reason before saving. **Export JSON file** writes a flat `fastflags-<time>.json` to the Exports folder after validation, and the copy buttons place JSON or lines on the clipboard.

Automatic leaves renderer selection to Roblox. DirectX 11 requests a preference and can fall back. Lower texture tiers trade material detail for a potentially lighter workload. Single sampling can leave jagged edges. Native-resolution rendering can increase GPU load on a scaled display. Fullscreen behavior varies by system. No setting makes a performance guarantee.

**Example import** for a texture-only comparison

```json
{
  "name": "Low textures",
  "flags": {
    "DFFlagTextureQualityOverrideEnabled": "True",
    "DFIntTextureQualityOverride": "0"
  }
}
```

A flat object containing just the flag pairs also works. Files are limited to 64 KiB. Numeric values, booleans, partial pairs, conflicting renderers, unreviewed names and extra profile fields fail validation. A library holds up to 100 profiles including seven built-ins. Names are unique ignoring case, trimmed and limited to 40 characters. Control characters and leading `=`, `+`, `-` or `@` are rejected.

## Why some controls are unavailable

| Group | Reason |
| --- | --- |
| DirectX 12 | No selector is on the Roblox allowlist, so no flag can request it. |

Geometry, grass and the two debug flags moved to **Use at your own risk** with the bounds above. Their uncertainty remains: no bounds are documented by Roblox, and no effect was verified in Deepwoken.

The full registry contains 13 groups covering all 18 allowlisted identifiers. Every group is writable. A profile can request one renderer at a time. Automatic removes renderer preferences. **Settings → Advanced → Recheck** reads the first post of the [Roblox Fast Flag allowlist](https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569/). A successful check stores the missing identifiers and a timestamp. A profile containing a missing identifier is blocked before installation. Disable it or choose Default. A failed check leaves the previous result intact. The check cannot add new controls or prove an effect.

## Evidence and maintenance

- The slider uses the same range as [Fishstrap’s 1–21 quality control](https://github.com/fishstrap/fishstrap/blob/d9af40e608f92823252114e8f6de12c59ada8988/Bloxstrap/UI/Elements/Settings/Pages/FastFlagsPage.xaml). Turning Quality level on starts at 11. Turning it off removes the override. Fishstrap’s view model also provides four-value geometry presets. Their effect on identifiable Deepwoken objects remains unverified, so DL does not write those presets.
- Quality levels 1 and 21 both reached Deepwoken character selection on Player `0.751.0.7511591` with the quality flag as the only override. At level 21 the background showed depth-of-field blur and the foreground lantern showed a glow absent in the level 1 observation. This was a visual check at character selection. Level 11 and performance during gameplay were not measured.

- Both new preferences reached Deepwoken character selection on signed production Player `0.751.0.7511591`. The Vulkan run loaded `vulkan-1.dll` alongside other graphics modules. The OpenGL run loaded `d3d11.dll` with no OpenGL module observed, consistent with fallback. A module inventory cannot establish the API presenting frames. DL continues to show the detected API as unavailable.

- Roblox’s [11 December guidance for third-party tools](https://devforum.roblox.com/t/a-reminder-about-third-party-apps-launchers-and-extensions/5027773/) discusses install locations, listed performance preferences and launch shortcuts. DL limits its scope to the current signed Player and local settings. Roblox can change its published list.
- [Bloxstrap’s manager](https://github.com/bloxstraplabs/bloxstrap/blob/main/Bloxstrap/FastFlagManager.cs) provided a cross-check for the texture pair, tiers, MSAA, DPI and fullscreen names. [Fishstrap’s manager](https://github.com/fishstrap/fishstrap/blob/main/Bloxstrap/FastFlagManager.cs) provided a cross-check for D3D11, MSAA and alternate fullscreen handling. These are implementation references. Roblox’s own list governs eligibility.
- On 16 December the live check found no missing reviewed identifiers. In the **Default → Low-End PC → Default** character-selection comparison, the tree bark looked softer at tier 0 and sharper again on Default. That is qualitative evidence for this scene. The camera can move and textures stream in. No character was selected, no frame capture was attached, and the other controls were not individually verified in-game.

To change support, verify the current Roblox post, document the value mapping and uncertainty, then update the shared registry. Keep an empty options list and a specific reason when evidence is insufficient. Run [the validation, packaged and live checks](TESTING.md). JSON read-back tests writing only. Check the actual Player separately before describing a visible effect.
