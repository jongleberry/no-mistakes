// Index argument transfers separately from file dependencies. A parameter
// becomes a receiver only along a path from a verified pytest binding.
#[derive(Default)]
struct PatchFlow {
    fixtures: BTreeMap<String, (u32, String)>,
    parameters: BTreeMap<usize, Vec<(String, String)>>,
    transfers: Vec<Transfer>,
    // Bindings at the assignment, return or yield, before any subsequent rebinding.
    values: BTreeMap<u32, String>,
    uncertain: Vec<(String, String)>,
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
    MaybeMonkey,
    MaybeMocker,
}

pub(super) type Receivers<'a> = BTreeSet<((&'a Path, &'a str), PatchReceiver)>;

pub(super) fn receivers<'a>(
    facts: &LangFactMap,
    modules: &Modules,
    names: &'a BTreeMap<PathBuf, Names>,
    fixtures: &FixtureFiles,
) -> Receivers<'a> {
    let mut lookup = Lookup {
        orders: BTreeMap::new(),
        names,
        fixtures,
        facts,
        modules,
    };
    let mut pending = Vec::new();
    let mut forwarding = BTreeMap::<_, Vec<_>>::new();
    for (source, scope) in names {
        for (input, result) in &scope.flow.uncertain {
            forwarding
                .entry((source.as_path(), input.as_str()))
                .or_default()
                .push((source.as_path(), result.as_str()));
        }
        for (marker, (offset, name)) in &scope.flow.fixtures {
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
            if let Some(values) = lookup.fixture(source, *offset, name) {
                for from in values {
                    forwarding
                        .entry(from)
                        .or_default()
                        .push((source.as_path(), marker.as_str()));
                }
                continue;
            }
            if !super::super::pytest::patch_fixture(name) {
                continue;
            }
            let kind = if name == "monkeypatch" {
                PatchReceiver::Monkey
            } else {
                PatchReceiver::Mocker
            };
            pending.push(((source.as_path(), marker.as_str()), kind));
        }
        for target in scope.targets.iter().chain(&scope.gaps) {
            let (Origin::Parameter(id) | Origin::Mocker(id)) = &target.origin else {
                continue;
            };
            for from in lookup.attributes(source, id) {
                forwarding
                    .entry(from)
                    .or_default()
                    .push((source.as_path(), id.as_str()));
            }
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
        let kind = match kind {
            PatchReceiver::Monkey if receiver.1.starts_with("<unknown:") => {
                PatchReceiver::MaybeMonkey
            }
            PatchReceiver::Mocker if receiver.1.starts_with("<unknown:") => {
                PatchReceiver::MaybeMocker
            }
            other => other,
        };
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

include!("python_patch_providers.rs");
