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
        let scope = names.get(provider)?;
        let start = scope.bound.get(child).copied().unwrap_or_default();
        let (provider, alias) =
            match star_alias(modules, names, provider, child, scope.stars.get(start..)?)? {
                Some(binding) => binding,
                None => {
                    let Some(alias) = scope.aliases.get(child) else {
                        break;
                    };
                    (provider, alias)
                }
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
        modules: &Modules,
        names: &'a BTreeMap<PathBuf, Names>,
        source: &'a PathBuf,
    ) -> Option<(&'a PathBuf, &'a String, String, u32)> {
        let (path, module) = match star_alias(modules, names, source, &self.local, &self.stars)? {
            Some((path, alias)) => (path, alias.clone() + &self.suffix),
            None => (source, self.fallback.clone()?),
        };
        Some((path, &self.name, module, self.line))
    }
}

// Outer None means the provider is unknown. Only a known absence permits fallback.
fn star_alias<'a>(
    modules: &Modules,
    names: &'a BTreeMap<PathBuf, Names>,
    source: &'a Path,
    local: &str,
    stars: &'a [String],
) -> Option<Option<(&'a PathBuf, &'a String)>> {
    enum Step<'a> {
        Star(&'a Path, &'a str),
        Binding(&'a PathBuf, &'a Names),
    }
    let mut seen = BTreeSet::new();
    let mut pending: Vec<_> = stars.iter().map(|s| Step::Star(source, s)).collect();
    while let Some(step) = pending.pop() {
        let (from, star) = match step {
            Step::Star(from, star) => (from, star),
            Step::Binding(path, scope) => {
                return Some(Some((path, scope.aliases.get(local)?)));
            }
        };
        // The gap is reported by exports::gaps. A lexical alias alone
        // cannot prove the identity of a potentially overwritten module.
        let (path, scope) = modules
            .get(from)?
            .get(star)
            .and_then(|path| names.get_key_value(path))?;
        if !seen.insert(path) || !scope.exports.includes(local)? {
            continue;
        }
        if scope.uncertain.contains(local) || scope.uncertain.contains("*") {
            return None;
        }
        let binding_index = scope.bound.get(local);
        if binding_index.is_some() {
            pending.push(Step::Binding(path, scope));
        }
        pending.extend(
            scope
                .stars
                .get(binding_index.copied().unwrap_or_default()..)?
                .iter()
                .map(|star| Step::Star(path, star)),
        );
    }
    Some(None)
}

fn nested_class(
    facts: &LangFactMap,
    modules: &Modules,
    names: &BTreeMap<PathBuf, Names>,
    from: &Path,
    module: &str,
    name: &str,
) -> Option<(PathBuf, String)> {
    for (index, _) in module.rmatch_indices('.') {
        let Some(path) = imported_file(facts, modules, names, from, &module[..index]) else {
            continue;
        };
        let scope = names.get(path)?;
        let class = &module[index + 1..];
        let outer = class.split('.').next()?;
        return (scope.declared.contains(outer)
            && scope.nested.contains(&format!("{class}.{name}")))
        .then(|| (path.clone(), name.to_owned()));
    }
    None
}
