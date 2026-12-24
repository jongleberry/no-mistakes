mod kind;
mod lines;
mod load;
mod native;
mod signature_impact;
mod symbols;
mod view;
mod view_meta;

use crate::cli::Format;
use crate::codebase::symbols::{SymbolsArgs, SymbolsMode};
use anyhow::{bail, Result};
use std::path::Path;

pub use load::PreparedLangContext;
pub(crate) use symbols::run_symbols;

pub(crate) struct DeadExportRow {
    pub name: String,
    pub referenced: bool,
    pub importer_count: usize,
    /// No use is known, but one cannot be ruled out.
    pub uncertain: bool,
}

pub(crate) struct DeadExportRows {
    pub file: String,
    pub rows: Vec<DeadExportRow>,
    pub diagnostics: crate::codebase::queries::diagnostics::QueryDiagnostics,
}

pub(crate) struct CallSiteRow {
    pub file: String,
    pub line: u32,
}

pub(crate) struct CallSiteRows {
    pub file: String,
    pub sites: Vec<CallSiteRow>,
    pub diagnostics: crate::codebase::queries::diagnostics::QueryDiagnostics,
}

pub fn is_language_file(path: &Path) -> bool {
    load::frontend(path).is_some()
}

pub fn language_label(path: &Path) -> Option<&'static str> {
    load::frontend(path).map(kind::Frontend::label)
}

pub fn requests_language_file(files: &[impl AsRef<Path>]) -> bool {
    files.iter().any(|file| is_language_file(file.as_ref()))
}

pub(crate) fn language_dead_rows(
    file: &Path,
    names: &[String],
    root: Option<&Path>,
    config: Option<&Path>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file(file, root, config)? else {
        return Ok(None);
    };
    Ok(Some(build_dead_rows(&view, names)))
}

pub(crate) fn language_dead_rows_with_prepared(
    file: &Path,
    names: &[String],
    prepared: PreparedLangContext<'_>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file_with_prepared(file, prepared)? else {
        return Ok(None);
    };
    Ok(Some(build_dead_rows(&view, names)))
}

fn build_dead_rows(view: &view::View, names: &[String]) -> DeadExportRows {
    let mut wanted = if names.is_empty() {
        view.declarations.clone()
    } else {
        names.to_vec()
    };
    wanted.sort();
    wanted.dedup();
    let rows: Vec<_> = wanted
        .into_iter()
        .map(|name| {
            let importer_count = view.reference_files(&name).len();
            DeadExportRow {
                referenced: importer_count > 0,
                importer_count,
                uncertain: importer_count == 0 && view.possibly_used(&name),
                name,
            }
        })
        .collect();
    let diagnostics = view.gaps(rows.iter().any(|row| row.uncertain));
    DeadExportRows {
        file: view.rel_file.clone(),
        rows,
        diagnostics,
    }
}

pub(crate) fn language_call_rows(
    file: &Path,
    export_name: &str,
    root: Option<&Path>,
    config: Option<&Path>,
) -> Result<Option<CallSiteRows>> {
    let Some(view) = load::prepare_file(file, root, config)? else {
        return Ok(None);
    };
    build_call_rows(&view, export_name).map(Some)
}

pub(crate) fn language_call_rows_with_prepared(
    file: &Path,
    export_name: &str,
    prepared: PreparedLangContext<'_>,
) -> Result<Option<CallSiteRows>> {
    let Some(view) = load::prepare_file_with_prepared(file, prepared)? else {
        return Ok(None);
    };
    build_call_rows(&view, export_name).map(Some)
}

fn build_call_rows(view: &view::View, export_name: &str) -> Result<CallSiteRows> {
    if !view.declarations.iter().any(|name| name == export_name) {
        bail!("`{export_name}` is not a declaration of {}", view.rel_file);
    }
    let mut sites: Vec<CallSiteRow> = view
        .reference_files(export_name)
        .into_iter()
        .map(|path| CallSiteRow {
            file: crate::codebase::queries::shared::rel_str(&path, &view.root),
            line: view_meta::capture_line(&view.facts, &path, export_name)
                .unwrap_or_else(|| lines::reference_line(&view.sources, &path, export_name)),
        })
        .collect();
    sites.sort_by(|left, right| (&left.file, left.line).cmp(&(&right.file, right.line)));
    Ok(CallSiteRows {
        file: view.rel_file.clone(),
        diagnostics: view.gaps(sites.is_empty() && view.possibly_used(export_name)),
        sites,
    })
}

pub(crate) fn symbols_json(args: &SymbolsArgs) -> Result<Option<String>> {
    symbols_json_inner(args, None)
}

pub fn symbols_json_with_prepared(
    args: &SymbolsArgs,
    prepared: PreparedLangContext<'_>,
) -> Result<Option<String>> {
    symbols_json_inner(args, Some(prepared))
}

fn symbols_json_inner(
    args: &SymbolsArgs,
    prepared: Option<PreparedLangContext<'_>>,
) -> Result<Option<String>> {
    if !requests_language_file(&args.files) {
        return Ok(None);
    }
    let mut output = Vec::new();
    symbols::write_symbols_with_prepared(args, prepared, Format::Json, &mut output)?;
    Ok(Some(
        String::from_utf8(output).expect("language symbols JSON is UTF-8"),
    ))
}

pub(crate) fn ensure_list_mode(args: &SymbolsArgs) -> Result<()> {
    if args.mode == SymbolsMode::SignatureImpact {
        bail!("signature-impact requires a supported language or TypeScript file");
    }
    if args.files.iter().any(|file| load::frontend(file).is_none()) {
        bail!("pass only language files, or only TypeScript files, to symbols");
    }
    Ok(())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod branch_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod fixture_lines_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod lines_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod native_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod non_ts_symbols_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod reference_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod unread_tests;
