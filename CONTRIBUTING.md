# Contributing to Glasspaper Native

Thanks for taking a look at the project. Bug reports, focused pull requests, and documentation improvements are welcome.

## Reporting a bug

Open a GitHub Issue and include:

- Windows version and display scaling (for example Windows 11, 125%)
- Monitor layout, including mixed-DPI setups if relevant
- Steps to reproduce the problem
- What you expected and what happened instead
- Whether you built from source or used a release build

Please remove personal pictures, file paths, and other private information from logs or screenshots before posting.

## Development setup

1. Install Rust stable with the MSVC target.
2. Install Visual Studio 2022 Build Tools with the **Desktop development with C++** workload and the Windows SDK.
3. Run from an x64 Native Tools Command Prompt, or call `vcvars64.bat` first:

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\glasspaper-native.exe
```

## Release builds

Install [Inno Setup 6](https://jrsoftware.org/isinfo.php), then run:

```powershell
.\scripts\build-release.ps1
```

It runs tests, builds the release executable, packages the portable ZIP and installer, and writes `dist\SHA256SUMS.txt`. When bumping the version, update `Cargo.toml` and the version numbers in `resources/app.rc` and `resources/app.manifest` together. Pushing a `v*` tag runs `.github/workflows/release.yml` to build and publish the same assets.

## Pull requests

- Keep changes focused and consistent with the existing native Win32 and Direct2D style.
- Do not add a web runtime or heavyweight UI framework. Staying small and native is a project goal.
- Run `cargo test --locked` and `cargo build --release --locked` before submitting.
- Update `README.md` if behavior or known limitations change.
- Do not commit `target/`, local settings, personal images, or generated profiles.
- By contributing, you agree that your contribution is licensed under the MIT License in `LICENSE`.
