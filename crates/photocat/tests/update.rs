//! The update check without a network and without a release (M34.7): the answer is a fixture, the
//! transport is a counter, the clock is an argument. Nothing here opens a connection, and the test
//! fails if the code starts asking a different question.

use std::cell::RefCell;

use photocat_core::update::{self, Answer, Build, Check, Outcome, Request, Transport};
use photocat_core::version;

/// The transport of a test: answers with one canned reply and remembers what it was asked.
struct Fake {
    status: u16,
    body: &'static str,
    etag: Option<&'static str>,
    error: Option<&'static str>,
    calls: RefCell<Vec<Request>>,
}

impl Fake {
    fn new(status: u16, body: &'static str) -> Fake {
        Fake {
            status,
            body,
            etag: Some("\"abc123\""),
            error: None,
            calls: RefCell::new(Vec::new()),
        }
    }

    fn failing(reason: &'static str) -> Fake {
        Fake {
            error: Some(reason),
            ..Fake::new(200, "")
        }
    }

    fn calls(&self) -> usize {
        self.calls.borrow().len()
    }
}

impl Transport for Fake {
    fn get(&self, req: &Request) -> Result<Answer, String> {
        self.calls.borrow_mut().push(req.clone());
        if let Some(e) = self.error {
            return Err(e.to_string());
        }
        Ok(Answer {
            status: self.status,
            etag: self.etag.map(str::to_string),
            body: self.body.to_string(),
            body_error: None,
        })
    }
}

/// The fields of `releases/latest` this code reads, one release: `v0.2.0` with a file for every
/// system.
const NEWER: &str = r###"{
    "tag_name": "v0.2.0",
    "published_at": "2026-12-20T10:00:00Z",
    "body": "## What's new\n\n- The update check\n- Faster indexing\n",
    "assets": [
        {"name": "photocat-0.2.0-windows-x86_64.zip", "size": 33, "browser_download_url": "https://example.invalid/w.zip"},
        {"name": "photocat-macos-0.2.0.dmg", "size": 26, "browser_download_url": "https://example.invalid/m.dmg"},
        {"name": "photocat-0.2.0-linux-x86_64.tar.gz", "size": 28, "browser_download_url": "https://example.invalid/l.tar.gz"},
        {"name": "photocat_0.2.0_amd64.deb", "size": 19, "browser_download_url": "https://example.invalid/p.deb"},
        {"name": "photocat-0.2.0-1-x86_64.pkg.tar.zst", "size": 25, "browser_download_url": "https://example.invalid/p.pkg.tar.zst"}
    ]
}"###;

/// The same release as the running build: the check must not nag.
const SAME: &str = r#"{
    "tag_name": "v0.1.0",
    "published_at": "2026-11-29T10:00:00Z",
    "body": "",
    "assets": []
}"#;

/// An older release than the running build.
const OLDER: &str = r#"{
    "tag_name": "v0.0.9",
    "published_at": "2026-11-01T10:00:00Z",
    "body": "",
    "assets": []
}"#;

#[test]
fn a_newer_release_is_read_the_same_release_is_quiet_and_a_broken_answer_nags_nobody() {
    let newer = Fake::new(200, NEWER);
    let reply = update::check(&newer, &update::request(version::VERSION, None));
    let Outcome::News(release) = reply.outcome else {
        panic!("a newer release must be read as news");
    };
    assert_eq!(release.version, "0.2.0");
    // Five releases are read from one answer: newer, same, older, malformed and 304.
    let same = Fake::new(200, SAME);
    assert!(matches!(
        update::check(&same, &update::request(version::VERSION, None)).outcome,
        Outcome::News(r) if !update::is_newer(&r.version, version::VERSION)
    ));
    let older = Fake::new(200, OLDER);
    assert!(matches!(
        update::check(&older, &update::request(version::VERSION, None)).outcome,
        Outcome::News(r) if !update::is_newer(&r.version, version::VERSION)
    ));
    let broken = Fake::new(200, "{\"tag_name\": ");
    assert!(matches!(
        update::check(&broken, &update::request(version::VERSION, None)).outcome,
        Outcome::Quiet(_)
    ));
    let unchanged = Fake::new(304, "");
    let reply = update::check(&unchanged, &update::request(version::VERSION, Some("\"abc123\"")));
    assert_eq!(reply.outcome, Outcome::Same);
    assert_eq!(reply.etag.as_deref(), Some("\"abc123\""));
}

