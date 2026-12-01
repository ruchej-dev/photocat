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

/// Show `path` in the system file manager (M38.2). The file itself is selected: macOS does it
/// with `open -R`, Windows with `explorer /select,`, and Linux through the FreeDesktop
/// `org.freedesktop.FileManager1.ShowItems` over the session bus (`gdbus`, then `dbus-send`).
/// A session with no such service — a bare WM, a file manager that never claimed the name — gets
/// the folder through `xdg-open`, so the press always opens something. Nothing is written.
#[cfg(unix)]
pub fn in_file_manager(path: &std::path::Path) -> Result<()> {
    if cfg!(target_os = "macos") {
        return start(mac_command(path));
    }
    if show_items(path) {
        return Ok(());
    }
    start(folder_command(path))
}

#[cfg(unix)]
fn mac_command(path: &std::path::Path) -> std::process::Command {
    let mut cmd = std::process::Command::new("open");
    cmd.arg("-R").arg(path);
    cmd
}

#[cfg(unix)]
fn folder_command(path: &std::path::Path) -> std::process::Command {
    // The folder that holds the file; a path without a parent opens itself.
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(path);
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(folder);
    cmd
}

/// Ask the desktop's file manager to show and select the file (M38.2). The interface is the
/// FreeDesktop one: Nautilus, Dolphin, Nemo, Caja and the recent Thunar answer it; `gdbus` and
/// `dbus-send` are the two ways to call it without a D-Bus dependency. `false` means "nobody took
/// the call" and the folder is opened instead.
#[cfg(unix)]
fn show_items(path: &std::path::Path) -> bool {
    // macOS has no session bus of this shape; its own command already selects the file.
    if cfg!(target_os = "macos") {
        return false;
    }
    let Some(uri) = file_uri(path) else {
        return false;
    };
    let gdbus_arg = format!("['{uri}']");
    let dbus_arg = format!("array:string:{uri}");
    let calls: [(&str, Vec<&str>); 2] = [
        (
            "gdbus",
            vec![
                "call",
                "--session",
                "--dest",
                "org.freedesktop.FileManager1",
                "--object-path",
                "/org/freedesktop/FileManager1",
                "--method",
                "org.freedesktop.FileManager1.ShowItems",
                &gdbus_arg,
                "",
            ],
        ),
        (
            "dbus-send",
            vec![
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.FileManager1",
                "--type=method_call",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &dbus_arg,
                "string:",
            ],
        ),
    ];
    for (program, args) in calls {
        // The call is a request to the file manager, not the launch of a browser: it returns as
        // soon as the method is handled, and a missing program or service fails at once.
        if std::process::Command::new(program)
            .args(&args)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
        {
            return true;
        }
    }
    // A file manager that never claimed `org.freedesktop.FileManager1` (PCManFM, Thunar before
    // 1.8) may still select the file through its own command line. The handler of
    // `inode/directory` names it — no guessing between the installed ones.
    select_with_default_manager(path)
}

/// The default file manager's own "show this file" command, when it has one. The desktop id comes
/// from `xdg-mime query default inode/directory`; an unknown manager returns `None` and the folder
/// is opened instead.
#[cfg(unix)]
fn select_with_default_manager(path: &std::path::Path) -> bool {
    let Ok(out) = std::process::Command::new("xdg-mime")
        .args(["query", "default", "inode/directory"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let desktop = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
    let Some(uri) = file_uri(path) else {
        return false;
    };
    let Some(mut cmd) = select_command(&desktop, path, &uri) else {
        return false;
    };
    // A file manager is a window that stays open: it is started, not waited for. A command that
    // cannot start at all falls back to the folder.
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

/// The command line of a known file manager that selects one path; every one of them has an
/// explicit `--select` flag (M38.2). A manager without such a verb is not called here — handing it
/// the file would open the file, not the manager.
#[cfg(unix)]
fn select_command(
    desktop: &str,
    path: &std::path::Path,
    uri: &str,
) -> Option<std::process::Command> {
    let desktop = desktop.to_lowercase();
    // PCManFM and PCManFM-Qt are deliberately absent: `pcmanfm <file>` hands the file to its
    // default application (a photo opens in an image viewer) and has no "select this file" verb,
    // so their folder is opened instead — a file manager, just without a highlight.
    let cmd = match desktop.as_str() {
        "org.gnome.nautilus.desktop" | "nautilus.desktop" => {
            let mut cmd = std::process::Command::new("nautilus");
            cmd.arg("--select").arg(uri);
            cmd
        }
        "org.kde.dolphin.desktop" | "dolphin.desktop" => {
            let mut cmd = std::process::Command::new("dolphin");
            cmd.arg("--select").arg(path);
            cmd
        }
        "caja.desktop" => {
            let mut cmd = std::process::Command::new("caja");
            cmd.arg("--select").arg(path);
            cmd
        }
        "thunar.desktop" | "org.xfce.thunar.desktop" => {
            let mut cmd = std::process::Command::new("thunar");
            cmd.arg("--select").arg(path);
            cmd
        }
        _ => return None,
    };
    Some(cmd)
}

/// `file:///…` for the D-Bus call: every byte outside the unreserved set is percent-encoded, so
/// spaces and Cyrillic names reach the file manager intact.
#[cfg(unix)]
fn file_uri(path: &std::path::Path) -> Option<String> {
    use std::os::unix::ffi::OsStrExt;
    if !path.is_absolute() {
        return None;
    }
    let mut uri = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                uri.push(b as char);
            }
            _ => uri.push_str(&format!("%{b:02X}")),
        }
    }
    Some(uri)
}

