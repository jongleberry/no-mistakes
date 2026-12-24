//! Every file each target compiles, whether or not the file holds a test.
use super::super::manifests::workspace_deps::RustManifestTarget;
use super::super::modules::Modules;
use crate::fx::{fx_set, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in super::super) struct Compiled {
    /// Files a library or binary builds.
    pub(in super::super) product: PathSet,
    /// File to the entries of the integration tests that build it.
    pub(in super::super) tests: FxHashMap<PathBuf, PathSet>,
}

impl Compiled {
    /// A library or binary builds its files even when Cargo does not test it,
    /// so those come from every target. Tests come from the walked `seeds`.
    pub(super) fn record(
        &mut self,
        targets: &[RustManifestTarget],
        seeds: &[(&Path, &'static str, String)],
        modules: &Modules<'_>,
    ) {
        let all = targets.iter().map(|t| (t.entry.as_path(), t.flag));
        for (entry, flag) in all.chain(seeds.iter().map(|(entry, flag, _)| (*entry, *flag))) {
            match flag {
                "--lib" | "--bin" => self.product.extend(built(entry, modules)),
                "--test" => {
                    for file in built(entry, modules) {
                        let entries = self.tests.entry(file).or_default();
                        entries.insert(entry.to_path_buf());
                    }
                }
                _ => {}
            }
        }
    }
}

fn built(entry: &Path, modules: &Modules<'_>) -> PathSet {
    let mut files = fx_set();
    let mut queue = vec![entry];
    while let Some(file) = queue.pop() {
        if files.insert(file.to_path_buf()) {
            queue.extend(modules.child_file_links(file).iter().map(|link| link.2));
            queue.extend(modules.includes_for_file(file).iter().map(|link| link.1));
        }
    }
    files
}
