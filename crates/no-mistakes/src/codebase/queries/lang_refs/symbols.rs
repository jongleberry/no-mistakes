use super::load::{self, Corpus, PreparedLangContext};
use super::signature_impact;
use super::{ensure_list_mode, requests_language_file};
use crate::cli::Format;
use crate::codebase::queries::shared::resolve_targets;
use crate::codebase::symbols::{ExportKindArg, Include, SymbolsArgs, SymbolsMode};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::resolve;
use anyhow::{bail, Result};
use is_terminal::IsTerminal;
use serde::Serialize;
use std::io::{self, Write};

mod text;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod coverage_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod text_tests;

pub(crate) fn run_symbols(args: SymbolsArgs) -> Result<()> {
    let _diagnostics = crate::diagnostics::LegacyDiagnosticsGuard::new(args.timings, false);
    let mut timings = crate::codebase::timing::PhaseTimings::start();
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    write_symbols(&args, format, &mut out)?;
    timings.mark("output");
    if args.timings {
        timings.print_stderr();
    }
    Ok(())
}

pub(super) fn write_symbols(args: &SymbolsArgs, format: Format, w: &mut dyn Write) -> Result<()> {
    write_symbols_with_prepared(args, None, format, w)
}

pub(super) fn write_symbols_with_prepared(
    args: &SymbolsArgs,
    prepared: Option<PreparedLangContext<'_>>,
    format: Format,
    w: &mut dyn Write,
) -> Result<()> {
    if !requests_language_file(&args.files) {
        bail!("symbols language writer requires a language file");
    }
    if args.mode == SymbolsMode::SignatureImpact {
        return signature_impact::write_signature_impact(args, prepared, format, w);
    }
    ensure_list_mode(args)?;
    let report = collect_with_prepared(args, prepared)?;
    match format {
        Format::Json => {
            serde_json::to_writer(&mut *w, &report)?;
            writeln!(w)?;
        }
        Format::Yml => serde_yaml::to_writer(w, &report)?,
        Format::Paths => text::write_paths(&report, w)?,
        Format::Md => text::write_md(&report, w)?,
        Format::Human => text::write_human(&report, w)?,
    }
    Ok(())
}

#[cfg(test)]
fn collect(args: &SymbolsArgs) -> Result<Output> {
    collect_with_prepared(args, None)
}

fn collect_with_prepared(
    args: &SymbolsArgs,
    prepared: Option<PreparedLangContext<'_>>,
) -> Result<Output> {
    let want_exports = matches!(args.include, Include::Exports | Include::Both);
    let want_imports = matches!(args.include, Include::Imports | Include::Both);
    let (corpus, abs_files) = match prepared {
        Some(ctx) => {
            let corpus = Corpus::from_prepared(ctx);
            let root = corpus.root.clone();
            let abs: Vec<_> = args
                .files
                .iter()
                .map(|f| normalize_path(&resolve(&root, f)))
                .collect();
            (corpus, abs)
        }
        None => {
            let targets = resolve_targets(&args.files, args.root.as_deref(), None)?;
            let corpus = load::open_corpus(&targets[0], args.config.as_deref())?;
            (corpus, targets.into_iter().map(|t| t.abs_file).collect())
        }
    };
    let mut files = Vec::with_capacity(abs_files.len());
    for abs in &abs_files {
        let Some(kind) = load::frontend(abs) else {
            bail!("pass only language files, or only TypeScript files, to symbols");
        };
        let view = load::prepare_file_in_corpus(&corpus, abs, kind)?;
        files.push(file_output(&view, want_exports, want_imports, &args.kinds));
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(Output {
        roots: args.files.iter().map(|f| f.display().to_string()).collect(),
        files,
    })
}

fn file_output(
    view: &super::view::View,
    want_exports: bool,
    want_imports: bool,
    kinds: &[ExportKindArg],
) -> FileOutput {
    let mut exports = Vec::new();
    if want_exports {
        let mut names = view.declarations.clone();
        names.sort();
        names.dedup();
        for name in names {
            let kind = view.declaration_kind(&name);
            if !kinds.is_empty() && !kinds.iter().any(|wanted| wanted.matches_lang_kind(kind)) {
                continue;
            }
            let Some(line) = view.declaration_line(&name) else {
                continue;
            };
            exports.push(Named { name, kind, line });
        }
    }
    let mut imports = Vec::new();
    if want_imports {
        let mut specifiers = view.imports.clone();
        specifiers.sort();
        specifiers.dedup();
        for specifier in specifiers {
            let Some(line) = view.import_line(&specifier) else {
                continue;
            };
            imports.push(ImportRow {
                source: specifier.clone(),
                imported: specifier.clone(),
                local: specifier,
                line,
                type_only: false,
            });
        }
    }
    FileOutput {
        path: view.rel_file.clone(),
        exports,
        imports,
    }
}

fn resolve_format(json: bool, format: Option<Format>, stdout_is_terminal: bool) -> Format {
    if json {
        Format::Json
    } else if let Some(format) = format {
        format
    } else if stdout_is_terminal {
        Format::Human
    } else {
        Format::Json
    }
}

#[derive(Serialize)]
struct Output {
    roots: Vec<String>,
    files: Vec<FileOutput>,
}

#[derive(Serialize)]
struct FileOutput {
    path: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    exports: Vec<Named>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    imports: Vec<ImportRow>,
}

#[derive(Serialize)]
struct Named {
    name: String,
    kind: &'static str,
    line: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportRow {
    source: String,
    imported: String,
    local: String,
    line: u32,
    type_only: bool,
}
