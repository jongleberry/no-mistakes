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

include!("python_patch_requests.rs");
