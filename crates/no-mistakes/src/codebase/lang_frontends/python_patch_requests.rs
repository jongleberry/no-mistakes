type Binding<'a> = (&'a Path, &'a str);

struct Lookup<'a, 'b> {
    orders: BTreeMap<Owner<'a>, std::sync::Arc<[Owner<'a>]>>,
    names: &'a BTreeMap<PathBuf, Names>,
    fixtures: &'b FixtureFiles,
    facts: &'b LangFactMap,
    modules: &'b Modules,
}

struct Context<'a> {
    source: &'a Path,
    classes: std::sync::Arc<[Owner<'a>]>,
}

// Name, number of inner definitions already consumed, diagnostic-only evidence.
type Request<'a> = (&'a str, usize, bool);
type Seeds<'a> = Vec<(Binding<'a>, PatchReceiver)>;

impl<'a> Lookup<'a, '_> {
    fn context(&mut self, source: &'a Path, class: Option<&String>) -> Context<'a> {
        Context {
            source,
            classes: class.map(|c| self.classes(source, c)).unwrap_or_default(),
        }
    }

    fn injected(&self, source: &Path, offset: u32) -> bool {
        self.names[source]
            .mock_args
            .get(&offset)
            .is_some_and(|args| {
                args.index
                    < args
                        .injected
                        .iter()
                        .filter(|guards| visible_guards(guards, self.modules, self.names, source))
                        .count()
            })
    }

    fn attributes(
        &self,
        context: &Context<'a>,
        attr: &str,
        requests: &mut Vec<Request<'a>>,
        target: Binding<'a>,
        pending: &mut Seeds<'a>,
    ) {
        for (path, owner) in context.classes.iter() {
            let providers = &self.fixtures[*path].receivers;
            let info = &providers.classes[owner];
            if let Some(offsets) = info.attributes.get(attr) {
                self.values(path, offsets, ("", 0, false), requests, target, pending);
            }
            for base in &info.bases {
                if let Some((provider, offsets)) = self.factory_values(path, base, attr, true) {
                    self.values(provider, offsets, ("", 0, true), requests, target, pending);
                }
            }
        }
    }

    // Resolve backwards from each consumer. Sharing a fixture's parameter
    // marker across consumers would leak one subclass's override into another.
    fn resolve(
        &self,
        context: &Context<'a>,
        requests: &mut Vec<Request<'a>>,
        target: Binding<'a>,
        pending: &mut Seeds<'a>,
    ) {
        let mut seen = BTreeSet::new();
        while let Some(request @ (name, mut skip, uncertain)) = requests.pop() {
            if !seen.insert(request) {
                continue;
            }
            let mut found = false;
            for (path, owner) in context.classes.iter() {
                let providers = &self.fixtures[*path].receivers;
                let info = &providers.classes[owner];
                if let Some(offsets) = info.returns.get(name) {
                    if skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    self.values(path, offsets, request, requests, target, pending);
                    found = true;
                    break;
                }
                if skip > 0 {
                    continue;
                }
                for base in &info.bases {
                    if let Some((provider, offsets)) = self.factory_values(path, base, name, false)
                    {
                        self.values(
                            provider,
                            offsets,
                            (name, request.1, true),
                            requests,
                            target,
                            pending,
                        );
                    }
                }
            }
            if found {
                continue;
            }
            if let Some((path, original)) = super::super::pytest::fixture_provider(
                name,
                skip,
                |path| imported_fixture(path, name, self.facts, self.modules, self.names),
                context.source,
                self.fixtures,
                self.facts,
            ) {
                if let Some(offsets) = self.fixtures[&path].receivers.returns.get(&original) {
                    self.values(&path, offsets, request, requests, target, pending);
                }
            } else if super::super::pytest::patch_fixture(name) {
                pending.push((target, kind(name == "monkeypatch", uncertain)));
            }
        }
    }

    fn values(
        &self,
        path: &Path,
        offsets: &[u32],
        (name, skip, uncertain): Request<'a>,
        requests: &mut Vec<Request<'a>>,
        target: Binding<'a>,
        pending: &mut Seeds<'a>,
    ) {
        let Some(scope) = self.names.get(path) else {
            return;
        };
        for value in offsets
            .iter()
            .filter_map(|o| scope.flow.values.get(o))
            .flatten()
        {
            if !visible_guards(&value.guards, self.modules, self.names, path) {
                continue;
            }
            let possible = uncertain || value.uncertain;
            if value.marker == "<context>" {
                pending.push((target, kind(true, possible)));
            } else if let Some((offset, dependency)) = scope.flow.fixtures.get(&value.marker) {
                if !self.injected(path, *offset) {
                    // Stored attributes have no return request to identify the
                    // storing fixture. Its same-name parameter still extends it.
                    let next = if dependency == name {
                        skip + 1
                    } else {
                        usize::from(
                            name.is_empty()
                                && self.fixtures[path].receivers.extensions.contains(offset),
                        )
                    };
                    requests.push((dependency, next, possible));
                }
            }
        }
    }
}

fn kind(monkey: bool, uncertain: bool) -> PatchReceiver {
    match (monkey, uncertain) {
        (true, true) => PatchReceiver::MaybeMonkey,
        (true, false) => PatchReceiver::Monkey,
        (false, true) => PatchReceiver::MaybeMocker,
        (false, false) => PatchReceiver::Mocker,
    }
}

include!("python_patch_classes.rs");
