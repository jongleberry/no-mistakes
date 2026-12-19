impl IndexedWorkspaceMap {
    pub(crate) fn resolve_with_conditions(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        let redirect;
        let specifier = if specifier.starts_with('#') {
            let owner = self.nearest_package(importer)?;
            let (value, capture) = matching_subpath(owner.imports.as_ref()?, specifier)?;
            redirect = conditional_entry(value, load, true, capture, conditions)?;
            if redirect.starts_with("./") {
                return resolve_workspace_path(&normalize_path(&owner.dir.join(redirect)), Some(visible));
            }
            &redirect
        } else {
            specifier
        };
        let (name, subpath) = package_name_and_subpath(specifier)?;
        let package = self.package_by_name(&name)?;
        let Some(exports) = &package.exports else {
            return self.resolve_specifier_from_file_visible_for_load(specifier, importer, visible, load);
        };
        let (value, capture) = match subpath {
            Some(ref path) => matching_subpath(exports, path)?,
            None => (exports.get(".").unwrap_or(exports), None),
        };
        let target = conditional_entry(value, load, false, capture, conditions)?;
        let base = normalize_path(&package.dir.join(target));
        resolve_workspace_path(&base, Some(visible))
    }
}
