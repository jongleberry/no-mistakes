use super::parse::{ParsedRustFile, RustUse};
use std::collections::{HashMap, HashSet};

/// Rust imports can start with a sibling import, even when that sibling
/// occurs later in the source. Expand only unambiguous lexical bindings.
pub(super) struct ImportPrefixes<'a> {
    by_name: HashMap<&'a str, Vec<&'a RustUse>>,
}

impl<'a> ImportPrefixes<'a> {
    pub(super) fn new(file: &'a ParsedRustFile) -> Self {
        let mut by_name: HashMap<&str, Vec<&RustUse>> = HashMap::new();
        for u in file.uses.iter().filter(|u| !u.is_glob) {
            if let Some(name) = u.alias.as_ref().or_else(|| u.segments.last()) {
                by_name.entry(name).or_default().push(u);
            }
        }
        Self { by_name }
    }

    pub(super) fn expand(&self, u: &RustUse) -> (Vec<String>, bool) {
        let mut conditional = u.is_cfg_gated;
        let mut path = u.segments.clone();
        let mut scope = &u.scope;
        let mut seen = HashSet::new();
        while let Some(name) = path.first() {
            if matches!(name.as_str(), "crate" | "self" | "super") || !seen.insert(name.clone()) {
                break;
            }
            let Some(bindings) = self.by_name.get(name.as_str()) else {
                break;
            };
            let visible = || {
                bindings.iter().copied().filter(|b| {
                    b.mod_path == u.mod_path
                        && scope.starts_with(&b.scope)
                        && (u.in_cfg_test || !b.in_cfg_test)
                })
            };
            let Some(depth) = visible().map(|b| b.scope.len()).max() else {
                break;
            };
            let mut candidates = visible().filter(|b| b.scope.len() == depth);
            let Some(binding) = candidates.next() else {
                break;
            };
            if candidates.next().is_some() || binding.segments.first() == Some(name) {
                break;
            }
            conditional |= binding.is_cfg_gated;
            scope = &binding.scope;
            path.splice(..1, binding.segments.iter().cloned());
        }
        (path, conditional)
    }
}
