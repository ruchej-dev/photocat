//! `photocat doctor` — what is present: ffmpeg, tesseract, the languages, the models.

use photocat_data::db;
use photocat_core::i18n;
use photocat_core::derive;
use photocat_engine::index;
use photocat_ml::embed;
use photocat_ml::faces;
use photocat_core::flags::{flag_str, has_flag};
use photocat_core::sysinfo;
use photocat_core::tools;
use anyhow::Result;
use std::path::PathBuf;

use super::report::short_version;

pub fn run(args: &[String]) -> Result<()> {
    let db_path = db::resolve_db(flag_str(args, "--db").map(PathBuf::from).as_deref())?;
    let conn = db::open(&db_path)?;
    db::ensure_lang(&conn)?;
    let settings = db::load_settings(&conn);
    let lang = settings.lang;

    // The identity of this build first (M34.1): one number from `Cargo.toml`, the date and the
    // commit frozen by `build.rs`, and the file this system takes from a release.
    println!("{}", photocat_core::version::line());
    println!(
        "{}",
        i18n::fill(
            lang,
            "built {} · commit {} · release asset: {}",
            &[
                photocat_core::version::BUILD_DATE.to_string(),
                photocat_core::version::COMMIT.to_string(),
                build_asset(),
            ]
        )
    );

    let facts = sysinfo::MachineFacts::read();
    // The budget M30.2 actually hands out: 80 % of the cores, lowered again when the memory can
    // feed fewer decodes than there are cores.
    let budget = sysinfo::Budget::new(facts, Some(settings.index_jobs), None);
    println!(
        "{}",
        i18n::fill(
            lang,
            "machine: {} cores · {} RAM · {} available",
            &[
                facts.cores.to_string(),
                db::human_in(lang, facts.ram_total as i64),
                db::human_in(lang, facts.ram_available as i64),
            ]
        )
    );
    println!(
        "{}",
        i18n::fill(
            lang,
            "budget: {} · {} RAM (80 % of the cores and of the available RAM, or the settings, whichever is lower)",
            &[
                i18n::count(lang, budget.threads(), "thread"),
                db::human_in(lang, budget.mem_limit() as i64),
            ]
        )
    );

    mediums(&conn, &settings, &budget, has_flag(args, "--probe"), lang);

    programs(lang, &settings);

    match derive::tesseract_langs(&settings.tools) {
        Some(langs) => {
            let want: Vec<&str> = settings
                .ocr_lang
                .split('+')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let missing: Vec<&str> = want
                .iter()
                .copied()
                .filter(|l| !langs.iter().any(|x| x.eq_ignore_ascii_case(l)))
                .collect();
            if missing.is_empty() {
                println!(
                    "{}",
                    i18n::fill(
                        lang,
                        "OCR languages: {} — present",
                        std::slice::from_ref(&settings.ocr_lang)
                    )
                );
            } else {
                println!(
                    "{}",
                    i18n::fill(
                        lang,
                        "OCR languages: {} — missing {}; install the tesseract language packs for them",
                        &[settings.ocr_lang.clone(), missing.join(", ")]
                    )
                );
            }
            println!(
                "{}",
                i18n::fill(lang, "  available: {}", &[langs.join(", ")])
            );
        }
        None => println!(
            "{}",
            i18n::t(lang, "OCR languages: cannot check — tesseract not found")
        ),
    }

    let entry = embed::active_entry(&settings);
    println!(
        "{}",
        i18n::fill(
            lang,
            "CLIP model: {} · {} · {}",
            &[
                i18n::t(lang, entry.title).to_string(),
                db::human_in(lang, entry.bytes() as i64),
                if embed::model_present(&settings) {
                    i18n::t(lang, "in place").to_string()
                } else {
                    i18n::t(lang, "not downloaded — semantic search and tags are unavailable")
                        .to_string()
                },
            ]
        )
    );
    println!(
        "{}",
        i18n::fill(
            lang,
            "face model: {} · {} · {}",
            &[
                faces::MODEL_ID.to_string(),
                db::human_in(lang, faces::model_bytes(&settings)),
                if faces::model_present(&settings) {
                    i18n::t(lang, "in place").to_string()
                } else {
                    i18n::t(lang, "not downloaded — “Settings” or faces download --yes")
                        .to_string()
                },
            ]
        )
    );
    let (face_faces, face_photos, face_clusters) = db::face_summary(&conn)?;
    let (face_images, face_todo) = db::face_scan_plan(&conn)?;
    println!(
        "{}",
        i18n::fill(
            lang,
            "people: {} on {} photos, {} groups, {} of {} still without faces",
            &[
                face_faces.to_string(),
                face_photos.to_string(),
                face_clusters.to_string(),
                face_todo.to_string(),
                face_images.to_string(),
            ]
        )
    );
    // The window's own report (M37.4): a software rasterizer is the one fact that explains a video
    // which decodes fast and still stutters.
    if !settings.ui_renderer.is_empty() {
        println!(
            "{}",
            i18n::fill(
                lang,
                "window: {} (as the window last opened)",
                std::slice::from_ref(&settings.ui_renderer)
            )
        );
    }
    let (ocr_files, ocr_chars) = db::ocr_summary(&conn)?;
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))?;
    let size = std::fs::metadata(&db_path).map(|m| m.len() as i64).unwrap_or(0);
    println!(
        "{}",
        i18n::fill(
            lang,
            "DB: {} · {} · {} files, {} with text ({} characters)",
            &[
                db_path.display().to_string(),
                db::human_in(lang, size),
                total.to_string(),
                ocr_files.to_string(),
                ocr_chars.to_string(),
            ]
        )
    );
    Ok(())
}

