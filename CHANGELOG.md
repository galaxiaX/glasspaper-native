# Changelog

All notable changes to Glasspaper Native are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.4.0] - 2026-12-25

### Added
- Full keyboard navigation: Tab / Shift+Tab cycles all visible controls with a
  high-contrast focus ring; Enter/Space activates the focused control; Esc cancels
  dialogs; mouse clicks also move focus. Modal dialogs lock page hits while open.
- Built-in MSAA (`IAccessible`) accessibility layer for buttons, check boxes, radio
  choices, tabs and sliders, exposed to Windows UI Automation, Narrator and NVDA.
  Focus events are announced with `NotifyWinEvent`.
- Thai/English interface with automatic Windows-language detection and a manual
  Auto / English / ไทย choice in General. Thai labels use Leelawadee UI with fallback.
- Live drag-over feedback using an OLE `IDropTarget`; the target display tile is
  highlighted and named while a file is dragged over the window.
- Additional unit tests for keyboard focus order, slider focus keys, Thai translation
  and dynamic message formatting (31 tests total).

### Changed
- Wrapped text, modal bodies and summaries are translated before line wrapping.
- Accessible control names follow the selected Thai/English interface.
- Version resource, manifest, installer and release script updated to 0.4.0; portable
  ZIP now includes docs screenshots.

### Known gaps
- Font-list scrolling remains mouse/wheel driven; live Narrator/NVDA speech has not
  been manually verified. Sliders are Tab-focusable and adjustable with arrow keys.
- AVIF images are still not supported (WebP is).
- The tray menu uses the native Windows popup menu; Windows 11 receives the dark
  app-mode hint, older builds may still draw the standard light menu.
- Binaries are still unsigned.

## [0.3.0] - 2026-12-24

### Added
- Per-user Windows installer with Start Menu shortcut, Add or Remove Programs entry,
  optional sign-in startup, clean uninstall and an optional prompt to delete local data.
- Version information, application icon and a per-monitor DPI-aware application manifest
  embedded in the executable.
- WebP wallpapers (decoded and cached as a monitor-sized JPEG for Windows).
- Per-monitor image fit modes: Fill, Fit, Center and Stretch.
- Restore original wallpaper per display; the previous Windows wallpaper is remembered
  before Glasspaper first changes that display.
- Automatic display hot-plug handling: stored wallpapers and clock overlays are rebuilt
  when monitors are added, removed, moved or change resolution/DPI.
- Backup and restore: export the wallpapers, clock style and profiles as one JSON file
  and import it after validation.
- Desktop clocks hide while a fullscreen game, video or presentation covers that display
  (can be turned off in General).
- Unit tests for settings import/validation, display fit modes, monitor layout signatures
  and prepared image output.
- GitHub Actions CI workflow and tag-driven release workflow.

### Changed
- Settings normalization is shared by disk loading and backup import.
- The README now documents the installer, new features and current limitations.

### Known gaps
- Binaries are still unsigned.
- Full keyboard tab order, screen-reader support and Thai UI are not included yet.
- AVIF wallpapers are not supported yet.
- Mixed-DPI hot-plug has automated layout coverage but has not been physically tested
  on two different-DPI monitors.

## [0.2.5] - 2026-12-24

- Initial public release under the MIT License with portable Windows x64 ZIP.
