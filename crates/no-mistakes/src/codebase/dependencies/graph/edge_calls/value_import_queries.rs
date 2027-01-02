impl DepGraph {
    /// Defining files of runtime imports actually read, with an unknown entry
    /// when the possible origins cannot be enumerated.
    pub fn used_export_files(&self, file: &Path) -> &[Option<Arc<Path>>] {
        self.import_targets
            .get(file)
            .map_or(&[], |targets| &targets.used_exports)
    }

    /// Possible defining files from conflicting star exports, never definite reads.
    pub fn ambiguous_export_files(&self, file: &Path) -> &[PathBuf] {
        self.import_targets
            .get(file)
            .and_then(FileImportTargets::extras)
            .map_or(&[], |extras| &extras.ambiguous_exports)
    }

    fn imported_selector_target(
        &self,
        file: &std::path::Path,
        selector: &str,
        import_kind: EdgeKind,
    ) -> Option<&NodeId> {
        let edges = self.dependencies_of_node(&NodeId::symbol(file, selector))?;
        let mut value = None;
        for (target, kind) in edges {
            if *kind == EdgeKind::SymbolImportUnknown {
                return None;
            }
            if *kind != import_kind {
                continue;
            }
            if value.is_some_and(|value| value != target) {
                return None;
            }
            value = Some(target);
        }
        value
    }

    /// Canonical live const binding selected by one retained runtime import.
    #[doc(hidden)]
    pub fn imported_value(
        &self,
        file: &std::path::Path,
        selector: &str,
    ) -> Option<(std::path::PathBuf, String)> {
        self.imported_symbol(file, selector, EdgeKind::SymbolImport)
    }

    pub(crate) fn imported_type(
        &self,
        file: &std::path::Path,
        selector: &str,
    ) -> Option<(std::path::PathBuf, String)> {
        self.imported_symbol(file, selector, EdgeKind::SymbolTypeImport)
    }

    fn imported_symbol(
        &self,
        file: &std::path::Path,
        selector: &str,
        kind: EdgeKind,
    ) -> Option<(std::path::PathBuf, String)> {
        match self.imported_selector_target(file, selector, kind)? {
            NodeId::Symbol {
                file,
                symbol,
                callable_id: None,
            } => Some((file.to_path_buf(), symbol.to_string())),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn imported_namespace(
        &self,
        file: &std::path::Path,
        selector: &str,
    ) -> Option<std::path::PathBuf> {
        match self.imported_selector_target(file, selector, EdgeKind::SymbolImport)? {
            NodeId::File(namespace) => Some(namespace.to_path_buf()),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn namespace_exports_value(
        &self,
        namespace: &std::path::Path,
        producer: &std::path::Path,
        local: &str,
    ) -> bool {
        let target = NodeId::symbol(producer, local);
        let mut pending = vec![NodeId::file(namespace)];
        let mut visited = fx_set();
        while let Some(namespace) = pending.pop() {
            if !visited.insert(namespace.clone()) {
                continue;
            }
            for (export, kind) in self.dependencies_of_node(&namespace).into_iter().flatten() {
                if *kind != EdgeKind::SymbolReexport {
                    continue;
                }
                if export == &target {
                    return true;
                }
                if matches!(export, NodeId::File(_)) {
                    pending.push(export.clone());
                }
            }
        }
        false
    }
}
