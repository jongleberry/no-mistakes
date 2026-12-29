impl DepGraph {
    /// The runtime workspace entry a test runner loads for this import when it
    /// differs from the TypeScript projection, and the ordinary target otherwise.
    pub(crate) fn resolved_runtime_import_file_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&Path> {
        let record = self
            .import_targets
            .get(importer)?
            .record_for_kind(specifier, kind)?;
        if let Some(entry) = record
            .workspace_entry
            .as_ref()
            .filter(|_| record.runtime_preference != super::RuntimePreference::Resolved)
        {
            return Some(entry.as_ref());
        }
        match &record.target {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }
}
