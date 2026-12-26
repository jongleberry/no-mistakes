impl IndexedWorkspaceMap {
    pub fn has_resolvable_packages(&self) -> bool {
        self.workspace.has_resolvable_packages()
    }

    pub fn package_for_specifier(
        &self,
        specifier: &str,
        importing_file: &Path,
    ) -> Option<&WorkspacePackage> {
        if specifier.starts_with('#') {
            return self.nearest_package(importing_file).filter(|package| {
                package
                    .imports
                    .as_ref()
                    .is_some_and(|imports| matching_subpath(imports, specifier).is_some())
            });
        }
        package_name_and_subpath(specifier).and_then(|(name, _)| {
            self.package_by_name(&name)
                .or_else(|| self.self_referencing_package(&name, Some(importing_file)))
        })
    }

    pub fn target_package_for_specifier(
        &self,
        specifier: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<&WorkspacePackage> {
        if specifier.starts_with('#') {
            let package = self.nearest_package(importing_file)?;
            let target = package.import_target(specifier, load, conditions)?;
            if target.starts_with("./") {
                return Some(package);
            }
            let (name, _) = package_name_and_subpath(&target)?;
            return self
                .package_by_name(&name)
                .or_else(|| self.self_referencing_package(&name, Some(importing_file)));
        }
        self.package_for_specifier(specifier, importing_file)
    }

    pub fn recognizes_specifier_from(&self, specifier: &str, importing_file: &Path) -> bool {
        self.package_for_specifier(specifier, importing_file)
            .is_some()
    }

    pub fn workspace_packages_with_prefix(&self, prefix: &str) -> Vec<&WorkspacePackage> {
        if prefix.is_empty() {
            return Vec::new();
        }
        self.packages
            .iter()
            .filter(|package| !package.name.is_empty() && package.name.starts_with(prefix))
            .collect()
    }

    pub fn has_declared_dependency_with_prefix(&self, prefix: &str, from: &Path) -> bool {
        !prefix.is_empty()
            && (!prefix.starts_with('@') || prefix.contains('/'))
            && from.ancestors().skip(1).any(|directory| {
                self.manifest_dependency_names(&directory.join("package.json"))
                    .is_some_and(|names| names.iter().any(|name| name.starts_with(prefix)))
            })
    }

    /// True for a specifier that is neither a URL/protocol, a Node built-in, a
    /// known workspace package, nor a package declared in any `package.json`
    /// above `from` (for example a bundler-only alias such as `@components` or
    /// `@/button`, or a missing relative/subpath target).
    pub fn specifier_is_undeclared(
        &self,
        specifier: &str,
        from: &Path,
        load: WorkspaceLoadKind,
    ) -> bool {
        if specifier.contains(':') {
            return false;
        }
        if specifier.starts_with('#') {
            return !self.imports_external_package(specifier, from, load);
        }
        let Some((package, _)) = package_name_and_subpath(specifier) else {
            return true;
        };
        !crate::ts_resolver::is_bare_node_builtin(specifier)
            && !self.recognizes_specifier_from(specifier, from)
            && !from.ancestors().skip(1).any(|directory| {
                self.manifest_dependency_names(&directory.join("package.json"))
                    .is_some_and(|names| names.contains(&package))
            })
    }

    pub fn nearest_package(&self, importing_file: &Path) -> Option<&WorkspacePackage> {
        for candidate in normalize_path(importing_file).ancestors() {
            if let Some(package) = self.package_by_dir(candidate) {
                return Some(package);
            }
            if let Some(root) = self.root_package_at(candidate) {
                return Some(root);
            }
            if self.manifest_dirs.contains(candidate) {
                return None;
            }
        }
        None
    }

    fn root_package_at(&self, dir: &Path) -> Option<&WorkspacePackage> {
        (self.indexes.root_dir.as_deref() == Some(dir)).then_some(self.root_package.as_ref())?
    }

    fn self_referencing_package(
        &self,
        name: &str,
        importing_file: Option<&Path>,
    ) -> Option<&WorkspacePackage> {
        // All callers already missed by_name, which indexes every non-root
        // package. Only a root self-reference can still resolve.
        let root = self.root_package.as_ref()?;
        if name.is_empty() || root.name != name || root.exports.is_none() {
            return None;
        }
        // A nested package or manifest can still shadow the root.
        self.nearest_package(importing_file?)
            .filter(|package| std::ptr::eq(*package, root))
    }
}
