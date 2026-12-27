type StarGuard = Vec<(String, String, Vec<String>)>;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct StringTarget {
    pub(super) value: String,
    // Lexical binding and star imports visible at this call. Branch joins can
    // truncate the module list before linking.
    origin: Origin,
    fixture: Option<u32>,
    guards: Vec<StarGuard>,
}

struct MockArgs {
    index: usize,
    injected: Vec<Vec<StarGuard>>,
}

impl StringTarget {
    pub(super) fn needs_patch_module(&self) -> bool {
        !matches!(self.origin, Origin::Direct)
    }

    pub(super) fn visible(
        &self,
        modules: &Modules,
        names: &BTreeMap<PathBuf, Names>,
        source: &Path,
        facts: &LangFactMap,
        active: &Receivers<'_>,
    ) -> bool {
        self.unshadowed(modules, names, source)
            && match &self.origin {
                Origin::Direct | Origin::Monkey => true,
                Origin::Parameter(id) => active.contains(&(source, id.as_str())),
                Origin::Imported(api) => exported_patch(api, source, modules, names, facts),
            }
    }

    fn unshadowed(
        &self,
        modules: &Modules,
        names: &BTreeMap<PathBuf, Names>,
        source: &Path,
    ) -> bool {
        if let Some(args) = self
            .fixture
            .and_then(|id| names.get(source)?.mock_args.get(&id))
        {
            let count = args
                .injected
                .iter()
                .filter(|guards| visible_guards(guards, modules, names, source))
                .count();
            if args.index < count {
                return false;
            }
        }
        visible_guards(&self.guards, modules, names, source)
    }
}

fn visible_guards(
    guards: &[StarGuard],
    modules: &Modules,
    names: &BTreeMap<PathBuf, Names>,
    source: &Path,
) -> bool {
    guards.is_empty()
        || guards.iter().any(|path| {
            path.iter().all(|(local, binding, stars)| {
                match star_alias(modules, names, source, local, stars) {
                    Some(None) => true,
                    Some(Some((_, provider))) => provider.aliases.get(local) == Some(binding),
                    None => false,
                }
            })
        })
}

impl Names {
    pub(super) fn uses_monkeypatch(&self) -> bool {
        self.targets
            .iter()
            .chain(&self.gaps)
            .chain(self.flow.transfers.iter().map(|call| &call.argument))
            .any(|target| target.fixture.is_some())
    }

    pub(super) fn exclude_monkeypatch(&mut self) {
        self.targets.retain(|target| target.fixture.is_none());
        self.flow
            .transfers
            .retain(|call| call.argument.fixture.is_none());
        self.gaps.retain(|target| target.fixture.is_none());
    }
}
