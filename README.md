# Glasspaper Native

A lightweight native Windows app for per-monitor static wallpapers and a customizable desktop clock. Everything is drawn with Rust, Win32, Direct2D, and DirectWrite in a single small executable: no Tauri, no WebView2, and no browser engine.

## Download

Prebuilt Windows x64 files are available on the [Releases page](https://github.com/galaxiaX/glasspaper-native/releases/latest).

![Glasspaper Native settings window in Thai](docs/glasspaper-th.png)

**Installer (recommended for most people)**

1. Download `GlasspaperNative-Setup-0.4.0.exe` and run it. It installs for your user only and does not ask for administrator rights.
2. Optional installer checkboxes add a Start Menu shortcut, desktop shortcut, or quiet startup at sign-in.
3. Uninstall from **Settings > Apps > Installed apps** like any other Windows app. The uninstaller stops Glasspaper Native and asks whether to keep your settings, profiles and generated wallpapers. Silent uninstall keeps data by default.

**Portable ZIP**

1. Download `glasspaper-native-v0.4.0-windows-x64.zip` and extract it.
2. Run `glasspaper-native.exe` to open the settings window.
3. Run `glasspaper-native.exe --autostart` to start quietly in the tray.

Each release also includes `SHA256SUMS.txt`. The builds are unsigned, so Windows SmartScreen may show a warning. You can build from source with the steps below if you prefer.

[ภาษาไทย](README.th.md)

## Features

- **Per-monitor wallpapers** for each connected display:
  - Image, solid colour, or two-colour gradient backgrounds
  - Image formats: JPG, PNG, WebP, BMP, GIF and TIFF
  - Per-monitor image fit: Fill, Fit, Center or Stretch
  - Built-in solid and gradient presets, custom colour pickers, and gradient angle
  - Choose an image through a file dialog or drop an image onto the window or display tile
  - Restore original wallpaper for a display: the wallpaper Windows showed before the first change is remembered automatically
  - Display arrangement preview with drag-to-rearrange tiles and a reset action
- **Display hot-plug handling:** adding, removing, rearranging or changing the resolution/DPI of a monitor rebuilds the wallpapers and clock overlays for the new layout
- **Desktop clock overlay** with eight templates: Wallpaper Engine, Classic, Glass card, Tiles, Split, Day focus, Compact bar, and Outline
  - 12/24-hour time, seconds, AM/PM, date and leading-zero switches
  - Font picker with search and live row previews, weight, size, colour, and opacity controls
  - Five placement presets or drag the clock directly in the preview
  - Click-through desktop overlay with a short digit crossfade when the time changes
  - Automatically hides while a fullscreen game, video or presentation covers that display (toggle in General)
- **Profiles and backups:** save, apply, update, rename or delete looks; export your whole setup (wallpapers, clock style and profiles) to one JSON file and import it later after validation
- **Tray app:** closing the settings window keeps the clock and wallpapers running in the tray; launching again reopens the existing instance
- **Native settings window:** dark opaque chrome with Windows 11 rounded corners, shadow, and normal drag, resize, minimise, maximise, and close behavior
- **Keyboard and screen reader access:** Tab / Shift+Tab walks every visible control, including sliders, with a clear focus ring; Enter or Space activates the focused button, arrow keys adjust sliders and Esc cancels. A built-in MSAA (`IAccessible`) layer exposes names, roles, states, values and screen locations to Windows UI Automation, Narrator and NVDA
- **Thai and English interface:** follows Windows by default, or force Auto / English / ไทย in General > Interface language; Thai labels use Leelawadee UI with automatic fallback
- **Live drop target:** dragging a file from Explorer highlights the display tile under the pointer and names the target before you drop
- **Startup option:** optional per-user launch at sign-in using the `Glasspaper Native` Run entry
- **Local and offline:** no account, no telemetry, and no network requests
- **Version resources:** file description, version and icon are embedded in the executable

## Requirements

- Windows 10 or 11, 64-bit (developed and tested on Windows 11)
- [Rust](https://rustup.rs/) stable with the MSVC target
- Visual Studio 2022 Build Tools with the **Desktop development with C++** workload and the Windows SDK

## Build and run

Run from an x64 Native Tools Command Prompt, or call `vcvars64.bat` first:

```powershell
git clone https://github.com/galaxiaX/glasspaper-native.git
cd glasspaper-native
cargo test --locked
cargo build --release --locked
.\target\release\glasspaper-native.exe
```

- Normal launch opens the settings window.
- `glasspaper-native.exe --autostart` starts quietly in the tray with the clock overlays only.
- `cargo test --locked` runs the unit tests (settings, backups, fit modes, monitor signatures, image preparation, clock fades, backdrops, keyboard focus order, Thai translations and MSAA helper rules).

Build the portable ZIP, installer and checksums (needs [Inno Setup 6](https://jrsoftware.org/isinfo.php)):

```powershell
.\scripts\build-release.ps1
```

The script writes `dist\glasspaper-native-v<version>-windows-x64.zip`, `dist\GlasspaperNative-Setup-<version>.exe` and `dist\SHA256SUMS.txt`.

## Data, privacy and backups

- Settings are stored in `%APPDATA%\GlasspaperNative\settings.json`.
- Generated gradient/solid BMP wallpapers and prepared WebP/fit JPEGs live under `%APPDATA%\GlasspaperNative\generated` and `prepared`.
- Original wallpapers remembered before the first change are stored per monitor in `settings.json`; **Restore original** never deletes your picture files.
- General > **Export backup** writes one JSON file with wallpapers, clock settings and profiles. **Import backup** validates the file and applies it. Original wallpapers and the actual startup entry stay local to each PC.
- On first run, the app may read an existing legacy `%APPDATA%\Glasspaper\settings.json` or an installed Wallpaper Engine layout read-only to seed defaults. It does not modify Wallpaper Engine or personal picture files.
- `language` accepts `auto` (follow Windows UI language), `en` or `th`.
- The optional startup switch writes `Glasspaper Native` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

## Performance

Measured on Windows 11 with a 3440 x 1440 and 2560 x 1440 display at 96 DPI, release 0.2.5. Clock and settings rendering use Direct2D's software render target to avoid pulling large GPU driver allocations into the process.

| State | Working set | Committed private memory | CPU |
| --- | ---: | ---: | ---: |
| Tray + clock, steady after 65 seconds including one minute fade | about 23-24 MB | about 13-14 MB | about 141 ms over 65 seconds (roughly 0.22% of one core) |
| Settings window open | about 67 MB | about 39 MB | redraws on input and visible clock changes |

Version 0.3.0 added a relaxed 600 ms foreground check per visible clock for fullscreen auto-hide and on-demand image conversion. Version 0.4.0 adds an MSAA tree, keyboard focus and Thai text rendering on demand. Memory and CPU have not been re-measured on the same hardware yet; numbers vary with Windows build, GPU driver, theme, and display setup.

## Known limitations

- The interface is hand-drawn with Direct2D, so it may differ slightly from a browser-rendered design in some hover or transition states.
- Live drag-over feedback uses an OLE drop target; if OLE registration is unavailable the app falls back to `WM_DROPFILES` without the live highlight.
- The tray menu uses the native Windows popup menu; on Windows 11 the app requests dark menu theming, while older Windows builds may draw the standard light menu.
- Keyboard and MSAA support cover buttons, tabs, toggles, sliders and dialogs; list scrolling remains mouse/wheel driven, and a live Narrator/NVDA speech pass has not been manually verified yet.
- Mixed-DPI monitor hot-plug is handled in code and covered by layout-signature tests, but has not been physically tested across two different-DPI screens.
- AVIF images are not supported yet (WebP is).
- Binaries are unsigned.
- `cargo audit` (2026-12-24) reports no known vulnerabilities. Informational "unmaintained" advisories remain for the direct `chrono` dependency and for Linux-only `zbus`/`zvariant` crates pulled in by the file dialog dependency; they are not used on Windows beyond `chrono`, which is a candidate for a future migration.

## Contributing

Bug reports and focused pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) and [CHANGELOG.md](CHANGELOG.md).

## License

Glasspaper Native is released under the [MIT License](LICENSE).

Bundled Inter font files are licensed under the SIL Open Font License 1.1; see [assets/Inter-LICENSE.txt](assets/Inter-LICENSE.txt) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
