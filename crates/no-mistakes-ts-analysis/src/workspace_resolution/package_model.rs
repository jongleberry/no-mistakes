impl WorkspacePackage {
    #[inline(never)]
    fn resolve_subpath_for_load(
        &self,
        subpath: &str,
        visible_files: Option<&dyn VisiblePathLookup>,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        resolve_workspace_path(&self.subpath_base_for_load(subpath, load)?, visible_files)
    }

    fn subpath_base_for_load(&self, subpath: &str, load: WorkspaceLoadKind) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            let target = resolve_export_subpath_for_load(exports, subpath, load)?;
            return Some(normalize_path(&self.dir.join(target)));
        }

        let relative = subpath.strip_prefix("./")?;
        Some(normalize_path(&self.dir.join(relative)))
    }

    fn root_base_for_load(&self, load: WorkspaceLoadKind) -> Option<PathBuf> {
        if load == WorkspaceLoadKind::Import {
            return self.entry.clone();
        }
        if let Some(exports) = &self.exports {
            if let Some(target) = exports_to_entry_path_for_load(exports, load) {
                if exports_to_entry_path_for_load(exports, WorkspaceLoadKind::Import).as_deref()
                    == Some(target.as_str())
                {
                    return self.entry.clone();
                }
                return Some(normalize_path(&self.dir.join(target)));
            }
        }
        self.entry.clone()
    }

    fn root_candidate_base_for_load(&self, load: WorkspaceLoadKind) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            if let Some(target) = exports_to_entry_path_for_load(exports, load) {
                return Some(normalize_path(&self.dir.join(target)));
            }
        }
        self.root_base_for_load(load)
    }

    fn resolve_import_for_load(
        &self,
        specifier: &str,
        visible_files: Option<&dyn VisiblePathLookup>,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        resolve_workspace_path(&self.import_base_for_load(specifier, load)?, visible_files)
    }

    fn import_base_for_load(&self, specifier: &str, load: WorkspaceLoadKind) -> Option<PathBuf> {
        let imports = self.imports.as_ref()?;
        let target = resolve_export_subpath_for_load(imports, specifier, load)?;
        Some(normalize_path(&self.dir.join(target)))
    }
}
