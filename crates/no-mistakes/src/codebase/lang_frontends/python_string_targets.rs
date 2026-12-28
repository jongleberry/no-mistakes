type StarGuard = Vec<(String, String, Vec<String>)>;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct StringTarget {
    pub(super) value: String,
    // Lexical binding and star imports visible at this call. Branch joins can
    // truncate the module list before linking.
    origin: Origin,
    guards: Vec<StarGuard>,
}

struct MockArgs {
    index: usize,
    injected: Vec<Vec<StarGuard>>,
}

impl StringTarget {
    pub(super) fn missing_patch_module(
        &self,
        resolved: Option<&(String, PathBuf)>,
        names: &BTreeMap<PathBuf, Names>,
    ) -> bool {
        if matches!(self.origin, Origin::Direct) {
            return false;
        }
        let Some((prefix, path)) = resolved else {
            return true;
        };
        // A shorter package prefix can supply a class or other attribute.
        // Keep its initializer edge even when it cannot supply the child.
        let Some(child) = self
            .value
            .strip_prefix(prefix)
            .and_then(|s| s.strip_prefix('.'))
        else {
            return false;
        };
        path.ends_with("__init__.py")
            && names.get(path).is_some_and(|scope| {
                let name = child.split('.').next().unwrap_or_default();
                !scope.bound.contains_key(name)
                    && !scope.bound.contains_key("__getattr__")
                    && scope.stars.is_empty()
            })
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
                Origin::Parameter(id) => {
                    active.contains(&((source, id.as_str()), PatchReceiver::Monkey))
                }
                Origin::Mocker(id) => {
                    active.contains(&((source, id.as_str()), PatchReceiver::Mocker))
                }
                Origin::Imported(api) => exported_patch(api, source, modules, names, facts),
            }
    }

    fn unshadowed(
        &self,
        modules: &Modules,
        names: &BTreeMap<PathBuf, Names>,
        source: &Path,
    ) -> bool {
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

type FixtureFiles = BTreeMap<PathBuf, super::super::pytest::Fixtures>;
pub(super) type PythonScopes<'a, 'b> = (&'a BTreeMap<PathBuf, Names>, &'b FixtureFiles);

fn imported_fixture(
    source: &Path,
    local: &str,
    facts: &LangFactMap,
    modules: &Modules,
    names: &BTreeMap<PathBuf, Names>,
) -> Option<(PathBuf, String)> {
    let (module, name) = names.get(source)?.bindings.get(local)?;
    declaration(
        facts,
        names,
        modules,
        source,
        std::slice::from_ref(module),
        name,
        false,
    )
}

impl Names {
    fn patch_gaps(
        &self,
        source: &Path,
        modules: &Modules,
        names: &BTreeMap<PathBuf, Names>,
        facts: &LangFactMap,
        active: &Receivers<'_>,
        gaps: &mut Vec<(PathBuf, String)>,
    ) {
        for gap in &self.gaps {
            if gap.visible(modules, names, source, facts, active) {
                gaps.push((source.to_owned(), gap.value.clone()));
            }
        }
        for target in self.targets.iter().chain(&self.gaps) {
            let (id, kind, api) = match &target.origin {
                Origin::Parameter(id) => (id, PatchReceiver::MaybeMonkey, "monkeypatch"),
                Origin::Mocker(id) => (id, PatchReceiver::MaybeMocker, "mocker"),
                _ => continue,
            };
            if active.contains(&((source, id.as_str()), kind))
                && target.unshadowed(modules, names, source)
                && !target.visible(modules, names, source, facts, active)
            {
                gaps.push((source.to_owned(), format!("Cannot resolve possible {api} receiver. Return the fixture directly or run the package tests.")));
            }
        }
    }
}
