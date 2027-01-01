use super::manifests::workspace_deps::{RustPackageMeta, WorkspaceDepGraph};
use super::manifests::Package;
use super::modules::Modules;
use super::{Edge, PathInterner, RustTestFacts};
use crate::fx::{fx_set, FxHashMap, PathSet};
mod walk;
use std::path::{Path, PathBuf};
pub(super) mod compiled;
mod fixtures;
pub(super) use super::literal_includes::FixtureInventory;
pub(crate) use fixtures::demand::DeferredFixtureReaders;
#[doc(hidden)]
pub use fixtures::demand::{materialize_rust_fixture_edges, RustFixtureSeeds};
mod libtest;
mod missing_includes;
mod targets;
pub use targets::RustTestModuleTarget;
use targets::{inferred_target_name, TargetWalkSeed};

struct TargetWalkOut<'a> {
    disabled: &'a mut FxHashMap<PathBuf, String>,
    harness_containers: &'a mut PathSet,
    test_module_targets: &'a mut FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
}

pub(super) fn collect_dep_aliases<'a>(
    workspace_deps: &WorkspaceDepGraph,
    crates: &FxHashMap<PathBuf, Package>,
    files: &'a PathSet,
) -> Vec<(PathBuf, String, &'a Path)> {
    let mut out = Vec::new();
    for (dir, meta) in &workspace_deps.packages {
        for (alias, target_dir) in &meta.dep_aliases {
            if let Some(lib_ref) = crates
                .get(target_dir)
                .and_then(|p| p.library.as_deref())
                .and_then(|p| files.get(p))
            {
                out.push((dir.clone(), alias.clone(), lib_ref.as_path()));
            }
        }
    }
    out
}

pub(super) fn populate(
    facts: &mut RustTestFacts,
    packages: &FxHashMap<PathBuf, Package>,
    modules: &Modules<'_>,
    inventory: Option<FixtureInventory<'_>>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    defer_fixtures: bool,
) {
    let parents = &mut facts.include_parents;
    for (p, c) in modules.includes() {
        parents.entry((*c).into()).or_default().push(p.file.into());
    }
    let Some(inventory) = inventory else { return };
    collect_test_module_targets(facts, packages, modules);
    facts
        .compiled
        .record_product_reads(modules, inventory.root, inventory.links);
    facts.record_stand_ins(modules);
    record_file_flags(facts, modules);
    for (file, _) in inventory.fragments {
        if !facts.compiled.product.contains(file) {
            facts.test_only_files.insert(file.clone());
        }
    }
    missing_includes::emit(facts, modules, inventory.files, edges, interner);
    facts.computed_fixture_readers = fixtures::emit_special_rust_edges(
        facts,
        modules,
        inventory,
        edges,
        interner,
        defer_fixtures,
    );
}

fn collect_test_module_targets(
    facts: &mut RustTestFacts,
    packages: &FxHashMap<PathBuf, Package>,
    modules: &Modules<'_>,
) {
    for (dir, meta) in &facts.workspace_deps.packages {
        let b = facts.target_owners.builds.remove(dir);
        facts.compiled.record_build(dir, meta, b);
        let mut seeds: Vec<(&Path, &'static str, String)> = Vec::new();
        let mut declared_tests = fx_set();
        for target in &meta.targets {
            if target.flag == "--test" {
                declared_tests.insert(target.entry.as_path());
            }
            if target.enabled {
                seeds.push((target.entry.as_path(), target.flag, target.name.clone()));
            }
        }
        if let Some(pkg) = packages.get(dir) {
            for &file in modules.inventory.keys() {
                if let Some(kind) = pkg.inferred_directory(file, dir) {
                    if kind == "tests" && declared_tests.contains(file) {
                        continue;
                    }
                    if let Some(name) = inferred_target_name(file, dir, kind) {
                        let flag = if kind == "tests" { "--test" } else { "--bin" };
                        seeds.push((file, flag, name));
                    }
                }
            }
        }
        facts.compiled.record(&meta.targets, &seeds, modules);
        let mut out = TargetWalkOut {
            disabled: &mut facts.disabled_features,
            harness_containers: &mut facts.harness_containers,
            test_module_targets: &mut facts.test_module_targets,
        };
        for (entry, flag, name) in &seeds {
            let seed = TargetWalkSeed {
                pkg_dir: dir,
                meta,
                entry,
                flag,
                name,
            };
            walk::walk_target(&mut out, seed, modules);
        }
    }
}

impl RustTestFacts {
    pub fn compiled_only_by_tests(&self, path: &Path) -> bool {
        let targets = self.test_module_targets.get(path);
        let targets = targets.map_or(&[][..], Vec::as_slice);
        let test_target = self.compiled.tests.contains_key(path)
            || targets
                .iter()
                .any(|t| matches!(t.target_flag, "--lib" | "--bin" | "--test"));
        path.extension().is_some_and(|ext| ext == "rs")
            && !self.compiled.product.contains(path)
            && !path
                .ancestors()
                .any(|read| self.compiled.product_reads.contains(read))
            && !self.build_consumers(path).next().is_some()
            && test_target
    }
}

fn record_file_flags(facts: &mut RustTestFacts, modules: &Modules<'_>) {
    for (&file, (_, parsed)) in &modules.inventory {
        if parsed.has_macro_def {
            facts.macro_def_files.insert(file.to_path_buf());
        }
        if parsed.has_macro_export {
            facts.macro_export_files.insert(file.to_path_buf());
        }
        let unresolved = parsed.unjudgeable_include || modules.unresolved_includes.contains(file);
        if unresolved {
            facts.unjudgeable_include_files.insert(file.to_path_buf());
        }
        // A test can consume opaque inputs through ordinary library code.
        if parsed.unresolved_fixture_read || parsed.unjudgeable_test_macro || unresolved {
            facts.unresolved_fixture_readers.insert(file.to_path_buf());
        }
        if parsed.unjudgeable_test_macro {
            facts.unjudgeable_test_macro_files.insert(file.into());
        }
    }
}
