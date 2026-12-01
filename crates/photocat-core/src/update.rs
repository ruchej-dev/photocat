//! The update check (M34.2, M34.3): the newest release at GitHub, the asset that fits this build,
//! and the rules that keep the check quiet.
//!
//! This is the second and last network use of the program (ADR 0067). It is consent-gated, it sends
//! nothing about the archive — no path, no name, no count, no query — and it reveals an IP to GitHub
//! exactly as a manual download already does. The request has a fixed path, no query string and no
//! body, so the answer cannot depend on anything but the release that is published.
//!
//! Everything that is not a working network lives here as a pure function: the release answer is
//! parsed from a body, the transport is a trait, and the decision “is it time to look” takes the
//! clock as an argument. The tests therefore need neither a network nor a release.

use std::time::Duration;

/// The page a person downloads from.
pub const RELEASES_PAGE: &str = "https://github.com/ruchej-dev/photocat/releases";

/// `https://api.github.com/repos/<owner>/<repo>/releases/latest` for this build's repository. A fork
/// with a different `repository` in `Cargo.toml` checks itself.
pub fn api_url() -> Option<String> {
    crate::version::repository_slug()
        .map(|slug| format!("https://api.github.com/repos/{slug}/releases/latest"))
}

/// A file of the release: the name GitHub gives it, its size and where the browser takes it from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub url: String,
}

/// The release as this code reads it: the version without the `v`, its date, “What's new” and the
/// downloadable files. Nothing else of the GitHub answer is kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub body: String,
    pub assets: Vec<Asset>,
}

impl Release {
    /// The file this build prefers: the `.zip` on Windows, the `.dmg` on macOS, the portable
    /// `.tar.gz` on Linux — the `.deb` and the Arch package stand next to it for a person who
    /// installs that way.
    pub fn preferred(&self, build: Build) -> Option<&Asset> {
        build
            .preferred_suffixes()
            .iter()
            .find_map(|suffix| self.assets.iter().find(|a| a.name.ends_with(suffix)))
    }

    /// The release notes as plain lines: no Markdown renderer and no links inside the text. The
    /// card shows at most `max` of them and points at the release page for the rest.
    pub fn notes(&self, max: usize) -> Vec<String> {
        self.body
            .lines()
            .map(plain_line)
            .filter(|l| !l.is_empty())
            .take(max)
            .collect()
    }

    /// The last answer as one `settings` value (M34.3): the row is read on a start, so the window
    /// can show what it already knows without another request.
    pub fn to_json(&self) -> String {
        let assets: Vec<serde_json::Value> = self
            .assets
            .iter()
            .map(|a| {
                serde_json::json!({"name": a.name, "size": a.size,
                                   "browser_download_url": a.url})
            })
            .collect();
        serde_json::json!({
            "tag_name": self.version,
            "published_at": self.date,
            "body": self.body,
            "assets": assets,
        })
        .to_string()
    }

    /// The same answer back from `settings`; a broken or old value is `None`, never a panic.
    pub fn from_json(s: &str) -> Option<Release> {
        parse_release(s)
    }
}

/// One line of a Markdown body as the card shows it: the heading and list marks go, the text stays.
fn plain_line(line: &str) -> String {
    let line = line.trim();
    let line = line.trim_start_matches('#').trim();
    let line = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).unwrap_or(line);
    line.trim().to_string()
}

/// The build the running binary is: the choice of the asset is a `cfg`, never a stored flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    Linux,
    Windows,
    MacOs,
    Other,
}

impl Build {
    pub fn this() -> Build {
        if cfg!(target_os = "windows") {
            Build::Windows
        } else if cfg!(target_os = "macos") {
            Build::MacOs
        } else if cfg!(target_os = "linux") {
            Build::Linux
        } else {
            Build::Other
        }
    }

