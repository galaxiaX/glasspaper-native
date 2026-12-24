# Third-party notices

Glasspaper Native source code is released under the MIT License (see `LICENSE`). Bundled assets and third-party components remain under their own licenses.

## Inter font

- File: `assets/InterVariable.ttf`
- Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)
- License: SIL Open Font License, Version 1.1
- Full license text: `assets/Inter-LICENSE.txt`
- The font is embedded in the executable and extracted to `%APPDATA%\GlasspaperNative` at runtime for private use through DirectWrite.

## Rust crates

Direct dependencies used under their permissive license options:

- `serde`, `serde_json`: MIT OR Apache-2.0
- `chrono`: MIT OR Apache-2.0
- `rfd`: MIT
- `winreg`: MIT
- `image`: MIT OR Apache-2.0 (with the `image-webp` decoder crate for WebP images)
- `windows-numerics`: MIT OR Apache-2.0
- `windows`: MIT OR Apache-2.0

Transitive dependencies are locked in `Cargo.lock` and are used under permissive licenses (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, 0BSD, or Unlicense alternatives). Copyright notices and full license texts for each crate are available from its package on crates.io.

## Windows system components

The application calls Windows system libraries directly (Win32, Direct2D, DirectWrite, and DWM APIs). They are part of Windows and are not redistributed with this application.
