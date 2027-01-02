//! Read one file for the report, and keep the reason when that is impossible.

use super::collect_usage_file_facts;
use crate::codebase::analysis_session::{parsing::unread::failure, AnalysisSession};
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::ts_source::facts::react_analysis::usages::UsageFileFacts;
use crate::codebase::ts_source::SourceStore;
use crate::codebase::ts_symbols::{extract_symbols_from_program, FileSymbols};
use crate::imports::relative_string;
use no_mistakes_ts_facts::unread::{IncompleteFile, Unread};
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::react_traits::report::types::{ComponentFacts, UsagesTarget};
type Parsed = (
    Arc<UsageFileFacts>,
    Arc<FileSymbols>,
    Arc<Vec<ComponentFacts>>,
);

/// The render sites and export names of a file, or why they are unknown.
pub(super) type Read = Result<Parsed, Unread>;

/// The files read for one report. The failures become its `incompleteFiles`.
pub(super) type Reads = dashmap::DashMap<PathBuf, Read>;

pub(super) fn read_file(
    file: &Path,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
) -> Read {
    read_with_target(file, sources, session, None)
}

pub(super) fn read_with_target(
    file: &Path,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
    root: Option<&Path>,
) -> Read {
    let source = SourceStore::read_prepared_or_open(sources, file)
        .map_err(|error| Unread::source(format!("failed to read {}: {error}", file.display())))?;
    session.read_program(file, &source, |program, text| {
        collect(file, text, program, root)
    })
}

/// The same answer for a file that failed in the facts of a batched request.
pub(super) fn failed(facts: &CheckFileFacts) -> Read {
    let failure = failure(
        facts.parse_error.as_deref(),
        facts.ts.operational_error.as_deref(),
    );
    Err(failure.unwrap_or_else(|| Unread::syntax("")))
}

fn collect(file: &Path, source: &str, program: &Program<'_>, root: Option<&Path>) -> Parsed {
    let facts = collect_usage_file_facts(file, source, program, None);
    let mut symbols = extract_symbols_from_program(program, source);
    symbols.imports.extend_from_slice(&facts.forwards);
    (
        Arc::new(facts),
        Arc::new(symbols),
        root.map(|root| {
            crate::react_traits::analyze::file::analyze_program(file, root, source, program, None)
        })
        .unwrap_or_default(),
    )
}

/// The export names of a file that could be read.
pub(super) fn symbols(read: &Read) -> Option<Arc<FileSymbols>> {
    read.as_ref()
        .ok()
        .map(|(_, symbols, _)| Arc::clone(symbols))
}

pub(super) fn report_gaps(
    root: &Path,
    reads: &Reads,
    linker: &super::link::Linker<'_>,
) -> Vec<IncompleteFile> {
    // Release all read guards before following a barrel. The linker may populate reads.
    let pending: Vec<_> = reads
        .iter()
        .filter_map(|read| {
            let facts = &read.value().as_ref().ok()?.0;
            (!facts.loader_gaps.is_empty()).then(|| (read.key().clone(), Arc::clone(facts)))
        })
        .collect();
    let mut files = Vec::new();
    for (path, facts) in pending {
        for gap in &facts.loader_gaps {
            if super::gaps::relevant(gap, &path, linker) {
                let what = if gap.fallback {
                    "fallback component"
                } else {
                    "component"
                };
                files.push(IncompleteFile {
                    file: relative_string(root, &path),
                    reason: "missing-facts".into(),
                    message: format!(
                        "Cannot determine which {what} {} loads at line {}",
                        gap.wrapper, gap.line
                    ),
                });
            }
        }
    }
    files.extend(incomplete_files(root, reads));
    files.sort();
    files
}

pub(super) fn incomplete_files(root: &Path, reads: &Reads) -> Vec<IncompleteFile> {
    reads
        .iter()
        .filter_map(|read| {
            Some(
                read.value()
                    .as_ref()
                    .err()?
                    .at(relative_string(root, read.key())),
            )
        })
        .collect()
}

pub(super) fn target(
    file: String,
    symbol: Option<String>,
    selection: Option<&super::selection::Selection>,
    components: &[ComponentFacts],
    incomplete: &mut Vec<IncompleteFile>,
) -> UsagesTarget {
    let component = match selection.and_then(|selected| selected.name.as_deref()) {
        Some(name) => components.iter().find(|c| c.name == name),
        None => match components {
            [only] => Some(only),
            _ => None,
        },
    };
    if selection.is_some_and(|s| s.missing) {
        incomplete.push(IncompleteFile {
            file: file.clone(),
            reason: "missing-facts".into(),
            message: format!(
                "Cannot resolve the declaring file for {}. Check the re-export path and name.",
                symbol.as_deref().unwrap_or_default()
            ),
        });
        incomplete.sort();
    }
    if let Some(gaps) = component.and_then(|c| c.inherited_from_children.as_ref()) {
        incomplete.extend(gaps.incomplete_files.iter().cloned());
        incomplete.sort();
        incomplete.dedup();
    }
    UsagesTarget {
        file,
        symbol,
        fetches: component.map(|c| c.fetches.clone()),
    }
}
