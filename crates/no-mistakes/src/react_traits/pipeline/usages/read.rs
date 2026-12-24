//! Read one file for the report, and keep the reason when that is impossible.

use super::collect_usage_file_facts;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::ts_source::facts::react_analysis::usages::UsageFileFacts;
use crate::codebase::ts_source::SourceStore;
use crate::codebase::ts_symbols::{extract_symbols_from_program, FileSymbols};
use crate::imports::relative_string;
use crate::react_traits::report::types::UsagesIncompleteFile;
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_span::SourceType;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Parsed = (Arc<UsageFileFacts>, Arc<FileSymbols>);

/// The render sites and export names of a file, or why they are unknown.
pub(super) type Read = Result<Parsed, Unread>;

/// The files read for one report. The failures become its `incompleteFiles`.
pub(super) type Reads = dashmap::DashMap<PathBuf, Read>;

#[derive(Clone)]
pub(super) struct Unread {
    reason: &'static str,
    message: String,
}

impl Unread {
    fn source(message: String) -> Self {
        Self {
            reason: "operational-error",
            message,
        }
    }

    fn syntax(message: String) -> Self {
        Self {
            reason: "parse-error",
            message,
        }
    }
}

pub(super) fn read_file(
    file: &Path,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
) -> Read {
    let source = SourceStore::read_prepared_or_open(sources, file)
        .map_err(|error| Unread::source(format!("failed to read {}: {error}", file.display())))?;
    let parsed =
        session.with_recovered_program_status(
            file,
            &source,
            |program, text, error, _| match error {
                Some(error) => Err(error),
                None => Ok(collect(file, text, program)),
            },
        );
    match parsed {
        Ok(Ok(parsed)) => Ok(parsed),
        Ok(Err(error)) => read_with_jsx(file, &source, error),
        Err(error) => Err(Unread::syntax(error.to_string())),
    }
}

/// The same answer for a file that failed in the facts of a batched request.
pub(super) fn reread_file(path: &Path, facts: &CheckFileFacts, session: &AnalysisSession) -> Read {
    let error = facts.parse_error.clone().unwrap_or_default();
    if facts.ts.operational_error.is_some() {
        return Err(Unread::source(error));
    }
    let source = session
        .read_source(path)
        .map_err(|error| Unread::source(error.to_string()))?;
    read_with_jsx(path, &source, error)
}

/// The shared parser rejects JSX in `.js`, `.mjs` and `.cjs`, where it is
/// common. `error` is what it said, and stays the answer for other files.
fn read_with_jsx(file: &Path, source: &str, error: String) -> Read {
    let source_type = match SourceType::from_path(file) {
        Ok(source_type) if source_type.is_javascript() && !source_type.is_jsx() => source_type,
        _ => return Err(Unread::syntax(error)),
    };
    let allocator = Allocator::default();
    let parsed = crate::ast::parse(file, &allocator, source, source_type.with_jsx(true));
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Err(Unread::syntax(
            no_mistakes_ts_facts::syntax_helpers::format_parse_diagnostic(
                file,
                &parsed.diagnostics,
            ),
        ));
    }
    Ok(collect(file, source, &parsed.program))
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

pub(super) fn incomplete_files(root: &Path, reads: &Reads) -> Vec<UsagesIncompleteFile> {
    let mut files: Vec<_> = reads
        .iter()
        .filter_map(|read| {
            let unread = read.value().as_ref().err()?;
            Some(UsagesIncompleteFile {
                file: relative_string(root, read.key()),
                reason: unread.reason.to_string(),
                message: unread.message.clone(),
            })
        })
        .collect();
    files.sort_by(|a, b| a.file.cmp(&b.file));
    files
}
