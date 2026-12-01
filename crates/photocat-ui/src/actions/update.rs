//! The update check inside the window (M34.3, M34.5): one background request, the answer written
//! into `settings`, the chip it raises and the press that hands a link to the browser.
//!
//! A frame never waits for the network: the request runs on its own thread, the frame reads the
//! channel and asks for a repaint when the answer lands. A quiet failure — offline, a blocked
//! host, a `403`/`429` — leaves no message at all; the next interval tries again.

use crate::app::App;
use photocat_core::update;
use photocat_core::version;
use photocat_data::db;
use std::sync::mpsc;
use std::time::Duration;

impl App {
    /// Whether this session still owes the archive a look (M34.3). A start looks at most once, and
    /// only after the owner's one-time question has been answered with “yes”.
    pub(crate) fn update_due(&self) -> bool {
        if self.update_started || self.update_rx.is_some() {
            return false;
        }
        update::due(
            self.settings.update_check,
            self.settings.update_consent,
            self.settings.last_update_check(),
            chrono::Utc::now(),
        )
    }

    /// Start one request off the UI thread. The owner's own press (“Check now”) is consent too, so
    /// it starts even before the question is answered; the automatic check waits for
    /// `update_consent`.
    pub(crate) fn start_update_check(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        self.update_started = true;
        let etag = (!self.settings.update_etag.is_empty()).then(|| self.settings.update_etag.clone());
        let request = update::request(version::VERSION, etag.as_deref());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let network = update::Network::new();
            let _ = tx.send(update::check(&network, &request));
        });
        self.update_rx = Some(rx);
    }

    /// The answer of the check: the settings keep the version, the notes, the `ETag` and the date,
    /// so a start shows what is known without another request. A newer release raises the chip and
    /// says so in the status line; “no news” and a failure are silent.
    pub(crate) fn pump_update(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.update_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(reply) => {
                self.update_rx = None;
                if let Some(etag) = reply.etag {
                    self.settings.update_etag = etag;
                }
                self.settings.update_checked_at = chrono::Utc::now().to_rfc3339();
                if let update::Outcome::News(release) = &reply.outcome {
                    self.settings.update_latest = release.to_json();
                    self.available_update = self.settings.update_available();
                    self.status = update::sentence(
                        self.settings.lang,
                        &reply.outcome,
                        version::VERSION,
                    );
                }
                self.save_settings_quiet();
                ctx.request_repaint();
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.update_rx = None;
            }
        }
    }

    /// Hand a link to the default browser (M34.5). Nothing else happens: no download of ours, no
    /// file replaced, no restart. A browser that cannot start leaves the address in the status
    /// line, where it stays selectable.
    pub(crate) fn open_link(&mut self, url: &str) {
        let lang = self.settings.lang;
        match photocat_core::open::in_browser(url) {
            Ok(()) => self.status = url.to_string(),
            Err(e) => {
                self.fail(photocat_core::i18n::fill(
                    lang,
                    "cannot open the browser: {}",
                    &[format!("{e:#}")],
                ));
                self.status = url.to_string();
            }
        }
    }

    /// Write the settings without touching the status line: the check's answer is not an action of
    /// the owner, and “settings saved” after every silent look would be noise.
    pub(crate) fn save_settings_quiet(&mut self) {
        if let Ok(conn) = db::open(&self.db_path) {
            let _ = db::save_settings(&conn, &self.settings);
        }
    }
}
