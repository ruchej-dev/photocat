//! The build's own facts (M34.1): the version, the build date and the commit, written into the
//! binary as compile-time constants so `--version`, `doctor` and the “About” card can never
//! disagree with `Cargo.toml`.
//!
//! The version is not read here: it comes from the workspace's one `version` line and reaches the
//! crate as `CARGO_PKG_VERSION`. What is not in the manifest is the date and the commit, and those
//! two are frozen at compile time instead of being read from `git` at run time — a shipped binary
//! has no repository next to it.
//!
//! Reproducible builds: a `SOURCE_DATE_EPOCH` (the usual convention) replaces the clock, and
//! `PHOTOCAT_COMMIT` replaces `git rev-parse`.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo:rerun-if-env-changed=PHOTOCAT_COMMIT");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    println!("cargo:rustc-env=PHOTOCAT_VERSION={version}");
    println!("cargo:rustc-env=PHOTOCAT_BUILD_DATE={}", build_date());
    println!("cargo:rustc-env=PHOTOCAT_COMMIT={}", commit());
}

/// `YYYY-MM-DD` in UTC: the date the binary was built, for the “About” card and `doctor`.
fn build_date() -> String {
    let secs = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(v) => v.trim().parse::<i64>().unwrap_or(now_secs()),
        Err(_) => now_secs(),
    };
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown".into())
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The short commit of the tree that was built: the environment first (CI), then `git`, then
/// `unknown` — a source tarball without `.git` still builds, it just cannot name its commit.
fn commit() -> String {
    if let Ok(v) = std::env::var("PHOTOCAT_COMMIT") {
        let v = v.trim();
        if !v.is_empty() {
            return v.to_string();
        }
    }
    Command::new("git")
        .args(["rev-parse", "--short=8", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}
