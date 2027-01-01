mod dead_rows;
mod jvm;
mod kind;
mod lines;
mod load;
mod native;
mod python_receivers;
mod receivers;
pub(crate) mod rust_selection;
mod signature_impact;
mod symbols;
mod unread_uses;
mod view;
mod view_meta;
mod walk;

use crate::cli::Format;
use crate::codebase::symbols::{SymbolsArgs, SymbolsMode};
use anyhow::{bail, Result};
use std::path::Path;

pub(crate) use dead_rows::{language_dead_rows, language_dead_rows_with_prepared, DeadExportRows};
pub use load::PreparedLangContext;
pub(crate) use symbols::run_symbols;

pub(crate) struct CallSiteRow {
    pub file: String,
    pub line: u32,
    pub possible: bool,
}

pub(crate) struct CallSiteRows {
    pub file: String,
    pub sites: Vec<CallSiteRow>,
    pub selection: rust_selection::Selection,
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

pub(crate) fn language_call_rows(
    file: &Path,
    export_name: &str,
    root: Option<&Path>,
    config: Option<&Path>,
) -> Result<Option<CallSiteRows>> {
    let Some(view) = reference_view(file, root, config, None)? else {
        return Ok(None);
    };
    build_call_rows(&view, export_name).map(Some)
}

pub(crate) fn language_call_rows_with_prepared(
    file: &Path,
    export_name: &str,
    prepared: PreparedLangContext<'_>,
) -> Result<Option<CallSiteRows>> {
    let Some(view) = reference_view(file, None, None, Some(prepared))? else {
        return Ok(None);
    };
    build_call_rows(&view, export_name).map(Some)
}

fn reference_view(
    file: &Path,
    root: Option<&Path>,
    config: Option<&Path>,
    prepared: Option<PreparedLangContext<'_>>,
) -> Result<Option<view::View>> {
    reference_view_with_options(file, root, config, prepared, false)
}

fn reference_view_with_options(
    file: &Path,
    root: Option<&Path>,
    config: Option<&Path>,
    prepared: Option<PreparedLangContext<'_>>,
    signature_impact: bool,
) -> Result<Option<view::View>> {
    let Some(kind) = load::frontend(file) else {
        return Ok(None);
    };
    let (corpus, abs) = if let Some(ctx) = prepared {
        let corpus = load::Corpus::from_prepared(ctx);
        let abs = super::shared::resolve_input_file_checked(file, &corpus.root)?;
        (corpus, abs)
    } else {
        let target = super::shared::resolve_target(file, root, None)?;
        (load::open_corpus(&target, config)?, target.abs_file)
    };
    if kind == kind::Frontend::Rust {
        corpus.sources.request_rust_origins();
    }
    if signature_impact
        && kind == kind::Frontend::Dotnet
        && native::configured(&corpus.config, kind)
    {
        return native::dotnet_view(&corpus, &abs, true).map(Some);
    }
    load::prepare_file_in_corpus(&corpus, &abs, kind).map(Some)
}

mod call_rows;
use call_rows::build_call_rows;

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
mod dead_rows_tests;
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
