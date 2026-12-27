use anyhow::{Context, Result};
use no_mistakes::cli::{resolve_root, Format};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The absolute root and the output format a query command runs with.
pub(crate) fn query_inputs(root: &Path, format: Format, json: bool) -> Result<(PathBuf, Format)> {
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let format = if json { Format::Json } else { format };
    Ok((resolve_root(root, &cwd), format))
}

pub(crate) fn print_query_report<T: Serialize>(
    report: &T,
    diagnostics: Option<&no_mistakes::codebase::queries::QueryDiagnostics>,
    paths: impl IntoIterator<Item = String>,
    format: Format,
    human: impl FnOnce(&T),
    markdown: impl FnOnce(&T),
) {
    if let Some(diagnostics) = diagnostics {
        diagnostics.warn_source_skips();
    }
    match format {
        Format::Json => println!("{}", no_mistakes::cli::json_string(report)),
        Format::Yml => println!("{}", no_mistakes::cli::yaml_string(report)),
        Format::Md => markdown(report),
        Format::Paths => {
            for path in paths {
                println!("{path}");
            }
        }
        Format::Human => human(report),
    }
}
