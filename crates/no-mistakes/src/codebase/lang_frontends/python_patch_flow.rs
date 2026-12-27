// Index argument transfers separately from file dependencies. A parameter
// becomes a receiver only along a path from a verified pytest binding.
#[derive(Default)]
struct PatchFlow {
    parameters: BTreeMap<usize, Vec<(String, String)>>,
    transfers: Vec<Transfer>,
    nested: BTreeMap<String, usize>,
}

struct Transfer {
    argument: StringTarget,
    callee: String,
    position: Option<usize>,
    keyword: Option<String>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Direct,
    Monkey,
    Parameter(String),
    Imported(String),
}

pub(super) type Receivers<'a> = BTreeSet<(&'a Path, &'a str)>;

pub(super) fn receivers<'a>(
    facts: &LangFactMap,
    modules: &Modules,
    names: &'a BTreeMap<PathBuf, Names>,
) -> Receivers<'a> {
    let mut pending = Vec::new();
    let mut forwarding = BTreeMap::<_, Vec<_>>::new();
    for (source, scope) in names {
        for call in &scope.flow.transfers {
            if !call.argument.unshadowed(modules, names, source) {
                continue;
            }
            let (path, name) = match call.callee.rsplit_once('.') {
                Some((module, name)) => {
                    let Some(path) = imported_file(facts, modules, names, source, module)
                        .and_then(|path| names.get_key_value(path))
                    else {
                        continue;
                    };
                    (path.0, name)
                }
                None => (source, call.callee.as_str()),
            };
            let provider = &names[path];
            let Some(params) = provider
                .functions
                .get(name)
                .or_else(|| provider.flow.nested.get(name))
                .and_then(|id| provider.flow.parameters.get(id))
            else {
                continue;
            };
            let parameter = match &call.keyword {
                Some(key) => params.iter().find(|(name, _)| name == key),
                None => call.position.and_then(|i| params.get(i)),
            };
            let Some((_, marker)) = parameter else {
                continue;
            };
            let destination = (path.as_path(), marker.as_str());
            if let Origin::Parameter(id) = &call.argument.origin {
                forwarding
                    .entry((source.as_path(), id.as_str()))
                    .or_default()
                    .push(destination);
            } else {
                pending.push(destination);
            }
        }
    }
    let mut active = Receivers::new();
    while let Some(receiver) = pending.pop() {
        if active.insert(receiver) {
            pending.extend(forwarding.remove(&receiver).unwrap_or_default());
        }
    }
    active
}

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
