use super::shared::rel_str;
use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
use serde::Serialize;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Collection gaps in the requested files or scan, not a soundness guarantee.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryDiagnostics {
    partial: bool,
    incomplete_files: Vec<QueryIncompleteFile>,
}

#[derive(Serialize)]
struct QueryIncompleteFile {
    file: String,
    reason: &'static str,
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
    pub(crate) fn from_entries(entries: Vec<(String, &'static str, String)>) -> Self {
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
                reason: "operational-error",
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
            .any(|entry| entry.file == rel && entry.reason == "incomplete-cjs-exports")
        {
            return;
        }
        self.incomplete_files.push(QueryIncompleteFile {
            file: rel,
            reason: "incomplete-cjs-exports",
            message: INCOMPLETE_CJS_EXPORTS_MESSAGE.into(),
        });
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = true;
    }

    pub(crate) fn record_unread_include(&mut self, file: &Path, root: &Path, message: String) {
        self.incomplete_files.push(QueryIncompleteFile {
            file: rel_str(file, root),
            reason: "unread-include",
            message,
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

fn incomplete_reason(facts: Option<&TsFileFacts>) -> Option<(&'static str, String)> {
    let Some(facts) = facts else {
        return Some((
            "missing-facts",
            "Prepared source facts are unavailable".into(),
        ));
    };
    if let Some(error) = &facts.operational_error {
        return Some(("operational-error", error.clone()));
    }
    if let Some(error) = &facts.value_flow.incomplete_reason {
        return Some(("operational-error", error.clone()));
    }
    if let Some(error) = &facts.parse_error {
        return Some(("parse-error", error.clone()));
    }
    if facts.fatal_parse_error {
        return Some(("parse-error", "Fatal parser failure".into()));
    }
    if facts.symbols.is_none() {
        return Some((
            "missing-symbols",
            "Prepared symbol facts are unavailable".into(),
        ));
    }
    if facts.namespaces.computed_created_require {
        return Some((
            "computed-created-require",
            "A created require loads a computed specifier; reverse results may omit its target"
                .into(),
        ));
    }
    if facts
        .symbols
        .as_deref()
        .is_some_and(|symbols| symbols.incomplete_cjs_exports)
    {
        return Some((
            "incomplete-cjs-exports",
            INCOMPLETE_CJS_EXPORTS_MESSAGE.into(),
        ));
    }
    None
}

const INCOMPLETE_CJS_EXPORTS_MESSAGE: &str =
    "CommonJS export writes cannot be statically enumerated; export and reverse results may be incomplete";

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
