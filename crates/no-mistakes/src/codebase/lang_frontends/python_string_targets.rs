#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct StringTarget {
    pub(super) module: String,
    // Lexical binding and star imports visible at this call. Branch joins can
    // truncate the module list before linking.
    guard: Option<(String, String, Vec<String>)>,
}

impl StringTarget {
    pub(super) fn visible(
        &self,
        modules: &Modules,
        names: &BTreeMap<PathBuf, Names>,
        source: &Path,
    ) -> bool {
        let Some((local, binding, stars)) = &self.guard else {
            return true;
        };
        match star_alias(modules, names, source, local, stars) {
            Some(None) => true,
            Some(Some((_, provider))) => provider.aliases.get(local) == Some(binding),
            None => false,
        }
    }
}
