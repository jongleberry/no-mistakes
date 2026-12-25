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

type Parsed = (Arc<UsageFileFacts>, Arc<FileSymbols>);

/// The render sites and export names of a file, or why they are unknown.
pub(super) type Read = Result<Parsed, Unread>;

/// The files read for one report. The failures become its `incompleteFiles`.
pub(super) type Reads = dashmap::DashMap<PathBuf, Read>;

pub(super) fn read_file(
    file: &Path,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
) -> Read {
    let source = SourceStore::read_prepared_or_open(sources, file)
        .map_err(|error| Unread::source(format!("failed to read {}: {error}", file.display())))?;
    session.read_program(file, &source, |program, text| collect(file, text, program))
}

/// The same answer for a file that failed in the facts of a batched request.
pub(super) fn reread_file(
    root: &Path,
    path: &Path,
    facts: &CheckFileFacts,
    session: &AnalysisSession,
) -> Read {
    let failure = failure(
        facts.parse_error.as_deref(),
        facts.ts.operational_error.as_deref(),
    )
    .unwrap_or_else(|| Unread::syntax(""));
    session.reread_program(root, path, &failure, |program, text| {
        collect(path, text, program)
    })
}

fn collect(file: &Path, source: &str, program: &Program<'_>) -> Parsed {
    (
        Arc::new(collect_usage_file_facts(file, source, program)),
        Arc::new(extract_symbols_from_program(program, source)),
    )
}

/// The export names of a file that could be read.
pub(super) fn symbols(read: &Read) -> Option<Arc<FileSymbols>> {
    read.as_ref().ok().map(|(_, symbols)| Arc::clone(symbols))
}

pub(super) fn incomplete_files(root: &Path, reads: &Reads) -> Vec<IncompleteFile> {
    let mut files: Vec<_> = reads
        .iter()
        .filter_map(|read| {
            let unread = read.value().as_ref().err()?;
            Some(unread.at(relative_string(root, read.key())))
        })
        .collect();
    files.sort();
    files
}
