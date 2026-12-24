# Glasspaper Native

A lightweight native Windows app for per-monitor static wallpapers and a customizable desktop clock. Everything is drawn with Rust, Win32, Direct2D, and DirectWrite in a single small executable: no Tauri, no WebView2, and no browser engine.

## Download

Prebuilt Windows x64 binaries are available on the [Releases page](https://github.com/galaxiaX/glasspaper-native/releases/latest).

1. Download `glasspaper-native-v0.2.5-windows-x64.zip` and extract it.
2. Run `glasspaper-native.exe` to open the settings window.
3. To start quietly in the tray, use the startup switch in the app or run `glasspaper-native.exe --autostart`.

The release is unsigned, so Windows SmartScreen may show a warning. You can build from source with the steps below if you prefer.

## Features

- **Per-monitor wallpapers** for each connected display:
  - Image, solid colour, or two-colour gradient backgrounds
  - Built-in solid and gradient presets, custom colour pickers, and gradient angle
  - Choose an image through a file dialog or drop an image onto the window or display tile
  - Display arrangement preview with drag-to-rearrange tiles and a reset action
- **Desktop clock overlay** with eight templates: Wallpaper Engine, Classic, Glass card, Tiles, Split, Day focus, Compact bar, and Outline
  - Font picker with search and live row previews, weight, size, colour, and opacity controls
  - Five placement presets or drag the clock directly in the preview
  - Click-through desktop overlay with a short digit crossfade when the time changes
- **Profiles:** save the current wallpaper and clock setup as a profile, then apply, update, rename, or delete it
- **Tray app:** closing the settings window keeps the clock and wallpapers running in the tray; launching again reopens the existing instance
- **Native settings window:** dark opaque chrome with Windows 11 rounded corners, shadow, and normal drag, resize, minimise, maximise, and close behavior
- **Startup option:** optional per-user launch at sign-in using the `Glasspaper Native` Run entry
- **Local and offline:** no account, no telemetry, and no network requests

## Requirements

- Windows 10 or 11, 64-bit (developed and tested on Windows 11)
- [Rust](https://rustup.rs/) stable with the MSVC target
- Visual Studio 2022 Build Tools with the **Desktop development with C++** workload and the Windows SDK

## Build and run

Run from an x64 Native Tools Command Prompt, or call `vcvars64.bat` first:

```powershell
git clone https://github.com/galaxiaX/glasspaper-native.git
cd glasspaper-native
cargo build --release --locked
.\target\release\glasspaper-native.exe
```

- Normal launch opens the settings window.
- `glasspaper-native.exe --autostart` starts quietly in the tray with the clock overlays only.
- `cargo test --locked` runs the backend unit tests.

There is currently no installer or code-signing certificate. The release executable is portable and may trigger a Windows SmartScreen warning because it is unsigned.

## Data and privacy

- Settings are stored in `%APPDATA%\GlasspaperNative\settings.json`.
- Generated gradient or solid BMP wallpapers and the extracted `InterVariable.ttf` are stored in `%APPDATA%\GlasspaperNative`.
- On first run, the app may read an existing legacy `%APPDATA%\Glasspaper\settings.json` or an installed Wallpaper Engine layout read-only to seed defaults. It does not modify Wallpaper Engine or personal picture files.
- The optional startup switch writes `Glasspaper Native` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

## Performance

Measured on Windows 11 with a 3440 x 1440 and 2560 x 1440 display at 96 DPI, release build. Clock and settings rendering use Direct2D's software render target to avoid pulling large GPU driver allocations into the process.

| State | Working set | Committed private memory | CPU |
| --- | ---: | ---: | --- |
| Tray + clock, steady after 65 seconds including one minute fade | about 23-24 MB | about 13-14 MB | about 141 ms over 65 seconds (roughly 0.22% of one core) |
| Settings window open | about 67 MB | about 39 MB | redraws on input and visible clock changes |

Memory values can drop briefly after hiding to the tray while Windows pages out unused pages, then rise again when the overlays redraw. Exact numbers vary with Windows build, GPU driver, theme, and display setup.

## Known limitations

- The interface is hand-drawn with Direct2D, so it may differ slightly from a browser-rendered design in some hover or transition states.
- Drag-and-drop uses Win32 `WM_DROPFILES`; there is no Explorer drag-over highlight before dropping a file.
- The tray context menu is the standard native Windows menu and does not follow the app's dark theme.
- Keyboard support covers typing in modal fields, Enter to confirm, and Esc to cancel; there is no full tab-order or screen-reader accessibility layer yet.
- Mixed-DPI multi-monitor hot-plugging has not been physically tested across different-DPI screens.
- No installer and no code signing yet.

## Contributing

Bug reports and focused pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Glasspaper Native is released under the [MIT License](LICENSE).

Bundled Inter font files are licensed under the SIL Open Font License 1.1; see [assets/Inter-LICENSE.txt](assets/Inter-LICENSE.txt) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
