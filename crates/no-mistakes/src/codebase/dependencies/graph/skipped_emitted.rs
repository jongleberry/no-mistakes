impl GraphFiles {
    /// Register virtual emitted JS output paths for sources whose owning
    /// tsconfig declares both `rootDir` and `outDir`. Outputs already present
    /// in the ordinary universe are ignored.
    pub(crate) fn set_emitted_outputs(
        &mut self,
        catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    ) {
        if !catalog.has_emit_layouts() {
            return;
        }
        let mut emitted: Vec<PathBuf> = catalog
            .emitted_outputs(self.indexable.iter().map(PathBuf::as_path))
            .into_iter()
            .map(|(_, out)| out)
            .filter(|out| !self.ordinary().contains_visible(out))
            .collect();
        crate::codebase::ts_source::sort_os_str_paths(&mut emitted);
        emitted.dedup();
        if emitted.is_empty() && self.skipped.emitted_outputs.is_empty() {
            return;
        }
        self.skipped.emitted_outputs = std::sync::Arc::new(emitted);
        self.forget_skipped_resolution();
    }

    pub(crate) fn has_emitted_outputs(&self) -> bool {
        !self.skipped.emitted_outputs.is_empty()
    }

    pub(crate) fn is_virtual_emitted_output(&self, path: &Path) -> bool {
        self.skipped
            .emitted_outputs
            .binary_search_by(|candidate| crate::codebase::ts_source::cmp_os_str_paths(candidate, path))
            .is_ok()
    }

    pub(crate) fn emitted_outputs(&self) -> &[PathBuf] {
        &self.skipped.emitted_outputs
    }
}
