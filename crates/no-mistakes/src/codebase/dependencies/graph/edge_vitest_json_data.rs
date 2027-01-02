impl DepGraph {
    /// Under Vitest's standard loader, JSON provides a value but cannot
    /// initialize the importer. Keep the eager edge so registration still runs.
    #[doc(hidden)]
    pub fn classify_json_data(
        &mut self,
        changed: &[PathBuf],
        sources: &SourceStore,
        facts: &dyn TsFactLookup,
    ) {
        for path in changed
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        {
            let file = FileNode::new(path.as_path().into());
            if self
                .selector_import_sites
                .vitest_initialization
                .effectful_files
                .contains(&file)
                && sources.parse_json_path(path).is_ok()
                && self.default_json_imports(&file, facts)
            {
                self.selector_import_sites
                    .vitest_initialization
                    .effectful_files
                    .remove(&file);
            }
        }
    }

    // Removing a named export can break module linking even if the
    // importing function never runs. Only a default import is unconditional.
    fn default_json_imports(&self, file: &FileNode, facts: &dyn TsFactLookup) -> bool {
        use crate::codebase::dependencies::extract::ImportedBindingKind;
        let node = NodeId::File(file.clone());
        self.dependents_of_node(&node)
            .into_iter()
            .flatten()
            .all(|(source, _)| {
                let NodeId::File(path) = source else {
                    return false;
                };
                let Some(module) = facts.get_ts_facts(path.as_ref()) else {
                    return false;
                };
                let targets_json = |specifier: &str, kind: ImportKind| {
                    matches!(self.import_target_for_kind(path.as_ref(), specifier, kind),
                    Some(ImportTarget::File(target)) if target.as_ref() == file.as_ref())
                };
                !module.imports.iter().any(|import| {
                    import.re_export
                        && import.kind != ImportKind::Type
                        && targets_json(&import.specifier, import.kind)
                }) && !module.imported_bindings.iter().any(|binding| {
                    !binding.is_type_only
                        && !matches!(
                            (binding.kind, binding.imported.as_str()),
                            (ImportedBindingKind::Default, _)
                                | (ImportedBindingKind::Named, "default")
                        )
                        && targets_json(&binding.specifier, ImportKind::Static)
                })
            })
    }
}
