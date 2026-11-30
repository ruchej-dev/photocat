//! One spelling of a path, on every system (M36.1).
//!
//! `std::fs::canonicalize` on Windows answers with a **verbatim** path — `\\?\C:\Users\…`, and
//! `\\?\UNC\server\share\…` for a network share. The prefix is legal for the system calls and
//! ugly everywhere else: it reached the file card, the viewer, the CLI reports and the album
//! export, and — the real harm — it made a path stored in the DB incomparable with the folder the
//! owner picked in the folder list (`C:\Users\…`), so on Windows the folder switch and the
//! per-catalog passes matched no row at all.
//!
//! The archive keeps its rows as they are: the identity of a file is its path, and rewriting
//! 45 000 of them for a display bug would be a worse cure. Everything that *compares* or *shows*
//! a path goes through this module instead.

use std::borrow::Cow;

/// The verbatim prefix and the `UNC` form behind it.
const VERBATIM: &str = r"\\?\";
const VERBATIM_UNC: &str = r"\\?\UNC\";

/// The path without Windows' verbatim prefix: `\\?\C:\a` → `C:\a`, `\\?\UNC\srv\share\x` →
/// `\\srv\share\x`, and a POSIX path unchanged. Idempotent, so it can be applied twice.
pub fn strip_verbatim(path: &str) -> Cow<'_, str> {
    if let Some(rest) = path.strip_prefix(VERBATIM_UNC) {
        return Cow::Owned(format!(r"\\{rest}"));
    }
    match path.strip_prefix(VERBATIM) {
        Some(rest) => Cow::Borrowed(rest),
        None => Cow::Borrowed(path),
    }
}

/// The form a path is shown in: the one the owner types in a folder field, not the one the system
/// call produced.
pub fn display(path: &str) -> Cow<'_, str> {
    strip_verbatim(path)
}

/// Whether `path` lies inside `root`, a component-wise prefix on the stripped forms, so
/// `/archive2` is not inside `/archive` and `\\?\C:\photos\a.jpg` is inside `C:\photos`.
/// A trailing separator on either side is ignored; an empty root contains nothing.
pub fn under(path: &str, root: &str) -> bool {
    if root.is_empty() {
        return false;
    }
    let path = strip_verbatim(path);
    let root = strip_verbatim(root);
    let root = root.trim_end_matches(['/', '\\']);
    if root.is_empty() {
        // `\` and `C:\` were trimmed to nothing: everything below such a root is inside it.
        return !path.is_empty();
    }
    // Windows paths are case-insensitive and this comparison must hold for a row written by
    // `canonicalize` against a folder the owner typed by hand, on any platform the test runs on.
    let windows = root.contains('\\') || path.contains('\\') || root.contains(':'); 
    let head = path.get(..root.len());
    let matched = match head {
        Some(h) if windows => h.eq_ignore_ascii_case(root),
        Some(h) => h == root,
        None => false,
    };
    if !matched {
        return false;
    }
    let rest = &path[root.len()..];
    rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verbatim_prefix_goes_away() {
        assert_eq!(strip_verbatim(r"\\?\C:\Users\alx\photo.jpg"), r"C:\Users\alx\photo.jpg");
        assert_eq!(strip_verbatim(r"\\?\UNC\server\share\x.jpg"), r"\\server\share\x.jpg");
        assert_eq!(strip_verbatim("/mnt/disk/photo.jpg"), "/mnt/disk/photo.jpg");
        assert_eq!(strip_verbatim(""), "");
        // Twice is once: the strip is idempotent.
        let once = strip_verbatim(r"\\?\C:\a").into_owned();
        assert_eq!(strip_verbatim(&once), r"C:\a");
        // A path that merely starts with two backslashes is not a verbatim one.
        assert_eq!(strip_verbatim(r"\\server\share"), r"\\server\share");
    }

    #[test]
    fn a_windows_row_matches_a_picked_folder_in_both_forms() {
        let row = r"\\?\C:\Users\alx\Pictures\2024\a.jpg";
        assert!(under(row, r"C:\Users\alx\Pictures"));
        assert!(under(row, r"C:\Users\alx\Pictures\"), "a trailing separator is ignored");
        assert!(under(row, r"\\?\C:\Users\alx\Pictures"), "or a prefix on the root side");
        assert!(!under(row, r"C:\Users\alx\Photos"), "a different folder");
        assert!(!under(row, r"C:\Users\al"), "a component, not a string prefix");
        assert!(under(r"C:\Users\alx\Pictures\2024\a.jpg", r"\\?\C:\Users\alx"), "and the reverse");
    }

    #[test]
    fn the_posix_rules_stay_what_they_were() {
        assert!(under("/archive/2024/a.jpg", "/archive"));
        assert!(!under("/archive2/a.jpg", "/archive"));
        assert!(under("/a.jpg", "/"));
        assert!(!under("/a.jpg", ""));
        assert!(!under("/archive/a.jpg", "/archive/off"));
    }

    #[test]
    fn the_shown_form_is_the_stripped_one() {
        assert_eq!(display(r"\\?\C:\a.jpg"), r"C:\a.jpg");
        assert_eq!(display("/home/alx/a.jpg"), "/home/alx/a.jpg");
    }
}
