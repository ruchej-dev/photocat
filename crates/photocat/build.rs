//! The Windows resources of the exe (M34.6): the mark as the file's icon and a `VERSIONINFO` block,
//! so Explorer, the Start menu, a shortcut and the file's Properties show a version and a logo
//! instead of a nameless blank sheet.
//!
//! The resource script is written here, into `OUT_DIR`, with the version read from `Cargo.toml` —
//! the one number (M34.1). Committing a script with a literal version would be a second source that
//! drifts at the first release.
//!
//! Only a Windows target embeds anything: on every other system this script does nothing, so the
//! build needs no resource compiler and no extra tool.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/photocat.ico");
    println!("cargo:rerun-if-changed=../../NOTICE");
    println!("cargo:rerun-if-env-changed=PHOTOCAT_COMMIT");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let (major, minor, patch) = numbers(&version);
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("the manifest dir"));
    let icon = manifest.join("../../assets/photocat.ico");
    let icon = icon.canonicalize().unwrap_or(icon);
    let icon = rc_path(&icon);
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("photocat.rc");
    let script = format!(
        r#"#include <winver.h>
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "photocat — a media archive cataloguer\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "ProductVersion", "{version}\0"
      VALUE "ProductName", "photocat\0"
      VALUE "CompanyName", "Alexander Grigoryevich Vinogradov\0"
      VALUE "LegalCopyright", "Copyright 2026 Alexander Grigoryevich Vinogradov\0"
      VALUE "OriginalFilename", "photocat.exe\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        icon = icon,
    );
    if let Err(e) = fs::write(&out, script) {
        panic!("cannot write the resource script {}: {e}", out.display());
    }
    // The icon and the version block are compiled by the platform's own resource compiler
    // (`rc.exe` of the Windows SDK for MSVC, `windres`/`llvm-rc` elsewhere); `embed-resource`
    // finds it. A missing compiler fails the build with its own message, which is better than a
    // quietly iconless exe.
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_optional()
        .expect("the Windows resources compile");
}

/// The icon path as an `.rc` string reads it: no verbatim prefix, and every backslash doubled.
///
/// A resource string is not a raw path: `\a` is a bell and `\p` loses its backslash, so the path
/// `D:\a\photocat\assets\photocat.ico` reached `rc.exe` as a name it could not open and the
/// Windows build of the first 0.2.0 release failed with `file not found: \?\D:…` — the Actions
/// workspace is `D:\a\…`, and `canonicalize` had put a `\\?\` prefix on top of it (M34.6).
fn rc_path(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `1.2.3` as the resource script wants it: three numbers. A pre-release suffix is dropped, since
/// a `FILEVERSION` field has no room for it.
fn numbers(version: &str) -> (u64, u64, u64) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = core.split('.');
    let get = |p: Option<&str>| p.and_then(|s| s.parse().ok()).unwrap_or(0);
    (
        get(parts.next()),
        get(parts.next()),
        get(parts.next()),
    )
}
