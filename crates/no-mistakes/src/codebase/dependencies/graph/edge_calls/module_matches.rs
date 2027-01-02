impl DepGraph {
    #[doc(hidden)]
    pub fn matches_module_export(
        &self,
        module: &str,
        export: &str,
        site: &ResolvedCallSite,
    ) -> bool {
        if site.has_unknown_target() || site.targets().is_empty() {
            return false;
        }
        site.targets()
            .all(|candidate| self.candidate_matches_module_export(module, export, candidate))
    }

    pub fn candidate_matches_module_export(
        &self,
        module: &str,
        export: &str,
        candidate: ResolvedCallCandidateRef<'_>,
    ) -> bool {
        if matches!(candidate.target, KnownCallTargetRef::ModuleExport { specifier, export_path, .. }
            if specifier == module && export_path == export)
        {
            return true;
        }
        self.candidate_matches_file_export(
            self.module_files.get(module).into_iter().flatten(),
            export,
            candidate,
        )
    }

    pub fn candidate_matches_file_export<'a>(
        &self,
        mut files: impl Iterator<Item = &'a std::path::PathBuf>,
        export: &str,
        candidate: ResolvedCallCandidateRef<'_>,
    ) -> bool {
        files.any(|file| {
            match self
                .callable_export_resolutions
                .get(file.as_path())
                .and_then(|exports| exports.get(export))
            {
                Some(ExportedCallableResolution::Callable(producer, scope, id)) => {
                    let target = id.map_or_else(
                        || NodeId::symbol(producer, scope.clone()),
                        |id| NodeId::callable(producer, scope.clone(), id),
                    );
                    candidate.node == Some(&target)
                }
                Some(ExportedCallableResolution::ExternalModuleExport(origin, name)) => {
                    matches!(candidate.target, KnownCallTargetRef::ModuleExport { specifier, export_path, .. }
                        if specifier == origin && export_path == name)
                }
                _ => false,
            }
        })
    }
}
