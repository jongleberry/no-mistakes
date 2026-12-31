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

include!("diagnostics/incomplete_file.rs");
include!("diagnostics/recording.rs");

impl QueryDiagnostics {
    pub(crate) fn from_prepared(files: &[PathBuf], facts: &TsFactMap, root: &Path) -> Self {
        let mut incomplete_files: Vec<_> = files
            .iter()
            .filter_map(|file| {
                let (reason, message) = incomplete_reason(facts.get(file))?;
                Some(QueryIncompleteFile::new(
                    rel_str(file, root),
                    reason,
                    message,
                ))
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
            .map(|(file, reason, message)| QueryIncompleteFile::new(file, reason, message))
            .collect();
        Self {
            partial: !incomplete_files.is_empty(),
            incomplete_files,
        }
    }

    pub(crate) fn has_unknown_reader(&self) -> bool {
        use crate::codebase::ts_source::facts::collect::components::is_vue_or_svelte;
        self.incomplete_files.iter().any(|gap| {
            gap.reason == Reason::UnknownTypesVersion
                || is_vue_or_svelte(Path::new(&gap.file))
                    && matches!(
                        gap.reason,
                        Reason::OperationalError
                            | Reason::ParseError
                            | Reason::ComponentResourceGap
                            | Reason::MissingFacts
                            | Reason::MissingSymbols
                    )
        })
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
        self.incomplete_files.push(QueryIncompleteFile::new(
            rel,
            Reason::IncompleteCjsExports,
            INCOMPLETE_CJS_EXPORTS_MESSAGE.into(),
        ));
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
    }

    pub(crate) fn record_unread_include(&mut self, file: &Path, root: &Path, message: String) {
        self.record_gap(file, root, Reason::UnreadInclude, message);
    }

    pub(crate) fn record_gap(&mut self, file: &Path, root: &Path, reason: Reason, message: String) {
        self.record_gap_at_line(file, root, reason, message, None);
    }

    fn record_gap_at_line(
        &mut self,
        file: &Path,
        root: &Path,
        reason: Reason,
        message: String,
        line: Option<u32>,
    ) {
        let mut entry = QueryIncompleteFile::new(rel_str(file, root), reason, message);
        entry.line = line;
        self.incomplete_files.push(entry);
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
    }

    pub(crate) fn record_build_output_imports_skipped(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        self.incomplete_files.push(QueryIncompleteFile::new(
            ".".into(),
            Reason::BuildOutputImportsSkipped,
            crate::codebase::dependencies::graph::build_output_imports_skipped_message(count),
        ));
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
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
    if let Some(error) = &facts.component_resource_gap {
        return Some((Reason::ComponentResourceGap, without_file(error)));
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

include!("diagnostics/human.rs");

mod computed;
mod jsdoc;
mod versioned;
pub use computed::{glob_may_load, may_load};
pub(crate) use jsdoc::jsdoc_gap_may_name_target;
mod reason;
pub(crate) use reason::Reason;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
