// Resolve a facade in its own import context. Cycles and local lookalikes
// do not establish that the call reaches Django.
pub(super) fn command_calls(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
) -> BTreeMap<PathBuf, super::django::Calls> {
    let mut calls = BTreeMap::<PathBuf, super::django::Calls>::new();
    let has_facades = names.values().any(|scope| {
        scope
            .aliases
            .values()
            .any(|alias| alias == super::django::CALL_COMMAND)
    });
    for (path, scope) in names.iter() {
        for (api, name) in &scope.django.candidates {
            if api == super::django::CALL_COMMAND {
                calls
                    .entry(path.clone())
                    .or_default()
                    .record_command(name.clone());
                continue;
            }
            if !has_facades {
                continue;
            }
            let mut from = path;
            let mut target = api.as_str();
            let mut seen = BTreeSet::new();
            while let Some((module, member)) = target.rsplit_once('.') {
                let Some(provider) = imported_file(facts, modules, names, from, module) else {
                    break;
                };
                let Some(alias) = names
                    .get(provider)
                    .and_then(|scope| scope.aliases.get(member))
                else {
                    break;
                };
                if alias == super::django::CALL_COMMAND {
                    calls
                        .entry(path.clone())
                        .or_default()
                        .record_command(name.clone());
                    break;
                }
                if !seen.insert((provider, member)) {
                    break;
                }
                from = provider;
                target = alias;
            }
        }
    }
    calls
}
