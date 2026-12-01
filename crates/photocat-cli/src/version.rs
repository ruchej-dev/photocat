//! `photocat --version` (M34.1): the one number, the build date and the file this build takes from
//! a release. `--json` makes it scriptable: one line, no colour, no locale.

use photocat_core::flags::has_flag;
use photocat_core::{update, version};

pub fn run(args: &[String]) -> anyhow::Result<()> {
    if has_flag(args, "--json") {
        let asset = update::Build::this()
            .preferred_suffixes()
            .first()
            .copied()
            .unwrap_or("");
        println!(
            "{{\"version\":\"{}\",\"asset\":\"{}\",\"date\":\"{}\"}}",
            version::VERSION,
            asset,
            version::BUILD_DATE
        );
    } else {
        println!("{}", version::line());
    }
    Ok(())
}
