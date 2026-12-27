use super::{QueryDiagnostics, QueryIncompleteFile, Reason};
use crate::codebase::queries::shared::{rel_str, ReversePrepared, Target};

impl QueryDiagnostics {
    pub(crate) fn warn_source_skips(&self) {
        for gap in &self.incomplete_files {
            if gap.reason == Reason::OperationalError
                && (gap.message.contains("filesystem.maxFileSize")
                    || gap.message.contains("filesystem.skipMinified"))
            {
                crate::diagnostics::print_stderr(format_args!(
                    "warning: {}: {}",
                    gap.file, gap.message
                ));
            }
        }
    }

    pub(crate) fn warn_versioned_readers(&self) {
        for gap in &self.incomplete_files {
            if gap.reason == Reason::UnknownTypesVersion {
                eprintln!("warning: {}: {}", gap.file, gap.message);
            }
        }
    }

    pub(crate) fn has_versioned_reader(&self) -> bool {
        self.incomplete_files
            .iter()
            .any(|gap| gap.reason == Reason::UnknownTypesVersion)
    }

    /// Use the actual catalog projection observed while building the reverse
    /// index, so aliases and shadowed package names never create guessed uses.
    pub(crate) fn record_versioned_readers(&mut self, prepared: &ReversePrepared, target: &Target) {
        for gap in prepared.workspace.version_gaps() {
            if !gap.candidates.contains(&target.abs_file)
                || !prepared.graph_files.contains_visible(&gap.reader)
            {
                continue;
            }
            let reader = rel_str(&gap.reader, &target.root);
            if !self
                .incomplete_files
                .iter()
                .any(|entry| entry.file == reader && entry.reason == Reason::UnknownTypesVersion)
            {
                self.incomplete_files.push(QueryIncompleteFile {
                    file: reader,
                    reason: Reason::UnknownTypesVersion,
                    message: "The installed TypeScript version is unknown. A typesVersions mapping may select this declaration.".into(),
                });
            }
        }
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = !self.incomplete_files.is_empty();
    }
}
