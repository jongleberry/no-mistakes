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

type Binding<'a> = (&'a Path, &'a str);

struct Lookup<'a, 'b> {
    orders: BTreeMap<Owner<'a>, Vec<Owner<'a>>>,
    names: &'a BTreeMap<PathBuf, Names>,
    fixtures: &'b FixtureFiles,
    facts: &'b LangFactMap,
    modules: &'b Modules,
}

impl<'a> Lookup<'a, '_> {
    fn values(&self, path: &Path, offsets: &[u32]) -> Vec<Binding<'a>> {
        let Some((path, scope)) = self.names.get_key_value(path) else {
            return vec![];
        };
        offsets
            .iter()
            .filter_map(|offset| Some((path.as_path(), scope.flow.values.get(offset)?.as_str())))
            .collect()
    }

    // An empty result still shadows outer scopes when the fixture returns
    // an ordinary object or has no return statement.
    fn fixture(&mut self, source: &'a Path, offset: u32, name: &str) -> Option<Vec<Binding<'a>>> {
        let providers = &self.fixtures.get(source)?.receivers;
        if let Some(class) = providers.parameters.get(&offset) {
            let skip = usize::from(providers.extensions.contains(&offset));
            for (path, owner) in self.classes(source, class).into_iter().skip(skip) {
                let info = &self.fixtures.get(path)?.receivers.classes[&owner];
                if let Some(offsets) = info.returns.get(name) {
                    return Some(self.values(path, offsets));
                }
            }
        }
        let (path, original) = super::super::pytest::fixture_provider(
            name,
            offset,
            |path| imported_fixture(path, name, self.facts, self.modules, self.names),
            source,
            self.fixtures,
            self.facts,
        )?;
        let offsets = self.fixtures.get(&path)?.receivers.returns.get(&original)?;
        Some(self.values(&path, offsets))
    }

    fn attributes(&mut self, source: &'a Path, id: &str) -> Vec<Binding<'a>> {
        let Some((receiver, attr)) = id.split_once('.') else {
            return vec![];
        };
        let Some(class) = self
            .fixtures
            .get(source)
            .and_then(|f| f.receivers.methods.get(receiver))
        else {
            return vec![];
        };
        let mut values = Vec::new();
        for (path, owner) in self.classes(source, class) {
            let info = &self.fixtures[path].receivers.classes[&owner];
            if let Some(offsets) = info.attributes.get(attr) {
                values.extend(self.values(path, offsets));
            }
        }
        values
    }
}

include!("python_patch_classes.rs");