#[cfg(windows)]
pub fn in_file_manager(path: &std::path::Path) -> Result<()> {
    start(file_manager_command(path))
}

#[cfg(windows)]
fn file_manager_command(path: &std::path::Path) -> std::process::Command {
    let mut cmd = std::process::Command::new("explorer");
    cmd.arg("/select,").arg(path);
    cmd
}

fn start(mut cmd: std::process::Command) -> Result<()> {
    cmd.spawn()
        .map_err(|e| anyhow::anyhow!("cannot start the file manager: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands are read, not started: no window opens on the owner's screen during a test.
    #[cfg(unix)]
    fn args_of(cmd: std::process::Command) -> Vec<String> {
        cmd.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn the_file_manager_takes_the_file_itself() {
        let path = std::path::Path::new("/tmp/photocat-test/photo.jpg");
        if cfg!(target_os = "macos") {
            assert_eq!(args_of(mac_command(path)), ["-R", "/tmp/photocat-test/photo.jpg"]);
        } else {
            // The fallback is the folder; the selection itself is the D-Bus call.
            assert_eq!(args_of(folder_command(path)), ["/tmp/photocat-test"]);
        }
    }

    /// M38.2: a D-Bus call needs a URI, and a path with spaces or Cyrillic is encoded byte by
    /// byte — the file manager gets the file, not a broken name.
    /// M38.2: a file manager without the FreeDesktop service is called by its own name — the
    /// handler of `inode/directory`, never a guess between the installed ones.
    #[cfg(unix)]
    #[test]
    fn the_default_file_manager_command_selects_the_file() {
        if cfg!(target_os = "macos") {
            return;
        }
        let path = std::path::Path::new("/tmp/a b.jpg");
        let uri = "file:///tmp/a%20b.jpg";
        // PCManFM has no select verb: it is never called with the file, or the photo would open
        // in an image viewer. Its folder is the fallback.
        assert!(select_command("pcmanfm.desktop", path, uri).is_none());
        assert!(select_command("pcmanfm-qt.desktop", path, uri).is_none());
        let dolphin =
            select_command("org.kde.dolphin.desktop", path, uri).expect("dolphin is known");
        assert_eq!(args_of(dolphin), ["--select", "/tmp/a b.jpg"]);
        let nautilus =
            select_command("org.gnome.Nautilus.desktop", path, uri).expect("nautilus is known");
        assert_eq!(args_of(nautilus), ["--select", uri]);
        assert!(select_command("some-manager.desktop", path, uri).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn the_file_uri_encodes_the_path() {
        if cfg!(target_os = "macos") {
            return;
        }
        assert_eq!(
            file_uri(std::path::Path::new("/tmp/a b/photo.jpg")).as_deref(),
            Some("file:///tmp/a%20b/photo.jpg")
        );
        assert_eq!(
            file_uri(std::path::Path::new("/tmp/фото.jpg")).as_deref(),
            Some("file:///tmp/%D1%84%D0%BE%D1%82%D0%BE.jpg")
        );
        assert_eq!(file_uri(std::path::Path::new("photo.jpg")), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_file_manager_selects_the_file() {
        let path = std::path::Path::new(r"C:\photos\photo.jpg");
        let args: Vec<String> = file_manager_command(path)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[0], "/select,");
        assert!(args[1].ends_with("photo.jpg"));
    }
}