    /// The name endings this build prefers, in the order of preference. An empty list means the
    /// release page is offered instead of a file.
    pub fn preferred_suffixes(self) -> &'static [&'static str] {
        match self {
            Build::Windows => &["windows-x86_64.zip"],
            Build::MacOs => &[".dmg", "macos-arm64.tar.gz"],
            Build::Linux => &["linux-x86_64.tar.gz", "_amd64.deb", "x86_64.pkg.tar.zst"],
            Build::Other => &[],
        }
    }

    /// One sentence about the last step of an install on this system: the app never installs
    /// anything by itself, installation is manual on every platform while the program lives on
    /// GitHub only (the owner's call of 2026-11-30).
    pub fn install_step(self) -> &'static str {
        match self {
            Build::Windows => {
                "Unpack the folder over the old one and start photocat-start.cmd."
            }
            Build::MacOs => "Open the .dmg and drag photocat.app into Applications.",
            Build::Linux => {
                "Unpack the folder over the old one, or install the .deb with the system's package manager."
            }
            Build::Other => "Open the release page and take the file for this system.",
        }
    }
}

/// How often the app looks for a newer release (`settings.update_check`). `Manual` means only the
/// “Check now” press looks; `Never` means no request at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Check {
    Never,
    #[default]
    Daily,
    Weekly,
    Manual,
}

impl Check {
    pub const ALL: [Check; 4] = [Check::Never, Check::Daily, Check::Weekly, Check::Manual];

    pub fn as_str(self) -> &'static str {
        match self {
            Check::Never => "never",
            Check::Daily => "daily",
            Check::Weekly => "weekly",
            Check::Manual => "manual",
        }
    }

    /// An unknown value from an old DB means the default, never a panic.
    pub fn parse(value: &str) -> Check {
        match value.trim() {
            "never" => Check::Never,
            "weekly" => Check::Weekly,
            "manual" => Check::Manual,
            _ => Check::Daily,
        }
    }

    /// How long the answer stays fresh; `None` means “not on a timer”.
    pub fn interval(self) -> Option<chrono::Duration> {
        match self {
            Check::Never | Check::Manual => None,
            Check::Daily => Some(chrono::Duration::hours(24)),
            Check::Weekly => Some(chrono::Duration::days(7)),
        }
    }
}

/// Whether it is time to look. One function for the window and the tests: the clock is an argument,
/// so a day, a week and “never” are checked without waiting.
///
/// * no consent → no request, whatever the mode says;
/// * `Never` and `Manual` → no automatic request;
/// * never checked → look at once;
/// * a date in the future (the clock was turned back) → wait an interval, no panic.
pub fn due(
    mode: Check,
    consent: bool,
    last: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    if !consent {
        return false;
    }
    let Some(interval) = mode.interval() else {
        return false;
    };
    match last {
        None => true,
        Some(last) => now.signed_duration_since(last) >= interval || last > now,
    }
}

/// One GET to the GitHub API: the fixed path and the four headers it asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(String, String)>,
}

/// The request this build makes. No query string, no body, no cookie jar: the path is fixed, so
/// GitHub learns an IP and a version and nothing else.
pub fn request(version: &str, etag: Option<&str>) -> Request {
    let mut headers = vec![
        ("User-Agent".to_string(), format!("photocat/{version}")),
        (
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        ),
        (
            "X-GitHub-Api-Version".to_string(),
            "2022-11-28".to_string(),
        ),
    ];
    if let Some(etag) = etag.filter(|e| !e.trim().is_empty()) {
        headers.push(("If-None-Match".to_string(), etag.to_string()));
    }
    Request {
        url: api_url().unwrap_or_default(),
        headers,
    }
}

/// What came back from the API: the status, the `ETag` of the answer and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub etag: Option<String>,
    pub body: String,
    /// Why the body could not be read to its end, if it could not. A `304` has no body at all —
    /// GitHub still answers with a compressed body whose stream ends immediately, and a decoder
    /// reports that as an error, so the status decides before the body is believed.
    pub body_error: Option<String>,
}

/// The network, as one method: a fixture in a test, `ureq` in the program.
pub trait Transport {
    fn get(&self, req: &Request) -> Result<Answer, String>;
}

