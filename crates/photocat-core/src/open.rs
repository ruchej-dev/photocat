//! Opening a link in the default browser (M34.5): one press, nothing else.
//!
//! The app never downloads, verifies or installs a release by itself — installation is manual on
//! every platform while the program lives on GitHub only (the owner's call of 2026-11-30). All the
//! press does is hand the address to the system, and a browser that cannot be started is reported
//! instead of failing silently.

use anyhow::{bail, Result};

/// Open `url` in the default browser. `xdg-open` on Linux, `open` on macOS, `cmd /C start` on
/// Windows; a program that is not found or exits non-zero is an error the card can show.
pub fn in_browser(url: &str) -> Result<()> {
    let mut cmd = command(url);
    let status = cmd
        .status()
        .map_err(|e| anyhow::anyhow!("cannot start the browser: {e}"))?;
    if !status.success() {
        bail!("the browser did not take the link ({status})");
    }
    Ok(())
}

#[cfg(unix)]
fn command(url: &str) -> std::process::Command {
    // macOS and the other unices name the same operation differently; both take the URL as the
    // only argument.
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut cmd = std::process::Command::new(program);
    cmd.arg(url);
    cmd
}

#[cfg(windows)]
fn command(url: &str) -> std::process::Command {
    // `start` is a built-in of `cmd.exe`; the empty string is the window title it would otherwise
    // take the URL for.
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/C", "start", "", url]);
    cmd
}
