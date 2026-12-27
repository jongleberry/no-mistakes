type StarGuard = Vec<(String, String, Vec<String>)>;

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct StringTarget {
    pub(super) value: String,
    // Lexical binding and star imports visible at this call. Branch joins can
    // truncate the module list before linking.
    monkey: bool,
    guards: Vec<StarGuard>,
}

impl StringTarget {
    pub(super) fn visible(
        &self,
        modules: &Modules,
        names: &BTreeMap<PathBuf, Names>,
        source: &Path,
    ) -> bool {
        self.guards.is_empty()
            || self.guards.iter().any(|path| {
                path.iter().all(|(local, binding, stars)| {
                    match star_alias(modules, names, source, local, stars) {
                        Some(None) => true,
                        Some(Some((_, provider))) => provider.aliases.get(local) == Some(binding),
                        None => false,
                    }
                })
            })
    }
}

impl Names {
    pub(super) fn uses_monkeypatch(&self) -> bool {
        self.targets
            .iter()
            .chain(&self.gaps)
            .any(|target| target.monkey)
    }

    pub(super) fn exclude_monkeypatch(&mut self) {
        self.targets.retain(|target| !target.monkey);
        self.gaps.retain(|target| !target.monkey);
    }
}
