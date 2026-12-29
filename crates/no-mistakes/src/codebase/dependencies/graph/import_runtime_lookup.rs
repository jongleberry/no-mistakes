impl DepGraph {
    /// Value consumers need the implementation, even when the graph also
    /// records a declaration. Keep the distinction between non-file outcomes.
    #[doc(hidden)]
    pub fn runtime_import_target(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<ImportTarget<&Path>> {
        let record = self
            .import_targets
            .get(importer)?
            .record_for_kind(specifier, kind)?;
        if let Some(entry) = record
            .workspace_entry
            .as_ref()
            .filter(|_| {
                kind != ImportKind::Type
                    && record.runtime_preference != super::RuntimePreference::Resolved
            })
        {
            return Some(ImportTarget::File(entry.as_ref()));
        }
        Some(match &record.target {
            ImportTarget::File(file) => ImportTarget::File(file.as_path()),
            ImportTarget::External => ImportTarget::External,
            ImportTarget::Unresolved => ImportTarget::Unresolved,
            ImportTarget::Ambiguous => ImportTarget::Ambiguous,
        })
    }

    pub(crate) fn resolved_runtime_import_file_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&Path> {
        match self.runtime_import_target(importer, specifier, kind)? {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }
}
