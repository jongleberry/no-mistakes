impl IndexedWorkspaceMap {
    pub(crate) fn visit_candidates_before_target(
        &self,
        specifier: &str,
        importing_file: &Path,
        target: &Path,
        visible_files: &dyn VisiblePathLookup,
        mut visit: impl FnMut(&Path),
    ) {
        for load in [WorkspaceLoadKind::Import, WorkspaceLoadKind::Require] {
            self.resolve_specifier_matching(
                specifier,
                Some(importing_file),
                |base| {
                    try_resolve_matching(base, |_| true, |candidate| {
                        if candidate == target || visible_files.contains_visible(candidate) {
                            return true;
                        }
                        visit(candidate);
                        false
                    })
                },
                load,
            );
        }
    }
}
