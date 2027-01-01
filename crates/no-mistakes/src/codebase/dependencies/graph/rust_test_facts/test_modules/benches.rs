//! Benchmark targets without `test = true` never run under `cargo test` or
//! `cargo nextest`. Identify files reachable exclusively from those targets so
//! they stop forcing fallback while preserving shared, tested, and unreadable
//! manifest exceptions.
use super::super::manifests::Package;
use super::super::modules::Modules;
use super::super::{Edge, EdgeKind, RustTestFacts};
use super::compiled;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(super) fn collect(
    facts: &mut RustTestFacts,
    packages: &FxHashMap<PathBuf, Package>,
    modules: &Modules<'_>,
) {
    if !facts.failed_manifests.is_empty() {
        facts.bench_only_files.clear();
        return;
    }
    let mut bench_files = facts.target_owners.bench_only_shared.clone();
    let mut other_compiled = facts.target_owners.build_files();
    other_compiled.extend(facts.test_module_targets.keys().cloned());
    other_compiled.extend(facts.doctests.inputs.keys().cloned());
    for (dir, pkg) in packages {
        for entry in &pkg.non_test_bench_entries {
            if !pkg.tested_bench_entries.contains(entry) {
                bench_files.extend(compiled::built(entry, modules, true));
            }
        }
        for entry in &pkg.non_test_example_entries {
            other_compiled.extend(compiled::built(entry, modules, true));
        }
        if let Some(meta) = facts.workspace_deps.packages.get(dir) {
            for target in &meta.targets {
                other_compiled.extend(compiled::built(&target.entry, modules, true));
            }
            if let Some(script) = &meta.build_script {
                other_compiled.extend(compiled::built(script, modules, true));
            }
        }
    }
    for (&file, &(owner, _)) in &modules.inventory {
        let Some(pkg) = packages.get(owner) else {
            continue;
        };
        match pkg.inferred_directory(file, owner) {
            Some("benches") if !pkg.tested_bench_entries.contains(file) => {
                bench_files.extend(compiled::built(file, modules, true));
            }
            Some("tests" | "src/bin" | "examples") => {
                other_compiled.extend(compiled::built(file, modules, true));
            }
            _ => {}
        }
    }
    bench_files.retain(|file| !other_compiled.contains(file));
    facts.bench_only_files = bench_files;
}

pub(super) fn prune_non_bench_readers(facts: &mut RustTestFacts, edges: &[Edge]) {
    if facts.bench_only_files.is_empty() {
        return;
    }
    let mut read_by_other = PathSet::default();
    for (from, to, kind) in edges {
        if *kind == EdgeKind::Resource {
            if let (Some(reader), Some(target)) = (from.as_file(), to.as_file()) {
                if !facts.bench_only_files.contains(reader) {
                    read_by_other.insert(target.to_path_buf());
                }
            }
        }
    }
    let remove: Vec<PathBuf> = facts
        .bench_only_files
        .iter()
        .filter(|file| {
            read_by_other.contains(*file)
                || facts.compiled.product_reads_contains(file)
                || facts.build_consumers(file).next().is_some()
                || facts
                    .owner(file)
                    .is_some_and(|dir| facts.build_input(dir, file))
        })
        .cloned()
        .collect();
    for file in remove {
        facts.bench_only_files.remove(&file);
    }
}

impl RustTestFacts {
    /// True when `path` belongs only to non-test Cargo benchmark targets
    /// (`[[bench]]` or Cargo-discovered `benches/` without `test = true`) and
    /// all workspace manifests parsed cleanly.
    pub fn is_bench_only(&self, path: &Path) -> bool {
        if !self.failed_manifests.is_empty() {
            return false;
        }
        if self.bench_only_files.contains(path) {
            return true;
        }
        self.deleted_bench_only_entry(path)
    }

    fn deleted_bench_only_entry(&self, path: &Path) -> bool {
        let Some(owner) = self.owner(path) else {
            return false;
        };
        let Some(pkg) = self.crates.get(owner) else {
            return false;
        };
        if !pkg.is_non_test_bench_root(path, owner) {
            return false;
        }
        if self.workspace_deps.packages.get(owner).is_some_and(|meta| {
            meta.targets.iter().any(|target| target.entry == path)
                || meta.build_script.as_deref() == Some(path)
        }) {
            return false;
        }
        !self.compiled.product.contains(path)
            && !self.compiled.tests.contains_key(path)
            && !self.compiled.product_reads_contains(path)
            && !self.doctests.inputs.contains_key(path)
            && self.build_consumers(path).next().is_none()
            && !self.build_input(owner, path)
    }
}
