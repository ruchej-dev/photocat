//! `photocat index` — one folder into the cache.

use photocat_data::db::{self, Progress};
use photocat_core::i18n;
use photocat_core::flags::{flag_num, flag_str, has_flag};
use photocat_engine::index;
use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;

use super::report;

pub fn run(args: &[String]) -> Result<()> {
    let db_path = db::resolve_db(flag_str(args, "--db").map(PathBuf::from).as_deref())?;
    let settings = {
        let conn = db::open(&db_path)?;
        db::ensure_lang(&conn)?;
        db::load_settings(&conn)
    };
    let lang = settings.lang;
    let root = match args.get(1) {
        Some(p) if !p.starts_with('-') => PathBuf::from(p),
        _ => {
            eprintln!(
                "{}",
                i18n::t(lang, "a folder is needed: photocat index <folder>")
            );
            std::process::exit(2);
        }
    };
    let jobs = flag_num(args, "--jobs", settings.index_jobs as u64);
    // M40.1: the two measurement hooks of a slow machine — the readers the medium would not give
    // and the block that says where the time went. Both are opt-in; the ordinary pass is unchanged.
    let readers = flag_num(args, "--readers", 0);
    let options = index::Options {
        readers: (readers > 0).then_some(readers),
        diagnose: has_flag(args, "--diag"),
    };
    // A switched-off folder is skipped (M26.1): no new rows are written, and switching it
    // back on needs no pass because the rows are still in the index.
    let full = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    if settings.root_off(&full.to_string_lossy()) {
        println!(
            "{}",
            i18n::fill(
                lang,
                "{} is switched off: its files are hidden and indexing skipped it — switch it on in the folder list",
                &[root.display().to_string()]
            )
        );
        return Ok(());
    }
    let progress = Arc::new(Progress::default());
    report::progress(lang, "indexing: {}/{} files, {} errors", false, progress.clone());
    let mut stats = index::run_opts(
        &root,
        jobs,
        &db_path,
        settings.preview_profile(),
        &settings.tools,
        settings.lang,
        Some(progress),
        options,
    )?;
    stats.lang = lang;
    println!("{stats}");
    Ok(())
}
