//! Pure helpers for the `react usages` pipeline: include parsing, target
//! splitting, symbol matching, story/test classification, and prop type lookup.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::ts_symbols::{
    extract_symbols_at_path, extract_symbols_from_program, ExportKind,
};
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::Path;

/// Which optional sections of the usages report to populate. `callsites` are
/// always included; the rest are gated so `--include` can distinguish "not
/// requested" (`None`) from "requested but empty" (`Some([])`).
pub struct UsagesInclude {
    pub stories: bool,
    pub tests: bool,
    pub prop_types: bool,
}

impl UsagesInclude {
    pub fn all() -> Self {
        Self {
            stories: true,
            tests: true,
            prop_types: true,
        }
    }

    /// Parse a comma-separated `--include` spec (`stories,tests,props`).
    /// `None` means include everything.
    pub fn parse(spec: Option<&str>) -> Result<Self> {
        let Some(spec) = spec else {
            return Ok(Self::all());
        };
        let mut include = Self {
            stories: false,
            tests: false,
            prop_types: false,
        };
        for part in spec.split(',') {
            match part.trim() {
                "" => {}
                "stories" => include.stories = true,
                "tests" => include.tests = true,
                "props" => include.prop_types = true,
                other => anyhow::bail!(
                    "unknown --include section: {other} (expected stories, tests, props)"
                ),
            }
        }
        Ok(include)
    }
}

/// Split `path#Symbol` into the path and optional symbol (empty symbol → `None`).
pub(crate) fn split_target(target: &str) -> (&str, Option<String>) {
    match target.split_once('#') {
        Some((path, sym)) if !sym.is_empty() => (path, Some(sym.to_string())),
        Some((path, _)) => (path, None),
        None => (target, None),
    }
}

pub(crate) fn callsite_symbol_matches(exported: &str, symbol: Option<&str>) -> bool {
    symbol.is_none_or(|s| exported == s)
}

/// Every export of a module but `default`, which is what `export *` passes on.
pub(crate) const STARRED: &str = "* but default";

pub(crate) fn importer_symbol_matches(exported: &str, symbol: Option<&str>) -> bool {
    // A namespace import (`import * as Ns`) brings in every export, so it counts
    // as an importer for any requested symbol.
    match exported {
        "*" => true,
        STARRED => symbol != Some("default"),
        _ => symbol.is_none_or(|s| exported == s),
    }
}

pub(crate) fn filter_importers(files: &BTreeSet<String>, pred: fn(&str) -> bool) -> Vec<String> {
    files.iter().filter(|f| pred(f)).cloned().collect()
}

/// The prop type names of the target, or why they are unknown.
pub(crate) type PropTypes = Result<Vec<String>, String>;

/// Exported `interface` / `type` names declared in the target file.
pub(crate) fn prop_type_names_with_sources(
    path: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> PropTypes {
    let source = crate::codebase::ts_source::SourceStore::read_prepared_or_open(sources, path)
        .map_err(unread)?;
    let jsx = crate::codebase::dependencies::extract::may_contain_jsx(path);
    let symbols = extract_symbols_at_path(path, &source, jsx).map_err(|_| UNPARSED.to_string())?;
    Ok(prop_type_names_from_symbols(&symbols))
}

/// The same answer from the facts that a batched request prepared.
///
/// The shared facts read `.js` without JSX, so a component there has no symbols.
/// The session then gives the parse that `symbols` uses.
pub(crate) fn prop_type_names_from_facts(
    path: &Path,
    facts: Option<&CheckFileFacts>,
    session: &AnalysisSession,
) -> PropTypes {
    let Some(facts) = facts else {
        return Err("the file is not part of this analysis".to_string());
    };
    if let Some(symbols) = &facts.symbols {
        return Ok(prop_type_names_from_symbols(symbols));
    }
    let Some(error) = &facts.ts.operational_error else {
        let source = session.read_source(path).map_err(unread)?;
        return session
            .with_legacy_symbols_program(path, &source, |program, source, _| {
                prop_type_names_from_symbols(&extract_symbols_from_program(program, source))
            })
            .map_err(|_| UNPARSED.to_string());
    };
    let read = format!("failed to read {}: ", path.display());
    Err(unread(error.strip_prefix(&read).unwrap_or(error)))
}

const UNPARSED: &str = "cannot parse the file";

fn unread(error: impl std::fmt::Display) -> String {
    format!("cannot read the file: {error}")
}

/// The `propTypes` and `propTypesError` of the report.
pub(crate) fn prop_type_fields(names: Option<PropTypes>) -> (Option<Vec<String>>, Option<String>) {
    match names {
        None => (None, None),
        Some(Ok(names)) => (Some(names), None),
        Some(Err(error)) => (Some(Vec::new()), Some(error)),
    }
}

pub(crate) fn prop_type_names_from_symbols(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
) -> Vec<String> {
    let mut names: Vec<String> = symbols
        .exports
        .iter()
        .filter(|e| matches!(e.kind, ExportKind::Interface | ExportKind::TypeAlias))
        .map(|e| e.name.clone())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// True when `path` resolves to the already-canonicalized `target`.
pub(crate) fn same_path(path: &Path, target: &Path) -> bool {
    path.canonicalize()
        .is_ok_and(|canonical| canonical == target)
}

fn basename(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

pub(crate) fn is_story(file: &str) -> bool {
    basename(file).contains(".stories.")
}

pub(crate) fn is_test(file: &str) -> bool {
    let name = basename(file);
    name.contains(".test.") || name.contains(".spec.")
}
