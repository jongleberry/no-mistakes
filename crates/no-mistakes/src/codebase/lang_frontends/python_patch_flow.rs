// Index argument transfers separately from file dependencies. A parameter
// becomes a receiver only along a path from a verified pytest binding.
#[derive(Default)]
struct PatchFlow {
    fixtures: BTreeMap<String, (u32, String)>,
    parameters: BTreeMap<usize, Vec<(String, String)>>,
    transfers: Vec<Transfer>,
    nested: BTreeMap<String, usize>,
}

struct Transfer {
    argument: StringTarget,
    callee: String,
    callee_guards: Vec<StarGuard>,
    position: Option<usize>,
    keyword: Option<String>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Direct,
    Monkey,
    Parameter(String),
    Mocker(String),
    Imported(String),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PatchReceiver {
    Monkey,
    Mocker,
}

pub(super) type Receivers<'a> = BTreeSet<((&'a Path, &'a str), PatchReceiver)>;

pub(super) fn receivers<'a>(
    facts: &LangFactMap,
    modules: &Modules,
    names: &'a BTreeMap<PathBuf, Names>,
    fixtures: &FixtureFiles,
) -> Receivers<'a> {
    let mut pending = Vec::new();
    let mut forwarding = BTreeMap::<_, Vec<_>>::new();
    for (source, scope) in names {
        for (marker, (offset, name)) in &scope.flow.fixtures {
            if super::super::pytest::overrides_fixture(
                name,
                *offset,
                |path| imported_fixture(path, name, facts, modules, names),
                source,
                fixtures,
                facts,
            ) {
                continue;
            }
            if let Some(args) = scope.mock_args.get(offset) {
                let count = args
                    .injected
                    .iter()
                    .filter(|guards| visible_guards(guards, modules, names, source))
                    .count();
                if args.index < count {
                    continue;
                }
            }
            let kind = if name == "monkeypatch" {
                PatchReceiver::Monkey
            } else {
                PatchReceiver::Mocker
            };
            pending.push(((source.as_path(), marker.as_str()), kind));
        }
        for call in &scope.flow.transfers {
            if !call.argument.unshadowed(modules, names, source)
                || !visible_guards(&call.callee_guards, modules, names, source)
            {
                continue;
            }
            let Some(destination) = call.destination(facts, modules, names, source) else {
                continue;
            };
            if let Origin::Parameter(id) = &call.argument.origin {
                forwarding
                    .entry((source.as_path(), id.as_str()))
                    .or_default()
                    .push(destination);
            } else {
                pending.push((destination, PatchReceiver::Monkey));
            }
        }
    }
    let mut active = Receivers::new();
    while let Some((receiver, kind)) = pending.pop() {
        if active.insert((receiver, kind)) {
            pending.extend(
                forwarding
                    .get(&receiver)
                    .into_iter()
                    .flatten()
                    .map(|next| (*next, kind)),
            );
        }
    }
    active
}

impl Transfer {
    fn destination<'a>(
        &self,
        facts: &LangFactMap,
        modules: &Modules,
        names: &'a BTreeMap<PathBuf, Names>,
        source: &'a Path,
    ) -> Option<(&'a Path, &'a str)> {
        // Resolve imported helpers through the same re-exports as symbol references.
        let (path, provider, id) = if let Some((module, name)) = self.callee.rsplit_once('.') {
            let (target, original) = declaration(
                facts,
                names,
                modules,
                source,
                &[module.to_owned()],
                name,
                false,
            )?;
            let (path, scope) = names.get_key_value(&target)?;
            (path.as_path(), scope, scope.functions.get(&original)?)
        } else {
            let scope = names.get(source)?;
            let id = scope
                .functions
                .get(&self.callee)
                .or_else(|| scope.flow.nested.get(&self.callee))?;
            (source, scope, id)
        };
        let params = provider.flow.parameters.get(id)?;
        let (_, marker) = match &self.keyword {
            Some(key) => params.iter().find(|(name, _)| name == key),
            None => params.get(self.position?),
        }?;
        Some((path, marker))
    }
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
