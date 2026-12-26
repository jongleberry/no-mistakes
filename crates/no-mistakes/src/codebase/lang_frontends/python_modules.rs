fn imported_file<'a>(
    facts: &'a LangFactMap,
    modules: &'a Modules,
    names: &'a BTreeMap<PathBuf, Names>,
    mut from: &'a Path,
    mut module: &'a str,
) -> Option<&'a PathBuf> {
    let mut seen = BTreeSet::new();
    loop {
        if let Some(path) = modules.get(from)?.get(module) {
            return Some(path);
        }
        // A facade can itself import the module through another facade.
        let Some((parent, child)) = module.rsplit_once('.') else {
            break;
        };
        let Some(provider) = modules.get(from)?.get(parent) else {
            break;
        };
        let Some(alias) = names.get(provider)?.aliases.get(child) else {
            break;
        };
        if !seen.insert((provider, child)) {
            return None;
        }
        from = provider;
        module = alias;
    }
    // Only follow a package attribute when its initializer loads the child.
    if let Some((parent, child)) = module.rsplit_once('.') {
        if let Some(package) = modules
            .get(from)?
            .get(parent)
            .filter(|p| p.ends_with("__init__.py"))
        {
            let dir = package.parent()?.join(child);
            let file = dir.with_extension("py");
            let init = dir.join("__init__.py");
            return modules
                .get(package)?
                .values()
                .find(|p| **p == file || **p == init);
        }
    }
    if !module.contains('/') && !names.get(from)?.relative.contains(module) {
        return None;
    }
    // Relative imports in nested configured packages carry a path prefix.
    // These use the same exact index as import edges.
    let mut paths = facts
        .files_by_module
        .get(module)?
        .iter()
        .filter(|p| facts.files[*p].package == facts.files[from].package);
    let path = paths.next()?;
    paths.next().is_none().then_some(path)
}