/// The answer of a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A newer release is published (the caller compares the version with its own).
    News(Release),
    /// `304 Not Modified`: no news and no rate limit spent.
    Same,
    /// Nothing learned — offline, a blocked host, a `403`/`429`, a broken answer. The owner is not
    /// told: the next interval tries again.
    Quiet(String),
}

/// The size of an answer this code is willing to read. The release body is a few kilobytes; the
/// limit is what keeps a captive portal or a hostile answer from filling memory.
pub const MAX_ANSWER: u64 = 256 * 1024;

/// The real transport: one agent with a five-second ceiling and a `304` that is an answer, not an
/// error.
pub struct Network {
    agent: ureq::Agent,
}

impl Network {
    pub fn new() -> Network {
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(5)))
            .http_status_as_error(false)
            .user_agent(concat!("photocat/", env!("PHOTOCAT_VERSION")))
            .build()
            .into();
        Network { agent }
    }
}

impl Default for Network {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for Network {
    fn get(&self, req: &Request) -> Result<Answer, String> {
        let mut call = self.agent.get(&req.url);
        for (name, value) in &req.headers {
            call = call.header(name.as_str(), value.as_str());
        }
        let mut resp = call.call().map_err(|e| format!("{e}"))?;
        let status = resp.status().as_u16();
        let etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        // A capped read of the decoded body: `take` stops at the ceiling instead of trusting a
        // `Content-Length` a hostile or broken server chose (M34.3).
        use std::io::Read as _;
        let mut body = Vec::new();
        let body_error = resp
            .body_mut()
            .as_reader()
            .take(MAX_ANSWER)
            .read_to_end(&mut body)
            .err()
            .map(|e| format!("{e}"));
        Ok(Answer {
            status,
            etag,
            body: String::from_utf8_lossy(&body).into_owned(),
            body_error,
        })
    }
}

/// The answer of one check with the `ETag` that came with it: the caller stores the tag, so the
/// next check can ask `If-None-Match` and spend no rate limit on “no news”.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub outcome: Outcome,
    pub etag: Option<String>,
}

/// The check itself: one request, one answer, no retry. A `304` is “no news”, a `200` is parsed, and
/// everything else is a quiet failure.
pub fn check(transport: &dyn Transport, req: &Request) -> Reply {
    let answer = match transport.get(req) {
        Ok(a) => a,
        Err(e) => return Reply { outcome: Outcome::Quiet(e), etag: None },
    };
    let outcome = match answer.status {
        // A `304` says “no news” by its status; its body is not read and cannot matter.
        304 => Outcome::Same,
        200 => match answer.body_error {
            // A body that stopped half-way is no release, whatever it holds.
            Some(e) => Outcome::Quiet(e),
            None => match parse_release(&answer.body) {
                Some(release) => Outcome::News(release),
                None => Outcome::Quiet("the answer is not a release".to_string()),
            },
        },
        other => Outcome::Quiet(format!("HTTP {other}")),
    };
    Reply {
        outcome,
        etag: answer.etag,
    }
}

/// The fields of `releases/latest` this code reads, and nothing more.
pub fn parse_release(body: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let version = v.get("tag_name")?.as_str()?.trim().trim_start_matches('v');
    if version.is_empty() {
        return None;
    }
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Asset {
                        name: a.get("name")?.as_str()?.to_string(),
                        size: a.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                        url: a.get("browser_download_url")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Release {
        version: version.to_string(),
        date: v
            .get("published_at")
            .and_then(|d| d.as_str())
            .unwrap_or("")
            .to_string(),
        body: v
            .get("body")
            .and_then(|b| b.as_str())
            .unwrap_or("")
            .to_string(),
        assets,
    })
}

