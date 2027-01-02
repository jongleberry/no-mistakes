//! Benchmark targets without `test = true` never run under `cargo test` or
//! `cargo nextest`. Identify files reachable exclusively from those targets so
//! they do not force fallback while preserving shared and tested files plus
//! exceptions for unreadable manifests and uncertain tests.
use super::super::manifests::Package;
use super::super::modules::Modules;
use super::super::owners::is_non_test_bench_target;
use super::super::{Edge, EdgeKind, RustTestFacts};
use super::compiled;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(super) fn collect(
    facts: &mut RustTestFacts,
    packages: &FxHashMap<PathBuf, Package>,
    modules: &Modules<'_>,
) {
    if !facts.failed_manifests.is_empty() || facts.has_failed_benchmark_reader() {
        facts.bench_only_files.clear();
        return;
    }
    let mut bench_files = std::mem::take(&mut facts.target_owners.bench_only_shared);
    let mut other_compiled: PathSet = facts.test_module_targets.keys().cloned().collect();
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
    bench_files.retain(|file| {
        !other_compiled.contains(file)
            && super::super::owners::find_owner(file, &facts.target_owners, packages)
                .is_none_or(|dir| !facts.build_input(dir, file))
    });
    facts.bench_only_files = bench_files;
}

/// Resolve exclusions once all readers are known. Missing includes use RustUse,
/// while ordinary RustUse edges also point back from a fragment to its parent.
pub(super) fn finish(facts: &mut RustTestFacts, missing: &[Edge], edges: &[Edge]) {
    let mut candidates = std::mem::take(&mut facts.bench_only_files);
    candidates.retain(|file| {
        !facts.compiled.product_reads_contains(file) && facts.build_consumers(file).next().is_none()
    });
    // A reader can itself be a benchmark file consumed by a test. Follow
    // chains to a fixed point without promoting cycles used only by benches.
    let mut reads: Vec<_> = edges
        .iter()
        .filter(|(_, _, kind)| *kind == EdgeKind::Resource)
        .filter_map(|(from, to, _)| Some((from.as_file()?, to.as_file()?)))
        .filter(|(_, target)| candidates.contains(*target))
        .collect();
    loop {
        let before = candidates.len();
        reads.retain(|&(reader, target)| {
            if candidates.contains(reader) {
                return candidates.contains(target);
            }
            if let Some(input) = candidates.take(target) {
                facts.non_bench_inputs.insert(input);
            }
            false
        });
        if before == candidates.len() {
            break;
        }
    }
    for (from, to, _) in missing {
        if let (Some(reader), Some(target)) = (from.as_file(), to.as_file()) {
            if !candidates.contains(reader) {
                candidates.remove(target);
                facts.non_bench_inputs.insert(target.into());
            }
        }
    }
    for file in &candidates {
        facts.macro_def_files.remove(file);
        facts.macro_export_files.remove(file);
        facts.unjudgeable_include_files.remove(file);
        facts.unresolved_fixture_readers.remove(file);
        facts.unjudgeable_test_macro_files.remove(file);
    }
    facts.bench_only_files = candidates;
    facts.check_dispatch();
}

impl RustTestFacts {
    /// True when `path` belongs only to non-test Cargo benchmark targets
    /// (`[[bench]]` or Cargo-discovered `benches/` without `test = true`) and
    /// no failed manifest, test target, test helper, library, or binary leaves
    /// benchmark readers unknown.
    pub fn is_bench_only(&self, path: &Path) -> bool {
        if !self.failed_manifests.is_empty()
            || self.has_failed_benchmark_reader()
            || self.non_bench_inputs.contains(path)
        {
            return false;
        }
        if self.bench_only_files.contains(path) {
            return true;
        }
        // A target still present in the ownership walk was excluded for a
        // reason, such as a module shared with an example. Only infer lost roots.
        !self.target_owners.files.contains_key(path) && self.deleted_bench_only_entry(path)
    }

    fn deleted_bench_only_entry(&self, path: &Path) -> bool {
        let Some(owner) = self.owner(path) else {
            return false;
        };
        if !is_non_test_bench_target(
            path,
            owner,
            &self.crates,
            &self.workspace_deps,
            self.failed_manifests.is_empty(),
        ) {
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
