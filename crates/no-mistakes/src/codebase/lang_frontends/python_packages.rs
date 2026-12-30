fn regular_packages(files: &[PathBuf]) -> FxHashSet<&Path> {
    files
        .iter()
        .filter(|path| path.ends_with("__init__.py"))
        .filter_map(|path| path.parent())
        .collect()
}

fn packages(
    root: &Path,
    dirs: &[PathBuf],
    names: &[String],
    regular: &FxHashSet<&Path>,
    absolute: &FxHashSet<String>,
    facts: &mut LangFactMap,
) -> Vec<Package> {
    let mut packages: Vec<Package> = dirs
        .iter()
        .zip(names)
        .map(|(dir, name)| {
            let mut roots = vec![(root.to_path_buf(), false)];
            let mut top = dir.as_path();
            if !regular.contains(dir.as_path()) {
                roots.push((dir.clone(), true));
                let src = dir.join("src");
                if !regular.contains(src.as_path()) {
                    roots.push((src, true));
                }
            }
            while let Some(parent) = top.parent().filter(|parent| regular.contains(parent)) {
                top = parent;
            }
            if let Some(parent) = top.parent().filter(|_| dir != root) {
                roots.push((parent.to_path_buf(), false));
            }
            Package {
                name: name.trim_end_matches('/').to_string(),
                dir: dir.clone(),
                roots,
            }
        })
        .collect();
    // A folder imported by its own name is a package, not an import root for
    // its files, even without an `__init__.py`. A relative import says nothing.
    let mut by_folder: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
    for (index, dir) in dirs.iter().enumerate() {
        if let Some(folder) = dir.file_name().and_then(|name| name.to_str()) {
            by_folder.entry(folder).or_default().push(index);
        }
    }
    for import in absolute {
        let Some((folder, _)) = import.split_once('.') else {
            continue;
        };
        for &index in by_folder.get(folder).into_iter().flatten() {
            let dir = &dirs[index];
            let target = dir
                .parent()
                .and_then(|parent| locate(facts, parent, import));
            if target.is_some_and(|path| path.starts_with(dir)) {
                for (_, modules) in packages[index].roots.iter_mut().filter(|(r, _)| r == dir) {
                    *modules = false;
                }
            }
        }
    }
    for package in &packages {
        let paths = package.roots.iter().map(|(dir, _)| dir.clone());
        facts
            .import_roots
            .insert(package.name.clone(), paths.collect());
    }
    packages
}

impl Package {
    // The repository prefilter can also match unrelated services. A missing
    // patch needs a top-level name on this importer's path.
    fn local_patch(
        &self,
        facts: &LangFactMap,
        folders: &FxHashSet<(&str, &Path)>,
        name: &str,
    ) -> bool {
        let top = name.split('.').next().unwrap_or_default();
        !self.find(facts, top, true).is_empty()
            || self
                .roots
                .iter()
                .any(|(dir, _)| folders.contains(&(self.name.as_str(), dir.join(top).as_path())))
    }

    /// The package's files that `import` can name. Another package's top-level
    /// modules are left out: `import redis` there means the library.
    pub(super) fn find<'a>(
        &self,
        facts: &'a LangFactMap,
        import: &str,
        own: bool,
    ) -> BTreeSet<&'a PathBuf> {
        self.roots
            .iter()
            .filter_map(|(dir, modules)| {
                locate(facts, dir, import)
                    .filter(|path| own && *modules || !is_module(import, path))
            })
            .filter(|path| facts.files[*path].package.as_ref() == Some(&self.name))
            .collect()
    }
}

fn is_module(import: &str, path: &Path) -> bool {
    !import.contains('.') && !path.ends_with("__init__.py")
}

pub(super) fn locate<'a>(facts: &'a LangFactMap, dir: &Path, import: &str) -> Option<&'a PathBuf> {
    let base = import.split('.').fold(dir.to_path_buf(), |mut path, part| {
        path.push(part);
        path
    });
    [base.join("__init__.py"), base.with_extension("py")]
        .iter()
        .find_map(|path| facts.files.get_key_value(path))
        .map(|(path, _)| path)
}

// Namespace packages need no initializer. An unrelated service cannot establish locality.
fn namespace_folders<'a>(
    root: &Path,
    files: impl Iterator<Item = &'a super::super::facts::LangFileFacts>,
) -> FxHashSet<(&'a str, &'a Path)> {
    let mut folders = FxHashSet::default();
    for file in files {
        if let Some(package) = file.package.as_deref() {
            for dir in file.path.ancestors().skip(1) {
                if dir == root || !folders.insert((package, dir)) {
                    break;
                }
            }
        }
    }
    folders
}
