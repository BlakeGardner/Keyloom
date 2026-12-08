//! GPUI links `xcb` and `xkbcommon-x11` by name. A desktop has both
//! libraries, but the unversioned `.so` links the linker looks for come
//! with their development packages, which a developer's machine need
//! not have: where they are missing, give the linker links to the
//! versioned files instead, from the build directory. A machine or a
//! package build with the development packages installed is left alone.

use std::env;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const LIBRARIES: [(&str, &str); 2] = [
    ("libxcb.so", "libxcb.so.1"),
    ("libxkbcommon-x11.so", "libxkbcommon-x11.so.0"),
];

const LIBRARY_DIRS: [&str; 4] = [
    "/usr/lib/x86_64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/usr/lib64",
    "/usr/lib",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_GPUI").is_none() {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut linked = false;
    for (link, versioned) in LIBRARIES {
        let installed = LIBRARY_DIRS
            .iter()
            .any(|dir| Path::new(dir).join(link).exists());
        if installed {
            continue;
        }
        let link = out.join(link);
        if link.exists() {
            linked = true;
            continue;
        }
        let Some(target) = LIBRARY_DIRS
            .iter()
            .map(|dir| Path::new(dir).join(versioned))
            .find(|path| path.exists())
        else {
            continue;
        };
        match symlink(&target, &link) {
            Ok(()) => linked = true,
            Err(error) => println!(
                "cargo:warning=could not link {} to {}: {error}",
                link.display(),
                target.display()
            ),
        }
    }
    if linked {
        println!("cargo:rustc-link-search=native={}", out.display());
    }
}
