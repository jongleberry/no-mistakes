use super::manifests::workspace_deps::{RustPackageMeta, WorkspaceDepGraph};
use super::manifests::Package;
use super::modules::Modules;
use super::{Edge, PathInterner, RustTestFacts};
use crate::fx::{fx_set, FxHashMap, PathSet};
mod walk;
use std::path::{Path, PathBuf};
mod benches;
pub(super) mod compiled;
mod fixture_suffixes;
mod fixtures;
pub(super) use super::literal_includes::FixtureInventory;
pub(crate) use fixtures::demand::DeferredFixtureReaders;
#[doc(hidden)]
pub use fixtures::demand::{materialize_rust_fixture_edges, RustFixtureSeeds};
mod libtest;
mod missing_includes;
mod targets;
mod test_only;
pub use targets::RustTestModuleTarget;
use targets::{inferred_target_name, TargetWalkSeed};

struct TargetWalkOut<'a> {
    failed: &'a PathSet,
    disabled: &'a mut FxHashMap<PathBuf, String>,
    harness_containers: &'a mut PathSet,
    test_module_targets: &'a mut FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
    unparsed_test_readers: &'a mut PathSet,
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
    facts.record_stand_ins(modules);
    benches::collect(facts, packages, modules);
    for (file, _) in inventory.fragments {
        if !facts.compiled.product.contains(file) {
            facts.test_only_files.insert(file.clone());
        }
    }
    let start = edges.len();
    missing_includes::emit(facts, modules, inventory.files, edges, interner);
    let resources = edges.len();
    facts.computed_fixture_readers = fixtures::emit_special_rust_edges(
        facts,
        modules,
        inventory,
        edges,
        interner,
        defer_fixtures,
    );
    record_file_flags(facts, modules);
    let missing = &edges[start..resources];
    if let Some(deferred) = &mut facts.deferred_fixture_readers {
        deferred.missing.extend_from_slice(missing);
    } else {
        benches::finish(facts, missing, &edges[resources..]);
    }
    for (parent, child) in modules.test_only_attachments() {
        let edge = (
            super::NodeId::file_in(interner, child),
            super::NodeId::file_in(interner, parent),
            super::EdgeKind::RustUse,
        );
        // Only names link a testless replacement to the product. Deferred
        // dispatch can still widen its filter to run the whole target.
        if facts.stands_in(child) && facts.runs_no_test(child) {
            if let Some(deferred) = &mut facts.deferred_fixture_readers {
                deferred.stand_ins.push(edge);
            }
        } else {
            edges.push(edge);
        }
    }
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
            // Cargo builds a discovered target even when it does not parse here.
            let parsed = modules.inventory.keys().copied();
            for file in parsed.chain(facts.failed.iter().map(PathBuf::as_path)) {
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
            failed: &facts.failed,
            disabled: &mut facts.disabled_features,
            harness_containers: &mut facts.harness_containers,
            test_module_targets: &mut facts.test_module_targets,
            unparsed_test_readers: &mut facts.unparsed_test_readers,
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
