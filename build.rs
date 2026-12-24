// Embeds the Windows icon, version information and DPI-aware application manifest.
// Uses the Windows SDK resource compiler that ships with the Visual Studio Build Tools
// already required to build this project.
use std::path::{Path, PathBuf};
use std::process::Command;

fn newest_dir(parent: &Path) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(parent)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.pop()
}

fn find_rc() -> Option<PathBuf> {
    let kits = std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let bin = kits.join(r"Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&bin)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join(r"x64\rc.exe").is_file())
        .collect();
    versions.sort();
    versions.pop().map(|p| p.join(r"x64\rc.exe"))
}

fn main() {
    println!("cargo:rerun-if-changed=resources/app.rc");
    println!("cargo:rerun-if-changed=resources/app.manifest");
    #[cfg(not(windows))]
    return;
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe was not found; building without embedded Windows resources");
        return;
    };
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out_dir.join("app-resources.res");
    let kits = std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let include_root = kits.join(r"Windows Kits\10\Include");
    let Some(version_dir) = newest_dir(&include_root) else {
        println!("cargo:warning=Windows SDK headers were not found; building without embedded resources");
        return;
    };
    let mut cmd = Command::new(&rc);
    cmd.arg("/nologo").arg("/fo").arg(&res);
    for sub in ["um", "shared", "ucrt"] {
        let inc = version_dir.join(sub);
        if inc.is_dir() {
            cmd.arg(format!("/I{}", inc.display()));
        }
    }
    cmd.current_dir(&manifest_dir).arg("resources/app.rc");
    match cmd.status() {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
        Ok(status) => println!("cargo:warning=rc.exe failed with {status}; building without embedded resources"),
        Err(err) => println!("cargo:warning=could not run rc.exe ({err}); building without embedded resources"),
    }
}
