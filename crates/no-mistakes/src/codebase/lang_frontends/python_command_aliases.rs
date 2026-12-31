// Resolve a facade in its own import context. Cycles and local lookalikes
// do not establish that the call reaches Django.
pub(super) fn command_calls(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
) -> BTreeMap<PathBuf, super::django::Calls> {
    let mut calls = BTreeMap::<PathBuf, super::django::Calls>::new();
    let has_facades = names.values().any(|scope| {
        scope.aliases.values().any(|alias| {
            matches!(
                alias.as_str(),
                super::django::CALL_COMMAND | "django.core.management"
            )
        })
    });
    for (path, scope) in names {
        for (api, name) in &scope.django.candidates {
            let (from, target) = if api == "call_command" {
                if scope.bound.contains_key(api) {
                    continue;
                }
                match star_alias(modules, names, path, api, &scope.stars) {
                    None => {
                        // A missing provider can hide a caller alongside known callers.
                        calls.entry(path.clone()).or_default().record_command(None);
                        continue;
                    }
                    Some(None) => continue,
                    Some(Some((owner, provider))) => {
                        let Some(alias) = provider.aliases.get(api) else {
                            continue;
                        };
                        (owner, alias)
                    }
                }
            } else {
                (path, api)
            };
            if target == super::django::CALL_COMMAND
                || (has_facades && command_alias(facts, names, modules, from, target).is_some())
            {
                calls
                    .entry(path.clone())
                    .or_default()
                    .record_command(name.clone());
            }
        }
    }
    calls
}

fn command_alias<'a>(
    facts: &'a LangFactMap,
    names: &'a BTreeMap<PathBuf, Names>,
    modules: &'a Modules,
    mut from: &'a Path,
    mut target: &'a str,
) -> Option<()> {
    let mut seen = BTreeSet::new();
    let mut expected = super::django::CALL_COMMAND;
    loop {
        let (module, member) = target.rsplit_once('.')?;
        let (provider, member) =
            if let Some(file) = imported_file(facts, modules, names, from, module) {
                (file, member)
            } else if expected == super::django::CALL_COMMAND && member == "call_command" {
                // The module itself can be a re-export of Django's management API.
                expected = "django.core.management";
                let (parent, child) = module.rsplit_once('.')?;
                (imported_file(facts, modules, names, from, parent)?, child)
            } else {
                return None;
            };
        let (owner, scope) = visible_provider(modules, names, provider, member)?;
        if !seen.insert((owner, member)) {
            return None;
        }
        from = owner;
        target = scope.aliases.get(member)?;
        if target == expected {
            return Some(());
        }
    }
}
