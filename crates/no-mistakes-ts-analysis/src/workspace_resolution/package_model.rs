impl WorkspacePackage {
    #[inline(never)]
    fn resolve_subpath_for_load(
        &self,
        subpath: &str,
        visible_files: Option<&dyn VisiblePathLookup>,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        resolve_workspace_path(
            &self.subpath_base_for_load(subpath, load, conditions)?,
            visible_files,
        )
    }

    fn subpath_base_for_load(
        &self,
        subpath: &str,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            let target = conditional_subpath(exports, subpath, load, conditions)?;
            return Some(normalize_path(&self.dir.join(target)));
        }

        let relative = subpath.strip_prefix("./")?;
        Some(normalize_path(&self.dir.join(relative)))
    }

    fn root_base_for_load(
        &self,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        let Some(exports) = &self.exports else {
            return self.entry.clone();
        };
        let root = exports.get(".").unwrap_or(exports);
        let target = match conditional_target(root, load, false, conditions) {
            // A selected but malformed URL fails after array selection. It
            // cannot fall through to another condition or the import entry.
            PackageTarget::Selected(path) => target_path(path)?,
            PackageTarget::Blocked | PackageTarget::Invalid => return None,
            PackageTarget::Unmatched => {
                let Some(path) = fallback_export_entry(root, load) else {
                    return self.entry.clone();
                };
                path
            }
        };
        if ((conditions.is_empty() && load == WorkspaceLoadKind::Import)
            || exports_to_entry_path(exports).as_deref() == Some(target.as_str()))
            && self.entry.is_some()
        {
            return self.entry.clone();
        }
        Some(normalize_path(&self.dir.join(target)))
    }

    /// Resolve the root export, or the package entry while its target is not
    /// built. A value import with no custom conditions already uses the entry
    /// in that case.
    fn resolve_root_for_load(
        &self,
        load: WorkspaceLoadKind,
        conditions: &[String],
        mut resolve_path: impl FnMut(&Path) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        let base = self.root_base_for_load(load, conditions)?;
        resolve_path(&base).or_else(|| resolve_path(self.unbuilt_target_entry(load)?))
    }

    /// Declarations are generated, so a missing one says nothing about the
    /// package. A runtime target that is missing beside a JavaScript `import`
    /// target is broken, and the load must stay unresolved.
    fn unbuilt_target_entry(&self, load: WorkspaceLoadKind) -> Option<&PathBuf> {
        let entry = self.entry.as_ref()?;
        let import_target = exports_to_entry_path(self.exports.as_ref()?)?;
        let built = entry
            .extension()
            .is_some_and(|ext| ["js", "mjs", "cjs", "jsx"].iter().any(|js| ext == *js))
            && *entry == normalize_path(&self.dir.join(import_target));
        (load == WorkspaceLoadKind::Type || !built).then_some(entry)
    }

    fn root_candidate_base_for_load(
        &self,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            let root = exports.get(".").unwrap_or(exports);
            if let Some(target) = conditional_entry(root, load, false, None, conditions) {
                return Some(normalize_path(&self.dir.join(target)));
            }
        }
        self.root_base_for_load(load, conditions)
    }

    fn import_target(
        &self,
        specifier: &str,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<String> {
        conditional_subpath(self.imports.as_ref()?, specifier, load, conditions)
    }

    fn strict_require_import_target(&self, specifier: &str) -> Option<String> {
        resolve_export_subpath_strict_for_load(
            self.imports.as_ref()?,
            specifier,
            WorkspaceLoadKind::Require,
        )
    }

    fn strict_require_subpath_base(&self, subpath: &str) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            let target = resolve_export_subpath_strict_for_load(
                exports,
                subpath,
                WorkspaceLoadKind::Require,
            )?;
            return Some(normalize_path(&self.dir.join(target)));
        }

        let relative = subpath.strip_prefix("./")?;
        Some(normalize_path(&self.dir.join(relative)))
    }

    fn strict_require_root_base(&self, require_entry: Option<&Path>) -> Option<PathBuf> {
        if let Some(exports) = &self.exports {
            let target =
                exports_to_entry_path_strict_for_load(exports, WorkspaceLoadKind::Require)?;
            return Some(normalize_path(&self.dir.join(target)));
        }
        require_entry.map(normalize_path)
    }

    pub fn redirects_to_package(&self, specifier: &str, load: WorkspaceLoadKind, conditions: &[String]) -> bool {
        self.import_target(specifier, load, conditions)
            .is_some_and(|target| !target.starts_with("./"))
    }
}

#[cfg(test)]
#[path = "package_model_tests.rs"]
mod package_model_tests;