/// A version as SemVer reads it: the three numbers and, if present, the pre-release tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Semver {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl Semver {
    /// `1.2.3`, `v1.2.3`, `0.2.0-rc.1`; the build metadata after `+` is ignored.
    pub fn parse(s: &str) -> Option<Semver> {
        let s = s.trim().trim_start_matches('v');
        let s = s.split('+').next().unwrap_or(s);
        let (core, pre) = match s.split_once('-') {
            Some((core, pre)) => (core, Some(pre.to_string())),
            None => (s, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Semver {
            major,
            minor,
            patch,
            pre,
        })
    }

    fn numbers(&self) -> (u64, u64, u64) {
        (self.major, self.minor, self.patch)
    }
}

impl Ord for Semver {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match self.numbers().cmp(&other.numbers()) {
            Ordering::Equal => match (&self.pre, &other.pre) {
                // A release is newer than any of its pre-releases: 0.2.0 > 0.2.0-rc.1.
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_pre(a, b),
            },
            other => other,
        }
    }
}

impl PartialOrd for Semver {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Dot-separated pre-release identifiers: numeric ones compare as numbers and rank below
/// alphanumeric ones, a shorter list ranks lower when every shared part is equal.
fn compare_pre(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut a, mut b) = (a.split('.'), b.split('.'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// The sentence the window and `--check-updates` say after a check (M34.3): one wording, one
/// place, so the command and the press cannot drift apart.
pub fn sentence(lang: crate::i18n::Lang, outcome: &Outcome, running: &str) -> String {
    use crate::i18n;
    match outcome {
        Outcome::News(release) if is_newer(&release.version, running) => i18n::fill(
            lang,
            "a newer release: {} (this build is {})",
            &[release.version.clone(), running.to_string()],
        ),
        Outcome::News(_) => i18n::fill(
            lang,
            "{} is the newest release",
            &[running.to_string()],
        ),
        Outcome::Same => i18n::fill(
            lang,
            "no news: {} is the newest (the answer is not modified)",
            &[running.to_string()],
        ),
        Outcome::Quiet(reason) => i18n::fill(
            lang,
            "the check did not answer: {}",
            std::slice::from_ref(reason),
        ),
    }
}

/// Whether `candidate` is newer than `running`. An unparsable version is never “newer”: a check
/// that cannot read an answer must not nag.
pub fn is_newer(candidate: &str, running: &str) -> bool {
    match (Semver::parse(candidate), Semver::parse(running)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_with(names: &[(&str, u64)]) -> Release {
        Release {
            version: "0.2.0".into(),
            date: "2026-12-20T10:00:00Z".into(),
            body: "## What's new\n\n- Faster indexing\n- The update check\n".into(),
            assets: names
                .iter()
                .map(|(name, size)| Asset {
                    name: (*name).to_string(),
                    size: *size,
                    url: format!("https://example.invalid/{name}"),
                })
                .collect(),
        }
    }

    #[test]
    fn the_version_comparison_follows_semver() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("0.2.0", "0.2.0-rc.1"));
        assert!(is_newer("0.2.0-rc.2", "0.2.0-rc.1"));
        assert!(is_newer("0.2.0-rc.10", "0.2.0-rc.9"));
        assert!(is_newer("0.2.0-alpha", "0.2.0-1"));
        assert!(!is_newer("not a version", "0.1.0"));
    }

    #[test]
    fn the_asset_fits_the_build() {
        let release = release_with(&[
            ("photocat-0.2.0-windows-x86_64.zip", 10),
            ("photocat-macos-0.2.0.dmg", 20),
            ("photocat-0.2.0-linux-x86_64.tar.gz", 30),
            ("photocat_0.2.0_amd64.deb", 40),
        ]);
        assert_eq!(
            release.preferred(Build::Windows).map(|a| a.name.as_str()),
            Some("photocat-0.2.0-windows-x86_64.zip")
        );
        assert_eq!(
            release.preferred(Build::MacOs).map(|a| a.name.as_str()),
            Some("photocat-macos-0.2.0.dmg")
        );
        assert_eq!(
            release.preferred(Build::Linux).map(|a| a.name.as_str()),
            Some("photocat-0.2.0-linux-x86_64.tar.gz")
        );
        assert_eq!(release.preferred(Build::Other), None);
        // A release without a file for this build offers the page instead of guessing.
        let bare = release_with(&[("photocat-macos-0.2.0.dmg", 20)]);
        assert_eq!(bare.preferred(Build::Windows), None);
    }

    #[test]
    fn the_request_is_one_fixed_get() {
        let req = request("0.1.0", None);
        assert!(req.url.ends_with("/releases/latest"), "{}", req.url);
        assert!(!req.url.contains('?'));
        let header = |name: &str| {
            req.headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(header("User-Agent"), Some("photocat/0.1.0"));
        assert_eq!(header("Accept"), Some("application/vnd.github+json"));
        assert_eq!(header("X-GitHub-Api-Version"), Some("2022-11-28"));
        assert_eq!(header("If-None-Match"), None);
        let cached = request("0.1.0", Some("W/\"abc\""));
        assert_eq!(
            cached
                .headers
                .iter()
                .find(|(n, _)| n == "If-None-Match")
                .map(|(_, v)| v.as_str()),
            Some("W/\"abc\"")
        );
    }

    #[test]
    fn the_interval_is_the_settings_word_and_never_means_never() {
        let now = chrono::Utc::now();
        let day = chrono::Duration::hours(24);
        assert!(!due(Check::Never, true, None, now));
        assert!(!due(Check::Manual, true, None, now));
        assert!(!due(Check::Daily, false, None, now));
        assert!(due(Check::Daily, true, None, now));
        assert!(!due(Check::Daily, true, Some(now - day / 2), now));
        assert!(due(Check::Daily, true, Some(now - day * 2), now));
        assert!(!due(Check::Weekly, true, Some(now - day * 2), now));
        assert!(due(Check::Weekly, true, Some(now - day * 8), now));
        // A clock turned back does not cause a check loop.
        assert!(due(Check::Daily, true, Some(now + day), now));
    }

    #[test]
    fn the_answer_is_parsed_and_a_304_is_no_news() {
        let body = r#"{
            "tag_name": "v0.2.0",
            "published_at": "2026-12-20T10:00:00Z",
            "body": "Faster indexing",
            "assets": [{"name": "photocat-0.2.0-linux-x86_64.tar.gz", "size": 27, "browser_download_url": "https://example.invalid/a"}],
            "extra": "ignored"
        }"#;
        let release = parse_release(body).expect("the fixture parses");
        assert_eq!(release.version, "0.2.0");
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.assets[0].size, 27);

        struct Fixed(u16, &'static str);
        impl Transport for Fixed {
            fn get(&self, _: &Request) -> Result<Answer, String> {
                Ok(Answer {
                    status: self.0,
                    etag: Some("\"etag\"".into()),
                    body: self.1.into(),
                    body_error: None,
                })
            }
        }
        let req = request("0.1.0", None);
        let same = check(&Fixed(304, ""), &req);
        assert_eq!(same.outcome, Outcome::Same);
        assert_eq!(same.etag.as_deref(), Some("\"etag\""));
        let news = check(&Fixed(200, body), &req);
        assert!(matches!(news.outcome, Outcome::News(r) if r.version == "0.2.0"));
        assert!(matches!(check(&Fixed(200, "{"), &req).outcome, Outcome::Quiet(_)));
        assert!(matches!(check(&Fixed(403, ""), &req).outcome, Outcome::Quiet(_)));
        assert!(matches!(check(&Fixed(429, ""), &req).outcome, Outcome::Quiet(_)));
        assert!(matches!(check(&Fixed(500, ""), &req).outcome, Outcome::Quiet(_)));
    }

    #[test]
    fn the_last_answer_survives_a_trip_through_the_settings() {
        let release = release_with(&[("photocat-0.2.0-linux-x86_64.tar.gz", 30)]);
        let back = Release::from_json(&release.to_json()).expect("the stored answer parses");
        assert_eq!(back, release);
        assert_eq!(back.notes(20), vec!["What's new", "Faster indexing", "The update check"]);
        assert_eq!(Release::from_json("not json"), None);
        assert_eq!(Release::from_json(""), None);
    }
}
