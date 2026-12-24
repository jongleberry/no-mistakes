//! Every file each target compiles, whether or not the file holds a test.
use super::super::manifests::workspace_deps::RustManifestTarget;
use super::super::modules::Modules;
use crate::fx::{fx_set, FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in super::super) struct Compiled {
    /// Files a library or binary builds without `cfg(test)`.
    pub(in super::super) product: PathSet,
    /// File to the entries of the integration tests that build it.
    pub(in super::super) tests: FxHashMap<PathBuf, PathSet>,
}

impl Compiled {
    /// A library or binary builds its files even when Cargo does not test it,
    /// so every declared target counts, disabled tests included. `seeds` adds
    /// the inferred ones. What only tests compile is not a product file.
    pub(super) fn record(
        &mut self,
        targets: &[RustManifestTarget],
        seeds: &[(&Path, &'static str, String)],
        modules: &Modules<'_>,
    ) {
        let all = targets.iter().map(|t| (t.entry.as_path(), t.flag));
        for (entry, flag) in all.chain(seeds.iter().map(|(entry, flag, _)| (*entry, *flag))) {
            match flag {
                "--lib" | "--bin" => self.product.extend(built(entry, modules, false)),
                "--test" => {
                    for file in built(entry, modules, true) {
                        let entries = self.tests.entry(file).or_default();
                        entries.insert(entry.to_path_buf());
                    }
                }
                _ => {}
            }
        }
    }
}

/// The files `entry` compiles, with or without what only `cfg(test)` adds.
fn built(entry: &Path, modules: &Modules<'_>, with_tests: bool) -> PathSet {
    let mut files = fx_set();
    let mut queue = vec![entry];
    while let Some(file) = queue.pop() {
        let parsed = modules.inventory.get(file).map(|(_, parsed)| *parsed);
        if (!with_tests && parsed.is_some_and(|p| p.test_only)) || !files.insert(file.to_path_buf())
        {
            continue;
        }
        let kept: FxHashSet<(&[String], &str)> = parsed
            .into_iter()
            .flat_map(|p| &p.modules)
            .filter(|module| with_tests || !module.test_only)
            .map(|module| (module.scope.as_slice(), module.name.as_str()))
            .collect();
        let children = modules.child_file_links(file).iter();
        queue.extend(
            children
                .filter(|(scope, name, _)| kept.contains(&(scope.as_slice(), *name)))
                .map(|link| link.2),
        );
        let includes = modules.includes_for_file(file).iter();
        queue.extend(
            includes
                .filter(|(_, _, test_only)| with_tests || !test_only)
                .map(|link| link.1),
        );
    }
    files
}
