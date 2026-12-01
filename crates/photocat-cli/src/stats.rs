//! `photocat stats` — the index at a glance. `stats --tables` is the hidden split of the file.

use photocat_data::db;
use photocat_core::flags::{flag_str, has_flag};
use anyhow::Result;
use std::path::PathBuf;

use super::language;

pub fn run(args: &[String]) -> Result<()> {
    let db_path = db::resolve_db(flag_str(args, "--db").map(PathBuf::from).as_deref())?;
    let lang = language(args)?;
    // Hidden on purpose: the split is a measurement, not a command the owner runs every day.
    if has_flag(args, "--tables") {
        return db::print_tables(lang, &db_path);
    }
    db::print_stats(lang, &db_path)
}
