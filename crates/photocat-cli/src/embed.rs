//! `photocat embed` — CLIP vectors and the tag weights.

use photocat_data::db::{self, Progress};
use photocat_ml::embed;
use photocat_core::flags::{flag_num, flag_str};
use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;

use super::{language, report};

pub fn run(args: &[String]) -> Result<()> {
    let db_path = db::resolve_db(flag_str(args, "--db").map(PathBuf::from).as_deref())?;
    let lang = language(args)?;
    // The threads come from the settings, the same number the other passes start with; the budget
    // in the pass lowers it to what the machine allows (M30.2).
    let settings = {
        let conn = db::open(&db_path)?;
        db::load_settings(&conn)
    };
    let jobs = flag_num(args, "--jobs", settings.index_jobs as u64);
    let batch = flag_num(args, "--batch", 8);
    if args.iter().any(|a| a == "--retag") {
        let stats = embed::retag(&db_path, jobs, Some(Arc::new(Progress::default())))?;
        println!("{stats}");
        return Ok(());
    }
    let progress = Arc::new(Progress::default());
    report::progress(lang, "CLIP: {}/{} files, {} errors — {}", true, progress.clone());
    let refresh = args.iter().any(|a| a == "--refresh");
    let stats = embed::embed_missing(&db_path, jobs, batch, Some(progress), refresh)?;
    println!("{stats}");
    Ok(())
}
