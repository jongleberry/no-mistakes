fn exported_patch<'a>(
    mut api: &'a str,
    mut source: &'a Path,
    modules: &'a Modules,
    names: &'a BTreeMap<PathBuf, Names>,
    facts: &'a LangFactMap,
) -> bool {
    let mut seen = BTreeSet::new();
    while let Some((module, name)) = api.rsplit_once('.') {
        if matches!(api, "unittest.mock.patch" | "mock.patch") {
            return true;
        }
        let Some(provider) = imported_file(facts, modules, names, source, module) else {
            break;
        };
        if !seen.insert((provider, name)) {
            break;
        }
        let Some((provider, scope)) = visible_provider(modules, names, provider, name) else {
            break;
        };
        let Some(alias) = scope.aliases.get(name) else {
            break;
        };
        if scope
            .alias_guards
            .get(name)
            .is_some_and(|guards| !visible_guards(guards, modules, names, provider))
        {
            break;
        }
        api = alias;
        source = provider;
    }
    false
}

fn visible_provider<'a>(
    modules: &Modules,
    names: &'a BTreeMap<PathBuf, Names>,
    provider: &'a Path,
    name: &str,
) -> Option<(&'a PathBuf, &'a Names)> {
    let (provider, scope) = names.get_key_value(provider)?;
    let start = scope.bound.get(name).copied().unwrap_or_default();
    let later_imports = scope.stars.get(start..)?;
    Some(star_alias(modules, names, provider, name, later_imports)?.unwrap_or((provider, scope)))
}

fn bound_receiver<'a>(
    path: &Path,
    offset: u32,
    names: &'a BTreeMap<PathBuf, Names>,
) -> Option<(&'a Path, &'a str)> {
    let (path, scope) = names.get_key_value(path)?;
    let marker = scope.flow.values.get(&offset)?;
    Some((path, marker))
}

fn returned_receiver<'a>(
    name: &str,
    path: &Path,
    fixtures: &FixtureFiles,
    names: &'a BTreeMap<PathBuf, Names>,
) -> Option<(&'a Path, &'a str)> {
    let offset = fixtures.get(path)?.receivers.returns.get(name)?;
    bound_receiver(path, *offset, names)
}

// Resolve a method's first parameter against its own class before walking bases.
// A local assignment to an unrelated object masks an inherited receiver.
fn attribute_source<'a>(
    id: &str,
    source: &'a Path,
    fixtures: &FixtureFiles,
    facts: &LangFactMap,
    modules: &Modules,
    names: &'a BTreeMap<PathBuf, Names>,
) -> Option<(&'a Path, &'a str)> {
    let (receiver, attr) = id.split_once('.')?;
    let class = fixtures.get(source)?.receivers.methods.get(receiver)?;
    let mut pending = vec![(source, class.clone())];
    let mut seen = BTreeSet::new();
    while let Some((path, class)) = pending.pop() {
        if !seen.insert((path, class.clone())) {
            continue;
        }
        let Some(info) = fixtures
            .get(path)
            .and_then(|f| f.receivers.classes.get(&class))
        else {
            continue;
        };
        if let Some(marker) = info.attributes.get(attr) {
            return bound_receiver(path, *marker, names);
        }
        for base in info.bases.iter().rev() {
            if let Some((provider, original)) = imported_fixture(path, base, facts, modules, names)
            {
                if let Some((provider, _)) = names.get_key_value(&provider) {
                    pending.push((provider.as_path(), original));
                }
            } else {
                pending.push((path, base.clone()));
            }
        }
    }
    None
}
