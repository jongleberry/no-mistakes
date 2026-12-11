impl WorkspacePackage {
    #[inline(never)]
    fn resolve_subpath(
        &self,
        subpath: &str,
        visible_files: Option<&dyn VisiblePathLookup>,
    ) -> Option<PathBuf> {
        resolve_workspace_path(&self.subpath_base(subpath)?, visible_files)
    }

    fn subpath_base(&self, subpath: &str) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            let target = resolve_export_subpath(exports, subpath)?;
            return Some(normalize_path(&self.dir.join(target)));
        }

        let relative = subpath.strip_prefix("./")?;
        Some(normalize_path(&self.dir.join(relative)))
    }

    fn resolve_import(
        &self,
        specifier: &str,
        visible_files: Option<&dyn VisiblePathLookup>,
    ) -> Option<PathBuf> {
        resolve_workspace_path(&self.import_base(specifier)?, visible_files)
    }

    fn import_base(&self, specifier: &str) -> Option<PathBuf> {
        let imports = self.imports.as_ref()?;
        let target = resolve_export_subpath(imports, specifier)?;
        Some(normalize_path(&self.dir.join(target)))
    }
}
