impl IndexedWorkspaceMap {
    pub(crate) fn resolve_with_conditions(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        self.resolve_specifier_matching(
            specifier,
            Some(importer),
            |base| resolve_workspace_path(base, Some(visible)),
            load,
            false,
            conditions,
        )
    }
}
