//! `photocat --check-updates` (M34.3): the same check the window makes, printed for a script and
//! for a machine without a window. It is the owner's own command, so running it is the consent; the
//! answer is stored exactly as the window stores it.

use photocat_core::flags::flag_str;
use photocat_core::i18n;
use photocat_core::{update, version};
use photocat_data::db;
use anyhow::{bail, Result};
use std::path::PathBuf;

pub fn run(args: &[String]) -> Result<()> {
    let lang = super::language(args).unwrap_or_default();
    let db_path = db::resolve_db(flag_str(args, "--db").map(PathBuf::from).as_deref())?;
    let conn = db::open(&db_path)?;
    let mut settings = db::load_settings(&conn);

    let etag = if settings.update_etag.is_empty() {
        None
    } else {
        Some(settings.update_etag.as_str())
    };
    let req = update::request(version::VERSION, etag);
    let network = update::Network::new();
    let reply = update::check(&network, &req);
    let now = chrono::Utc::now();
    if reply.etag.is_some() {
        settings.update_etag = reply.etag.clone().unwrap_or_default();
    }

    match reply.outcome {
        update::Outcome::News(release) => {
            settings.update_latest = release.to_json();
            settings.update_checked_at = now.to_rfc3339();
            db::save_settings(&conn, &settings)?;
            let asset = release.preferred(update::Build::this());
            let files = match asset {
                Some(a) => format!(
                    " · {} ({})",
                    a.name,
                    db::human_in(lang, a.size as i64)
                ),
                None => format!(" · {}", i18n::t(lang, "no file for this system — the release page")),
            };
            println!(
                "{}",
                i18n::fill(
                    lang,
                    "newest release: {} from {}{}",
                    &[release.version.clone(), release.date.clone(), files]
                )
            );
            if update::is_newer(&release.version, version::VERSION) {
                println!(
                    "{}",
                    i18n::fill(
                        lang,
                        "this build is {} — a newer release exists",
                        &[version::VERSION.to_string()]
                    )
                );
            } else {
                println!(
                    "{}",
                    i18n::fill(
                        lang,
                        "this build is {} — it is the newest",
                        &[version::VERSION.to_string()]
                    )
                );
            }
            Ok(())
        }
        update::Outcome::Same => {
            settings.update_checked_at = now.to_rfc3339();
            db::save_settings(&conn, &settings)?;
            println!(
                "{}",
                i18n::fill(
                    lang,
                    "no news: {} is the newest (the answer is not modified)",
                    &[version::VERSION.to_string()]
                )
            );
            Ok(())
        }
        update::Outcome::Quiet(reason) => {
            bail!(
                "{}",
                i18n::fill(lang, "the check did not answer: {}", &[reason])
            )
        }
    }
}
