//! The queries that read a list of named TS/JS files share their path
//! normalization and their reporting of files that could not be read.

use super::diagnostics::Reason;
use super::render::{render, render_compact, resolve_compact_format, resolve_format, Report};
use crate::cli::{CompactJsonFormat, Format};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::import_usages::paths::normalize_input_path;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::{ensure, Result};
use is_terminal::IsTerminal;
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The validated root and files of one request.
pub(super) fn named_files(
    files: &[PathBuf],
    root: Option<&Path>,
    cwd: &Path,
) -> Result<(PathBuf, Vec<PathBuf>)> {
    ensure!(!files.is_empty(), "files must contain at least one path");
    ensure!(
        files.iter().all(|file| !file.as_os_str().is_empty()),
        "files must not contain an empty path"
    );
    // Absolute, so that rows stay root-relative under `--root .` too.
    let root = root.unwrap_or(cwd);
    let root = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(cwd, root));
    let mut files: Vec<_> = files
        .iter()
        .map(|file| normalize_input_path(file, &root, cwd))
        .collect();
    files.sort();
    files.dedup();
    Ok((root, files))
}

/// Call `rows` with the facts of each readable file, in root-relative path
/// order, and return `(file, reason, message)` for every gap.
pub(super) fn for_each_file(
    root: &Path,
    files: &[PathBuf],
    facts: &dyn TsFactLookup,
    what: &str,
    mut rows: impl FnMut(&str, &TsFileFacts) -> bool,
) -> Vec<(String, Reason, String)> {
    let mut files: Vec<_> = files
        .iter()
        .map(|path| (relative_slash_path(root, path), path))
        .collect();
    files.sort();
    let mut incomplete = Vec::new();
    for (file, path) in files {
        if !is_indexable(path) {
            let message = "Only TS and JS source files are read".to_string();
            incomplete.push((file, Reason::UnsupportedFile, message));
            continue;
        }
        let Some(facts) = facts.get_ts_facts(path) else {
            let message = "Prepared source facts are unavailable".to_string();
            incomplete.push((file, Reason::MissingFacts, message));
            continue;
        };
        // A recovered parse still reports what it found, beside the reason.
        if let Some(error) = &facts.operational_error {
            incomplete.push((file.clone(), Reason::OperationalError, error.clone()));
        } else if let Some(error) = &facts.parse_error {
            incomplete.push((file.clone(), Reason::ParseError, error.clone()));
        }
        if !rows(&file, facts) && facts.operational_error.is_none() {
            let message = format!("{what} were not collected");
            incomplete.push((file, Reason::MissingFacts, message));
        }
    }
    incomplete
}

/// Write a finished report in the requested or terminal-appropriate format.
pub(super) fn print<R: Report + AsRef<super::QueryDiagnostics>>(
    report: &R,
    json: bool,
    format: Option<Format>,
) -> Result<ExitCode> {
    report.as_ref().warn_source_skips();
    let format = resolve_format(json, format, io::stdout().is_terminal());
    render(report, format, &mut io::stdout().lock())?;
    Ok(ExitCode::SUCCESS)
}

/// Write a finished report supporting opt-in `compact-json`.
pub(super) fn print_compact<R: Report + AsRef<super::QueryDiagnostics>>(
    report: &R,
    json: bool,
    format: Option<CompactJsonFormat>,
) -> Result<ExitCode> {
    report.as_ref().warn_source_skips();
    let format = resolve_compact_format(json, format, io::stdout().is_terminal());
    render_compact(report, format, &mut io::stdout().lock())?;
    Ok(ExitCode::SUCCESS)
}

/// The `paths` format: each file with a row, once.
pub(super) fn write_paths<'a>(
    w: &mut dyn Write,
    files: impl Iterator<Item = &'a String>,
) -> io::Result<()> {
    for path in BTreeSet::from_iter(files) {
        writeln!(w, "{path}")?;
    }
    Ok(())
}
