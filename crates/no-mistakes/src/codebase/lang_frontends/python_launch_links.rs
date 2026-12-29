pub(super) fn link_launches(
    root: &Path,
    all_files: &[PathBuf],
    facts: &mut super::LangFactMap,
    bindings: &BTreeMap<PathBuf, super::Names>,
    packages: &[super::roots::Package],
    gaps: &mut Vec<(PathBuf, String)>,
) {
    let launch_dirs = |cwd: &Path| {
        let dirs = packages.iter().map(|package| package.dir.as_path());
        dirs.chain((!cwd.as_os_str().is_empty()).then_some(root))
    };
    let mut missing = BTreeMap::<PathBuf, Vec<(&PathBuf, String)>>::new();
    for (source, scope) in bindings {
        if scope.launches.is_empty() {
            continue;
        }
        let mut targets = std::collections::BTreeSet::new();
        for launch in &scope.launches {
            match launch {
                Launch::UnknownModule => gaps.push((source.clone(),
                    "Cannot resolve Python -m target. Use a literal dotted module name or run the package tests.".into())),
                Launch::Script(path, cwd) => {
                    let mut found = false;
                    for dir in launch_dirs(cwd) {
                        let candidate = normalize_path(&dir.join(cwd).join(path));
                        if facts.files.contains_key(&candidate) {
                            found = true;
                            targets.insert(candidate);
                        }
                    }
                    if !found && path.is_relative() {
                        missing.entry(normalize_path(path)).or_default()
                            .push((source, path.display().to_string()));
                    }
                }
                Launch::Module(name, cwd) => {
                    // A child may change cwd or PYTHONPATH. Keep every local
                    // match, including namespace packages with an entry point.
                    let main = format!("{name}.__main__");
                    let mut found = false;
                    for import in [name, &main] {
                        let configured = packages.iter().flat_map(|p| p.find(facts, import, true));
                        let working = launch_dirs(cwd)
                            .filter(|_| !cwd.as_os_str().is_empty())
                            .filter_map(|base| {
                                let dir = normalize_path(&base.join(cwd));
                                super::roots::locate(facts, &dir, import)
                            });
                        for path in configured.chain(working) {
                            found = true;
                            targets.insert(path.clone());
                            targets.extend(super::package_initializers(path, import)
                                .filter(|init| facts.files.contains_key(init)));
                        }
                    }
                    if !found {
                        let base: PathBuf = name.split('.').collect();
                        for suffix in [base.with_extension("py"), base.join("__main__.py"), base.join("__init__.py")] {
                            missing.entry(suffix).or_default().push((source, format!("-m {name}")));
                        }
                    }
                }
            }
        }
        targets.remove(source);
        let file = facts
            .files
            .get_mut(source)
            .expect("indexed Python launcher");
        targets.extend(std::mem::take(&mut file.resolved_imports));
        file.resolved_imports = targets.into_iter().collect();
    }
    // Check all unresolved names in one inventory pass. An unrelated
    // directory is evidence of a possible local launch, not an import root.
    if missing.is_empty() {
        return;
    }
    let mut local = std::collections::BTreeSet::new();
    for path in all_files
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "py"))
    {
        for parent in path
            .ancestors()
            .skip(1)
            .take_while(|dir| dir.starts_with(root))
        {
            let Some(matches) = missing.get(path.strip_prefix(parent).unwrap()) else {
                continue;
            };
            let advice = if facts.files.contains_key(path) {
                "Check the literal cwd or run the package tests.".to_owned()
            } else {
                let folder = crate::codebase::ts_source::relative_slash_path(root, parent);
                let folder = if parent == root { "." } else { &folder };
                format!("Add `{folder}` to `tests.python.packages`.")
            };
            for (source, target) in matches {
                local.insert((
                    (*source).clone(),
                    format!("Cannot resolve Python {target} from the configured roots. {advice}"),
                ));
            }
        }
    }
    gaps.extend(local);
}
