#[derive(Debug, Default)]
struct WorkspaceIndexes {
    vitest_conditions: [std::sync::OnceLock<VitestKeys>; 2],
    by_name: std::collections::BTreeMap<String, usize>,
    by_dir: std::collections::BTreeMap<PathBuf, usize>,
    root_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
#[doc(hidden)]
pub struct IndexedWorkspaceMap {
    workspace: std::sync::Arc<WorkspaceMap>,
    indexes: std::sync::Arc<WorkspaceIndexes>,
    reverse_workspace: Option<std::sync::Arc<WorkspaceMap>>,
    require_entries: std::sync::Arc<std::collections::BTreeMap<PathBuf, PathBuf>>,
    typescript_entries: std::sync::Arc<TypeScriptEntryMap>,
    root_dependency_names: std::sync::Arc<std::collections::HashSet<String>>,
    manifest_dependency_names: std::sync::Arc<std::collections::BTreeMap<PathBuf, Vec<String>>>,
    package_types: std::sync::Arc<std::collections::BTreeMap<PathBuf, Option<String>>>,
    linked_package_dirs: std::sync::Arc<std::collections::BTreeMap<PathBuf, Vec<PathBuf>>>,
    type_versions: std::sync::Arc<TypeVersions>,
}

impl Default for IndexedWorkspaceMap {
    fn default() -> Self {
        Self::new(
            WorkspaceMap::default(),
            std::collections::HashSet::new(),
            std::collections::BTreeMap::new(),
        )
    }
}

impl std::ops::Deref for IndexedWorkspaceMap {
    type Target = WorkspaceMap;
    fn deref(&self) -> &Self::Target {
        self.workspace.as_ref()
    }
}

impl IndexedWorkspaceMap {
    pub fn new(
        workspace: WorkspaceMap,
        root_dependency_names: std::collections::HashSet<String>,
        manifest_dependency_names: std::collections::BTreeMap<PathBuf, Vec<String>>,
    ) -> Self {
        let mut indexes = WorkspaceIndexes::default();
        for (index, package) in workspace.packages.iter().enumerate() {
            indexes.by_name.entry(package.name.clone()).or_insert(index);
            indexes
                .by_dir
                .entry(normalize_path(&package.dir))
                .or_insert(index);
        }
        indexes.root_dir = workspace
            .root_package
            .as_ref()
            .map(|package| normalize_path(&package.dir));
        Self {
            workspace: std::sync::Arc::new(workspace),
            indexes: std::sync::Arc::new(indexes),
            reverse_workspace: None,
            require_entries: std::sync::Arc::new(std::collections::BTreeMap::new()),
            typescript_entries: std::sync::Arc::new(TypeScriptEntryMap::new()),
            root_dependency_names: std::sync::Arc::new(root_dependency_names),
            manifest_dependency_names: std::sync::Arc::new(manifest_dependency_names),
            package_types: std::sync::Arc::new(std::collections::BTreeMap::new()),
            linked_package_dirs: Default::default(),
            type_versions: Default::default(),
        }
    }

    pub fn package_by_name(&self, name: &str) -> Option<&WorkspacePackage> {
        self.indexes
            .by_name
            .get(name)
            .and_then(|index| self.packages.get(*index))
    }

    pub fn package_by_dir(&self, dir: &Path) -> Option<&WorkspacePackage> {
        self.indexes
            .by_dir
            .get(&normalize_path(dir))
            .and_then(|index| self.packages.get(*index))
    }

    pub fn root_dependency_names(&self) -> &std::collections::HashSet<String> {
        self.root_dependency_names.as_ref()
    }

    pub fn manifest_dependency_names(&self, path: &Path) -> Option<&[String]> {
        self.manifest_dependency_names
            .get(&normalize_path(path))
            .map(Vec::as_slice)
    }

    pub fn resolve_specifier_from_visible(
        &self,
        specifier: &str,
        visible_files: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        self.resolve_specifier_from_visible_for_load(
            specifier,
            visible_files,
            WorkspaceLoadKind::Import,
        )
    }

    pub fn resolve_specifier_from_visible_for_load(
        &self,
        specifier: &str,
        visible_files: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        self.resolve_specifier_inner(specifier, None, Some(visible_files), load)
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
        self.resolve_specifier_inner(specifier, Some(importing_file), Some(visible_files), load)
    }

    fn resolve_specifier_inner(
        &self,
        specifier: &str,
        importing_file: Option<&Path>,
        visible_files: Option<&dyn VisiblePathLookup>,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        self.resolve_specifier_matching(
            specifier,
            importing_file,
            |base| resolve_workspace_path(base, visible_files),
            load,
            false,
            &[],
        )
    }

    fn resolve_specifier_matching(
        &self,
        specifier: &str,
        importing_file: Option<&Path>,
        mut resolve_path: impl FnMut(&Path) -> Option<PathBuf>,
        load: WorkspaceLoadKind,
        use_candidate_root: bool,
        conditions: &[String],
    ) -> Option<PathBuf> {
        let redirect;
        let specifier = if specifier.starts_with('#') {
            let package = self.nearest_package(importing_file?)?;
            redirect = package.import_target(specifier, load, conditions)?;
            if redirect.starts_with("./") {
                return resolve_path(&normalize_path(&package.dir.join(redirect)));
            }
            &redirect
        } else {
            specifier
        };
        let (name, subpath) = package_name_and_subpath(specifier)?;
        let package = self
            .package_by_name(&name)
            .or_else(|| self.self_referencing_package(&name, importing_file))?;
        if let Some(importer) = importing_file.filter(|_| load.loads_types(conditions)) {
            if let Some(result) =
                self.type_versions
                    .targets(package, importer, subpath.as_deref(), true, &mut resolve_path)
            {
                return result.certain;
            }
        }
        let base = match subpath {
            Some(subpath) => package.subpath_base_for_load(&subpath, load, conditions)?,
            None if use_candidate_root => package.root_candidate_base_for_load(load, conditions)?,
            None => return package.resolve_root_for_load(load, conditions, resolve_path),
        };
        resolve_path(&base)
    }
}


