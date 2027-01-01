//! Check all consumers before relying on a snapshot of a mutable export.
use super::Shared;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::dependencies::extract::{ImportKind, ImportedBindingKind};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) type StaticFragments = FxHashMap<PathBuf, FxHashSet<String>>;

impl<R: FnMut(&str, &Path) -> Option<PathBuf>> Shared<'_, R> {
    pub(in super::super) fn static_append(&mut self, origin: &Path, local: &str) -> bool {
        if self.static_fragments.is_none() {
            self.static_fragments = Some(self.collect_static_fragments());
        }
        self.static_fragments
            .as_ref()
            .and_then(|map| map.get(origin))
            .is_some_and(|names| names.contains(local))
    }

    fn collect_static_fragments(&mut self) -> StaticFragments {
        let mut candidates = StaticFragments::default();
        let mut names = FxHashSet::default();
        for (path, file) in self.files {
            for (_, facts) in &file.postgres().embedded_sql {
                for name in &facts.static_fragments {
                    if facts
                        .exported_constants
                        .get(name)
                        .is_some_and(|value| value.fragment)
                    {
                        names.insert(name.as_str());
                        candidates
                            .entry(path.clone())
                            .or_default()
                            .insert(name.clone());
                    }
                }
            }
        }
        for (path, file) in self.files {
            for binding in &file.ts.imported_bindings {
                if binding.is_type_only {
                    continue;
                }
                if binding.kind == ImportedBindingKind::Namespace {
                    if let Some(target) = self.locator.target(&binding.specifier, path) {
                        candidates.remove(&target);
                    }
                } else if names.contains(binding.imported.as_str())
                    && !file
                        .postgres()
                        .embedded_sql
                        .iter()
                        .any(|(_, facts)| facts.static_fragments.contains(&binding.local))
                {
                    if let Some(target) = self.locator.target(&binding.specifier, path) {
                        if let Some(exports) = candidates.get_mut(&target) {
                            exports.remove(&binding.imported);
                        }
                    }
                }
            }
            // A barrel or runtime module object may expose any export.
            let forwarded = file
                .ts
                .exported_bindings
                .iter()
                .filter_map(|b| b.specifier.as_ref())
                .chain(&file.ts.star_reexport_specifiers)
                .chain(
                    file.ts
                        .imports
                        .iter()
                        .filter(|i| matches!(i.kind, ImportKind::Dynamic | ImportKind::Require))
                        .map(|i| &i.specifier),
                );
            for specifier in forwarded {
                if let Some(target) = self.locator.target(specifier, path) {
                    candidates.remove(&target);
                }
            }
        }
        candidates
    }
}