/// The medium of each folder, as the last pass measured it (M32.3, ADR 0062): the number the readers
/// follow. `doctor` prints what is stored instead of reading 16 MiB of every folder — unless
/// `--probe` asks for a measurement now (M40.1: the number a slow run has to be judged by is the
/// scattered one, and only a fresh read knows it).
fn mediums(
    conn: &rusqlite::Connection,
    settings: &db::Settings,
    budget: &sysinfo::Budget,
    probe_now: bool,
    lang: i18n::Lang,
) {
    for root in &settings.roots {
        if probe_now {
            let dir = PathBuf::from(root);
            let stream = photocat_core::media::probe(&dir);
            let scattered = photocat_core::media::probe_random(&dir);
            println!(
                "{}",
                i18n::fill(
                    lang,
                    "{}: now {}",
                    &[
                        root.clone(),
                        index::probe_sentence(lang, stream.as_ref(), scattered.as_ref()),
                    ]
                )
            );
            continue;
        }
        if let Some(reading) = db::media_reading(conn, root) {
            let readers = photocat_core::media::Medium::of(reading.bps()).readers(budget.threads());
            println!(
                "{}",
                i18n::fill(
                    lang,
                    "{}: {}",
                    &[
                        root.clone(),
                        index::media_sentence(lang, &reading, readers),
                    ]
                )
            );
        }
    }
}

/// The file a release of this build takes, as the update check names it (M34.2): the same list the
/// window uses, so a script reads one answer everywhere.
fn build_asset() -> String {
    photocat_core::update::Build::this()
        .preferred_suffixes()
        .first()
        .map(|s| s.to_string())
        .unwrap_or_else(|| "—".to_string())
}

/// The external programs and what each one does for the archive, one block per program: a state
/// line, where it was found, and why it matters (M26.2/M26.3). Its own function so `run` stays
/// inside the 200-line budget (M27.1).
fn programs(lang: i18n::Lang, settings: &db::Settings) {
    println!(
        "{}",
        i18n::t(
            lang,
            "external programs (empty in the settings — looked up in PATH; without a program only its own work is off):"
        )
    );
    for tool in tools::ALL {
        let state = match settings.tools.version(tool) {
            Ok(v) => short_version(&v),
            Err(e) => i18n::fill(
                lang,
                "does not work: {}",
                &[format!("{e:#}")],
            ),
        };
        let found = match settings.tools.locate(tool) {
            Some(p) => format!(
                "{} ({})",
                p.display(),
                settings.tools.source(tool, lang)
            ),
            None => i18n::fill(
                lang,
                "not found: {} ({})",
                &[
                    settings.tools.program(tool).to_string(),
                    settings.tools.source(tool, lang).to_string(),
                ],
            ),
        };
        println!("  {:<10} {}", tool.name(), state);
        println!("  {:<10} {}", "", found);
        println!(
            "  {:<10} {}",
            "",
            i18n::fill(
                lang,
                "why: {}; without it: {}",
                &[
                    tool.purpose(lang).to_string(),
                    tool.without(lang).to_string(),
                ]
            )
        );
    }

}
