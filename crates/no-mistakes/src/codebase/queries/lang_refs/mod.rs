mod dead_rows;
mod kind;
mod lines;
mod load;
mod native;
mod signature_impact;
mod symbols;
mod unread_uses;
mod view;
mod view_meta;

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
    let mut unread = unread_uses::UnreadUses::new(view);
    let mut site_lines: std::collections::BTreeMap<std::path::PathBuf, Option<u32>> =
        std::collections::BTreeMap::new();
    let mut queue = std::collections::VecDeque::from([(
        view.abs_file.clone(),
        export_name.to_string(),
        0usize,
    )]);
    let mut visited =
        std::collections::BTreeSet::from([(view.abs_file.clone(), export_name.to_string())]);
    while let Some((current_file, current_name, depth)) = queue.pop_front() {
        let users = if depth == 0 {
            view.reference_files(&current_name)
        } else {
            view.reference_files_from(&current_file, &current_name)
        };
        unread.add(&current_file, &current_name, &users);
        for path in users
            .into_iter()
            .filter(|p| p != &view.abs_file)
            .chain(std::iter::once(current_file.clone()))
        {
            if view.frontend() == kind::Frontend::Rust {
                for (alias, _) in
                    view_meta::rust_re_exports_of(&view.facts, &path, &current_file, &current_name)
                {
                    if visited.insert((path.clone(), alias.clone())) {
                        queue.push_back((path.clone(), alias, depth + 1));
                    }
                }
            }
            if path == current_file {
                continue;
            }
            let found_line =
                view_meta::capture_line(&view.facts, &path, &current_file, &current_name).or_else(
                    || {
                        if view.frontend() == kind::Frontend::Rust {
                            lines::first_name_line(&view.sources, &path, &current_name)
                        } else {
                            Some(lines::reference_line(&view.sources, &path, &current_name))
                        }
                    },
                );
            site_lines
                .entry(path.clone())
                .and_modify(|prev| {
                    *prev = match (*prev, found_line) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (Some(a), None) => Some(a),
                        (None, Some(b)) => Some(b),
                        (None, None) => None,
                    };
                })
                .or_insert(found_line);
        }
    }
    let mut sites: Vec<CallSiteRow> = site_lines
        .into_iter()
        .map(|(path, line)| CallSiteRow {
            file: crate::codebase::queries::shared::rel_str(&path, &view.root),
            line: line.unwrap_or(1),
        })
        .collect();
    sites.sort_by(|left, right| (&left.file, left.line).cmp(&(&right.file, right.line)));
    Ok(CallSiteRows {
        file: view.rel_file.clone(),
        sites,
        diagnostics: unread.diagnostics(),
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
