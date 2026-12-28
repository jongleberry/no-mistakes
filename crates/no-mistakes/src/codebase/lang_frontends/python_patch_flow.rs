// Index argument transfers separately from file dependencies. A parameter
// becomes a receiver only along a path from a verified pytest binding.
#[derive(Default)]
struct PatchFlow {
    fixtures: BTreeMap<String, (u32, String)>,
    parameters: BTreeMap<usize, Vec<(String, String)>>,
    transfers: Vec<Transfer>,
    // Bindings at the assignment, return or yield, before any subsequent rebinding.
    values: BTreeMap<u32, Vec<Returned>>,
    nested: BTreeMap<String, usize>,
}

struct Returned {
    marker: String,
    guards: Vec<StarGuard>,
    uncertain: bool,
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
        // Only patch calls and helper arguments consume receiver identities.
        // Returned parameters are resolved on demand in the caller's scope.
        let used = scope
            .targets
            .iter()
            .chain(&scope.gaps)
            .chain(scope.flow.transfers.iter().map(|call| &call.argument))
            .filter_map(|target| match &target.origin {
                Origin::Parameter(id) | Origin::Mocker(id) => Some(id),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        for marker in used {
            let Some((offset, name)) = scope.flow.fixtures.get(marker) else {
                continue;
            };
            let Some(file) = fixtures.get(source) else {
                continue;
            };
            let class = file.receivers.parameters.get(offset);
            let skip = usize::from(
                file.extensions.contains(offset) || file.receivers.extensions.contains(offset),
            );
            let context = lookup.context(source, class);
            let mut requests = vec![(name.as_str(), skip, false)];
            if !lookup.injected(source, *offset) {
                lookup.resolve(&context, &mut requests, (source, marker), &mut pending);
            }
        }
        for target in scope.targets.iter().chain(&scope.gaps) {
            let (Origin::Parameter(id) | Origin::Mocker(id)) = &target.origin else {
                continue;
            };
            let Some((receiver, attr)) = id.split_once('.') else {
                continue;
            };
            let Some(class) = fixtures
                .get(source)
                .and_then(|f| f.receivers.methods.get(receiver))
            else {
                continue;
            };
            let context = lookup.context(source, Some(class));
            let mut requests = Vec::new();
            lookup.attributes(&context, attr, &mut requests, (source, id), &mut pending);
            lookup.resolve(&context, &mut requests, (source, id), &mut pending);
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

include!("python_patch_providers.rs");
