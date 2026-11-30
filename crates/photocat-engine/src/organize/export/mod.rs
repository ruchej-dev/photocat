//! The album export: the tree, the numbering, the idempotent repeat and its report (M20).
//! Split by step (M27.8): `plan.rs` builds the tree, `names.rs` names the copies, `apply.rs`
//! copies them with a cache, `cache.rs` holds that cache and `cli.rs` is the `export` command.

mod apply;
mod cache;
mod cli;
mod names;
mod plan;

pub use apply::{apply_export, ExportDir, ExportItem, ExportPlan, ExportReport};
pub use cli::export_cli;
pub use plan::{
    check_out_dir, export_albums, plan_album, validate_export_template, ExportAlbum, ExportOptions,
};

#[cfg(test)]
pub(super) use apply::apply_export_in;
#[cfg(test)]
pub(super) use names::{export_name, number_width};

/// The file name template of an export: the position in the album and the original name.
pub const EXPORT_TEMPLATE: &str = "{n}_{orig}";

/// The export placeholders. `{n}` is the position in the album, `{hash8}` the first 8 sha256 signs.
pub const EXPORT_PLACEHOLDERS: [&str; 8] = [
    "{n}", "{date}", "{time}", "{camera}", "{tag}", "{orig}", "{ext}", "{hash8}",
];

/// The length limit of one path component and of the whole path on disk (a margin up to 260 on Windows).
pub const MAX_NAME: usize = 120;
pub const MAX_PATH: usize = 240;
