#[derive(Debug, Clone)]
pub struct WorkspacePackage {
    /// The `name` field from the package's `package.json`.
    pub name: String,
    /// Absolute path to the package directory.
    pub dir: PathBuf,
    /// Resolved absolute path to the package entry file, if any.
    pub entry: Option<PathBuf>,
    /// Raw `exports` field from package.json, used for exact and pattern subpath exports.
    pub exports: Option<serde_json::Value>,
    /// Raw `imports` field from package.json, used for local `#...` imports.
    pub imports: Option<serde_json::Value>,
}

/// All NPM workspace packages resolved from a root `package.json`.
#[derive(Debug, Clone)]
pub struct WorkspaceMap {
    pub packages: Vec<WorkspacePackage>,
    /// Root `package.json` metadata when it declares `imports` or self-referencing
    /// `exports`. Kept separate from `packages` so workspace-member rules stay unchanged.
    pub root_package: Option<WorkspacePackage>,
}

impl Default for WorkspaceMap {
    fn default() -> Self {
        Self::from_packages(Vec::new())
    }
}

impl WorkspaceMap {
    /// Build a workspace map and its deterministic package lookup indexes.
    pub fn from_packages(packages: Vec<WorkspacePackage>) -> Self {
        Self {
            packages,
            root_package: None,
        }
    }

    pub fn with_root_package(mut self, root_package: Option<WorkspacePackage>) -> Self {
        self.root_package = root_package;
        self
    }

    pub fn has_resolvable_packages(&self) -> bool {
        !self.packages.is_empty() || self.root_package.is_some()
    }

    /// Return the package with the requested workspace name.
    pub fn package_by_name(&self, name: &str) -> Option<&WorkspacePackage> {
        self.packages.iter().find(|package| package.name == name)
    }

    /// Return the package rooted at the requested directory.
    pub fn package_by_dir(&self, dir: &Path) -> Option<&WorkspacePackage> {
        let dir = normalize_path(dir);
        self.packages
            .iter()
            .find(|package| normalize_path(&package.dir) == dir)
    }

    /// Resolve a workspace package name to its entry file.
    pub fn resolve_package(&self, name: &str) -> Option<&PathBuf> {
        self.package_by_name(name)
            .and_then(|package| package.entry.as_ref())
    }

    /// Resolve a bare workspace import specifier to the package entry or an exported subpath.
    pub fn resolve_specifier(&self, specifier: &str) -> Option<PathBuf> {
        self.resolve_specifier_for_load(specifier, WorkspaceLoadKind::Import)
    }

    pub fn resolve_specifier_for_load(
        &self,
        specifier: &str,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        self.resolve_specifier_inner(specifier, None, load, &[])
    }

    fn resolve_specifier_inner(
        &self,
        specifier: &str,
        visible_files: Option<&dyn VisiblePathLookup>,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        let (name, subpath) = package_name_and_subpath(specifier)?;
        let package = self.package_by_name(&name)?;
        if let Some(subpath) = subpath {
            return package.resolve_subpath_for_load(&subpath, visible_files, load, conditions);
        }
        let base = package.root_base_for_load(load, conditions)?;
        resolve_workspace_path(&base, visible_files)
    }

    /// Resolve a package specifier from the importing file's package context.
    pub fn resolve_specifier_from(
        &self,
        specifier: &str,
        importing_file: &Path,
    ) -> Option<PathBuf> {
        self.resolve_specifier_from_for_load(specifier, importing_file, WorkspaceLoadKind::Import)
    }

    pub fn resolve_specifier_from_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        self.resolve_from_with_conditions(specifier, importing_file, None, load, &[])
    }

    pub fn resolve_specifier_from_file_visible(
        &self,
        specifier: &str,
        importing_file: &Path,
        visible_files: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        self.resolve_specifier_from_file_visible_for_load(
            specifier,
            importing_file,
            visible_files,
            WorkspaceLoadKind::Import,
        )
    }

    pub fn resolve_specifier_from_file_visible_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        visible_files: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        self.resolve_from_with_conditions(specifier, importing_file, Some(visible_files), load, &[])
    }

    pub fn resolve_from_with_conditions(
        &self,
        specifier: &str,
        importing_file: &Path,
        visible_files: Option<&dyn VisiblePathLookup>,
        load: WorkspaceLoadKind,
        conditions: &[String],
    ) -> Option<PathBuf> {
        let redirect;
        let specifier = if specifier.starts_with('#') {
            let package = self.nearest_package(importing_file)?;
            redirect = package.import_target(specifier, load, conditions)?;
            if redirect.starts_with("./") {
                return resolve_workspace_path(
                    &normalize_path(&package.dir.join(redirect)),
                    visible_files,
                );
            }
            &redirect
        } else {
            specifier
        };
        let (name, subpath) = package_name_and_subpath(specifier)?;
        let package = self
            .package_by_name(&name)
            .or_else(|| self.self_referencing_package(&name, Some(importing_file)))?;
        if let Some(subpath) = subpath {
            return package.resolve_subpath_for_load(&subpath, visible_files, load, conditions);
        }
        let base = package.root_base_for_load(load, conditions)?;
        resolve_workspace_path(&base, visible_files)
    }

    fn self_referencing_package(
        &self,
        name: &str,
        importing_file: Option<&Path>,
    ) -> Option<&WorkspacePackage> {
        let package = self.nearest_package(importing_file?)?;
        (!package.name.is_empty() && package.name == name && package.exports.is_some())
            .then_some(package)
    }

    fn nearest_package(&self, importing_file: &Path) -> Option<&WorkspacePackage> {
        let importing_file = normalize_path(importing_file);
        importing_file.ancestors().find_map(|candidate| {
            self.package_by_dir(candidate).or_else(|| {
                self.root_package
                    .as_ref()
                    .filter(|root| normalize_path(&root.dir) == candidate)
            })
        })
    }
}
