impl IndexedWorkspaceMap {
    /// The paths that `specifier` names in a workspace package, best first, without
    /// the extensions and index files that an import may leave out.
    pub fn named_paths(
        &self,
        specifier: &str,
        importing_file: &Path,
        conditions: &[String],
    ) -> Vec<PathBuf> {
        self.named_paths_for_load(
            specifier,
            importing_file,
            WorkspaceLoadKind::Import,
            conditions,
        )
    }

    /// The paths that `specifier` names in a workspace package for `load`, best
    /// first, without the extensions and index files that an import may leave out.
    pub fn named_paths_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        self.resolve_specifier_matching(
            specifier,
            Some(importing_file),
            |base| {
                paths.push(base.to_path_buf());
                None
            },
            load,
            false,
            conditions,
        );
        paths
    }

    pub(crate) fn resolution_candidates(
        &self,
        specifier: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> std::collections::BTreeSet<PathBuf> {
        let mut candidates = std::collections::BTreeSet::new();
        self.resolve_specifier_matching(
            specifier,
            Some(importing_file),
            |base| {
                try_resolve_matching(
                    base,
                    |_| true,
                    |candidate| {
                        candidates.insert(candidate.to_path_buf());
                        false
                    },
                )
            },
            load,
            true,
            conditions,
        );
        candidates
    }

    #[doc(hidden)]
    pub fn visit_candidates_before_target(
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
