impl IndexedWorkspaceMap {
    pub(crate) fn visit_candidates_before_target(
        &self,
        specifier: &str,
        (importing_file, conditions): (&Path, &[String]),
        target: Option<&Path>,
        visible_files: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        mut visit: impl FnMut(&Path),
    ) {
        self.resolve_specifier_matching(
            specifier,
            Some(importing_file),
            |base| {
                try_resolve_matching(
                    base,
                    |_| true,
                    |candidate| {
                        if Some(candidate) == target || visible_files.contains_visible(candidate) {
                            return true;
                        }
                        visit(candidate);
                        false
                    },
                )
            },
            load,
            true,
            conditions,
        );
    }
}
