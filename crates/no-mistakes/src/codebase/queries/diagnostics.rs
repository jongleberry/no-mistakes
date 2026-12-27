use super::shared::rel_str;
use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
use no_mistakes_ts_facts::syntax_error::unlocated;
use serde::Serialize;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Collection gaps in the requested files or scan, not a soundness guarantee.
#[derive(Debug, PartialEq, Eq, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryDiagnostics {
    partial: bool,
    incomplete_files: Vec<QueryIncompleteFile>,
}

#[derive(Debug, PartialEq, Eq, Clone, Serialize)]
struct QueryIncompleteFile {
    file: String,
    reason: Reason,
    message: String,
}

impl QueryDiagnostics {
    pub(crate) fn from_prepared(files: &[PathBuf], facts: &TsFactMap, root: &Path) -> Self {
        let mut incomplete_files: Vec<_> = files
            .iter()
            .filter_map(|file| {
                let (reason, message) = incomplete_reason(facts.get(file))?;
                Some(QueryIncompleteFile {
                    file: rel_str(file, root),
                    reason,
                    message,
                })
            })
            .collect();
        incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        incomplete_files.dedup_by(|a, b| a.file == b.file);
        Self {
            partial: !incomplete_files.is_empty(),
            incomplete_files,
        }
    }

    /// Gaps from `(file, reason, message)` entries already in file order.
    pub(crate) fn from_entries(entries: Vec<(String, Reason, String)>) -> Self {
        let incomplete_files: Vec<_> = entries
            .into_iter()
            .map(|(file, reason, message)| QueryIncompleteFile {
                file,
                reason,
                message,
            })
            .collect();
        Self {
            partial: !incomplete_files.is_empty(),
            incomplete_files,
        }
    }

    pub(crate) fn operational_gaps(root: &Path, files: &[PathBuf]) -> Self {
        let mut incomplete_files: Vec<_> = files
            .iter()
            .map(|file| QueryIncompleteFile {
                file: rel_str(file, root),
                reason: Reason::OperationalError,
                message: "Configured language file could not be read".to_string(),
            })
            .collect();
        incomplete_files.sort_by(|left, right| left.file.cmp(&right.file));
        incomplete_files.dedup_by(|left, right| left.file == right.file);
        Self {
            partial: !incomplete_files.is_empty(),
            incomplete_files,
        }
    }

    pub(crate) fn is_partial(&self) -> bool {
        self.partial
    }

    pub(crate) fn record_incomplete_cjs_exports(&mut self, file: &Path, root: &Path) {
        let rel = rel_str(file, root);
        if self
            .incomplete_files
            .iter()
            .any(|entry| entry.file == rel && entry.reason == Reason::IncompleteCjsExports)
        {
            return;
        }
        self.incomplete_files.push(QueryIncompleteFile {
            file: rel,
            reason: Reason::IncompleteCjsExports,
            message: INCOMPLETE_CJS_EXPORTS_MESSAGE.into(),
        });
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
    }

    pub(crate) fn record_unread_include(&mut self, file: &Path, root: &Path, message: String) {
        self.record_gap(file, root, Reason::UnreadInclude, message);
    }

    pub(crate) fn record_gap(&mut self, file: &Path, root: &Path, reason: Reason, message: String) {
        self.incomplete_files.push(QueryIncompleteFile {
            file: rel_str(file, root),
            reason,
            message,
        });
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
    }

    pub(crate) fn record_build_output_imports_skipped(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        self.incomplete_files.push(QueryIncompleteFile {
            file: ".".into(),
            reason: Reason::BuildOutputImportsSkipped,
            message: crate::codebase::dependencies::graph::build_output_imports_skipped_message(
                count,
            ),
        });
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
    }

    pub(crate) fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        if self.partial {
            writeln!(w, "Partial analysis: references may be missing.")?;
            for file in &self.incomplete_files {
                writeln!(w, "  {} [{}]: {}", file.file, file.reason, file.message)?;
            }
        }
        Ok(())
    }
}

fn incomplete_reason(facts: Option<&TsFileFacts>) -> Option<(Reason, String)> {
    let Some(facts) = facts else {
        return Some((
            Reason::MissingFacts,
            "Prepared source facts are unavailable".into(),
        ));
    };
    if let Some(error) = &facts.operational_error {
        return Some((Reason::OperationalError, without_file(error)));
    }
    if let Some(error) = &facts.value_flow.incomplete_reason {
        return Some((Reason::OperationalError, error.clone()));
    }
    if let Some(error) = &facts.parse_error {
        return Some((Reason::ParseError, without_file(error)));
    }
    if facts.fatal_parse_error {
        return Some((Reason::ParseError, "Fatal parser failure".into()));
    }
    if facts.symbols.is_none() {
        return Some((
            Reason::MissingSymbols,
            "Prepared symbol facts are unavailable".into(),
        ));
    }
    if facts.namespaces.incomplete_created_require_target {
        return Some((
            Reason::ComputedCreatedRequire,
            "Reverse results may omit a createRequire target because the specifier is computed or the loader base is unknown"
                .into(),
        ));
    }
    if facts
        .symbols
        .as_deref()
        .is_some_and(|symbols| symbols.incomplete_cjs_exports)
    {
        return Some((
            Reason::IncompleteCjsExports,
            INCOMPLETE_CJS_EXPORTS_MESSAGE.into(),
        ));
    }
    None
}

// The entry has the path in `file`.
fn without_file(error: &str) -> String {
    unlocated(error).unwrap_or(error).to_owned()
}

const INCOMPLETE_CJS_EXPORTS_MESSAGE: &str =
    "CommonJS export writes cannot be statically enumerated; export and reverse results may be incomplete";

mod computed;
mod versioned;
pub(crate) use computed::{glob_may_load, may_load};
mod reason;
pub(crate) use reason::Reason;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
