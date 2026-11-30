//! The `export` command: a plan by default, the file copies with `--apply`.

use photocat_data::db::{self, Progress};
use photocat_core::flags::{flag_str, has_flag};
use photocat_core::i18n::{self, Lang};
use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;

use super::apply::apply_export;
use super::plan::{check_out_dir, export_albums, plan_album, validate_export_template, ExportOptions};
use super::EXPORT_TEMPLATE;

/// CLI: `photocat export --album N --out DIR [--name TEMPLATE] [--apply]`.
/// Without `--apply` — the plan tree only; nothing is created on disk.
pub fn export_cli(args: &[String]) -> Result<()> {
    let db_path = db::resolve_db(flag_str(args, "--db").map(PathBuf::from).as_deref())?;
    let conn = db::open(&db_path)?;
    db::ensure_lang(&conn)?;
    let settings = db::load_settings(&conn);
    let lang = settings.lang;
    let album = match flag_str(args, "--album").and_then(|v| v.parse::<i64>().ok()) {
        Some(id) if id > 0 => id,
        _ => {
            eprintln!(
                "{}",
                i18n::t(
                    lang,
                    "an album number is needed: export --album N --out DIR [--name TEMPLATE] [--apply]"
                )
            );
            std::process::exit(2);
        }
    };
    let out = match flag_str(args, "--out") {
        Some(o) => PathBuf::from(o),
        None => {
            eprintln!(
                "{}",
                i18n::t(
                    lang,
                    "a destination folder is needed: export --album N --out DIR [--apply]"
                )
            );
            std::process::exit(2);
        }
    };
    let name = flag_str(args, "--name").unwrap_or_else(|| EXPORT_TEMPLATE.to_string());
    if let Err(e) = validate_export_template(&name) {
        eprintln!("{e}");
        std::process::exit(2);
    }
    if let Err(e) = check_out_dir(&out, &settings.roots) {
        eprintln!("{e}");
        std::process::exit(2);
    }
    let data = match db::album_export_data(&conn, album) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let tags = if name.contains("{tag}") {
        db::load_visible_tags(&conn)?
    } else {
        HashMap::new()
    };
    let mut opts = ExportOptions::new(&out);
    opts.name = name;
    opts.tags = tags;
    opts.tag_show = settings.tag_show;
    opts.tag_margin = settings.tag_margin;
    let plan = match plan_album(&export_albums(data), &opts) {
        Ok(plan) => plan,
        Err(e) => {
            eprintln!("{e:#}");
            std::process::exit(2);
        }
    };
    let root_name = plan.root.display().to_string();
    println!(
        "{}",
        i18n::fill(
            lang,
            "album export: {} → {}",
            &[root_name, plan.out.join(&plan.root).display().to_string()]
        )
    );
    println!("{}", plan.summary(lang));
    print!("{}", plan.outline(usize::MAX));
    if !has_flag(args, "--apply") {
        println!(
            "\n{}",
            i18n::t(
                lang,
                "this is a plan (dry-run). Add --apply to copy the files (not links)."
            )
        );
        return Ok(());
    }
    let progress = std::sync::Arc::new(Progress::default());
    let show = progress.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        loop {
            let (d, t, e) = (show.done(), show.total(), show.errors());
            if t > 0 {
                let line = i18n::fill(
                    lang,
                    "export: {}/{} files, {} errors",
                    &[d.to_string(), t.to_string(), e.to_string()],
                );
                eprint!("\r{line}");
            } else {
                eprint!("\r{}", show.msg());
            }
            if show.finished() {
                eprintln!();
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
    let db_path = db::resolve_db(None)?;
    let mut report = apply_export(&plan, Lang::default(), Some(&progress), Some(&db_path));
    report.lang = lang;
    println!("{report}");
    for line in &report.errors {
        println!("  {line}");
    }
    if report.failed > 0 {
        std::process::exit(1);
    }
    Ok(())
}
