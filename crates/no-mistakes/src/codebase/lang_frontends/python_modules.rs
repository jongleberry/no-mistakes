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

struct Attribute {
    local: String,
    stars: Vec<String>,
    fallback: Option<String>,
    suffix: String,
    name: String,
    line: u32,
}

impl Attribute {
    // Resolve against the stars visible at the use, before falling back to
    // the lexical alias. A non-module export also shadows that alias.
    fn resolve<'a>(
        &'a self,
        facts: &LangFactMap,
        modules: &Modules,
        names: &'a BTreeMap<PathBuf, Names>,
        source: &'a PathBuf,
    ) -> Option<(&'a PathBuf, &'a String, String, u32)> {
        for star in self.stars.iter().rev() {
            let Some((path, scope)) = imported_file(facts, modules, names, source, star)
                .and_then(|path| names.get_key_value(path))
            else {
                continue;
            };
            if !scope.exports.includes(&self.local)? {
                continue;
            }
            if scope.uncertain.contains(&self.local) || scope.uncertain.contains("*") {
                return None;
            }
            if scope.bound.contains_key(&self.local) {
                let alias = scope.aliases.get(&self.local)?;
                return Some((path, &self.name, alias.clone() + &self.suffix, self.line));
            }
        }
        Some((source, &self.name, self.fallback.clone()?, self.line))
    }
}
