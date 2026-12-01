//! The identity of this build in one place (M34.1): the version from `Cargo.toml`, and the date,
//! the commit and the repository frozen by `build.rs`.
//!
//! `Cargo.toml` is the only source of the number: every packaging recipe fills `@VERSION@` from it,
//! the release workflow refuses a tag that disagrees with it, and `check.sh` compares it with the
//! newest heading of the changelog. Nothing here may be typed twice.

/// The program's name as a package, a release and a window spell it.
pub const NAME: &str = "photocat";

/// `X.Y.Z`, from the workspace's `version` line.
pub const VERSION: &str = env!("PHOTOCAT_VERSION");

/// `YYYY-MM-DD` (UTC) of the build, from `build.rs`.
pub const BUILD_DATE: &str = env!("PHOTOCAT_BUILD_DATE");

/// The short commit of the tree that was built, or `unknown`.
pub const COMMIT: &str = env!("PHOTOCAT_COMMIT");

/// The repository the releases live in, from `Cargo.toml`'s `repository`.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// `photocat 0.1.0` — the line `--version` prints and the card shows.
pub fn line() -> String {
    format!("{NAME} {VERSION}")
}

/// `owner/repo`, the one form the GitHub API takes: `ruchej-dev/photocat`.
pub fn repository_slug() -> Option<&'static str> {
    let rest = REPOSITORY.strip_prefix("https://github.com/")?;
    let slug = rest.trim_end_matches('/');
    if slug.matches('/').count() == 1 {
        Some(slug)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_the_manifest_one_and_the_date_is_a_date() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert_eq!(line(), format!("photocat {VERSION}"));
        assert!(
            BUILD_DATE.len() == 10 && BUILD_DATE.as_bytes()[4] == b'-',
            "the build date is YYYY-MM-DD, got {BUILD_DATE}"
        );
        assert!(!COMMIT.is_empty());
    }

    #[test]
    fn the_repository_gives_a_github_slug() {
        assert_eq!(repository_slug(), Some("ruchej-dev/photocat"));
    }
}