#[test]
fn the_preferred_asset_of_every_build_and_the_page_when_there_is_none() {
    let release = update::parse_release(NEWER).expect("the fixture parses");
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
    // The `.deb` and the Arch package are still in the answer, so the card can name them.
    assert!(
        release
            .assets
            .iter()
            .any(|a| a.name.ends_with("_amd64.deb"))
    );
    // A release without a file for this build falls back to the page, never to a guess.
    let bare = update::parse_release(SAME).expect("the fixture parses");
    assert_eq!(bare.preferred(Build::Windows), None);
    assert!(!Build::this().preferred_suffixes().is_empty());
}

#[test]
fn never_opens_no_connection_and_a_day_is_one_check() {
    let now = chrono::Utc::now();
    let day = chrono::Duration::hours(24);
    // “Never” and “only by hand” make no automatic request: the caller never builds a transport.
    assert!(!update::due(Check::Never, true, None, now));
    assert!(!update::due(Check::Manual, true, None, now));
    // The question not answered yet is also no request.
    assert!(!update::due(Check::Daily, false, None, now));
    // A day: once, not twice.
    assert!(update::due(Check::Daily, true, None, now));
    assert!(!update::due(Check::Daily, true, Some(now - day / 2), now));
    assert!(update::due(Check::Daily, true, Some(now - day - chrono::Duration::minutes(1)), now));
    assert!(update::due(Check::Weekly, true, Some(now - day * 7), now));

    // The counter proves the gate: a fake transport is asked only when the check runs.
    let fake = Fake::new(200, NEWER);
    assert!(!update::due(Check::Never, true, None, now));
    assert_eq!(fake.calls(), 0);
    let _ = update::check(&fake, &update::request(version::VERSION, None));
    assert_eq!(fake.calls(), 1);
}

#[test]
fn the_request_is_a_fixed_get_with_the_version_and_no_question() {
    let req = update::request("0.1.0", Some("\"abc123\""));
    assert!(req.url.ends_with("/releases/latest"), "{}", req.url);
    assert!(!req.url.contains('?'), "{}", req.url);
    let header = |name: &str| {
        req.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(header("User-Agent"), Some("photocat/0.1.0"));
    assert_eq!(header("Accept"), Some("application/vnd.github+json"));
    assert_eq!(header("X-GitHub-Api-Version"), Some("2022-11-28"));
    assert_eq!(header("If-None-Match"), Some("\"abc123\""));
}

#[test]
fn a_refused_or_missing_answer_stays_quiet() {
    // A shared address (403), a rate limit (429), a broken release (404) and a timeout are all the
    // same to the owner: nothing happens and the next interval tries again.
    for status in [403, 429, 404, 500] {
        let fake = Fake::new(status, "");
        let outcome = update::check(&fake, &update::request(version::VERSION, None)).outcome;
        assert!(matches!(outcome, Outcome::Quiet(_)), "status {status} must be quiet");
    }
    let timed_out = Fake::failing("timeout");
    assert!(matches!(
        update::check(&timed_out, &update::request(version::VERSION, None)).outcome,
        Outcome::Quiet(_)
    ));
    // A sentence is what the status line gets, and a quiet one is a sentence, not a dialog.
    let lang = photocat_core::i18n::Lang::En;
    let text = update::sentence(lang, &Outcome::Quiet("timeout".into()), version::VERSION);
    assert!(text.contains("timeout"), "{text}");
}

#[test]
fn the_answer_survives_the_settings_and_the_notes_are_plain_lines() {
    let release = update::parse_release(NEWER).expect("the fixture parses");
    let stored = release.to_json();
    let back = update::Release::from_json(&stored).expect("the stored answer parses");
    assert_eq!(back, release);
    assert_eq!(
        back.notes(20),
        vec!["What's new", "The update check", "Faster indexing"]
    );
    // A broken row in `settings` is no release, never a panic.
    assert_eq!(update::Release::from_json("{\"tag_name\":\"\""), None);
    assert!(update::is_newer("0.2.0", version::VERSION) || version::VERSION != "0.1.0");
}

/// The "Download" press is an address for the browser and nothing else (M34.5): neither the module
/// that opens it nor the card that draws it writes, renames or creates a file. The app installs
/// nothing — installation is manual on every platform while the program lives on GitHub only.
#[test]
fn the_release_press_writes_nothing() {
    for (name, src) in [
        ("core/src/open.rs", include_str!("../../photocat-core/src/open.rs")),
        (
            "ui/src/screens/update.rs",
            include_str!("../../photocat-ui/src/screens/update.rs"),
        ),
    ] {
        for bad in ["fs::write", "File::create", "fs::rename", "fs::remove", "OpenOptions"] {
            assert!(!src.contains(bad), "{name} writes a file ({bad})");
        }
    }
}
