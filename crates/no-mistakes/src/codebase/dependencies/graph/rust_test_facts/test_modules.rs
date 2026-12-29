use super::manifests::workspace_deps::{RustPackageMeta, WorkspaceDepGraph};
use super::manifests::Package;
use super::modules::Modules;
use super::{Edge, PathInterner, RustTestFacts};
use crate::fx::{fx_set, FxHashMap, PathSet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
pub(super) mod compiled;
mod fixtures;
pub(super) use super::literal_includes::FixtureInventory;
pub(crate) use fixtures::demand::{
    materialize_rust_fixture_edges, DeferredFixtureReaders, RustFixtureSeeds,
};
mod libtest;
mod missing_includes;
mod targets;
pub use targets::RustTestModuleTarget;
use targets::{inferred_target_name, target_for_node};

struct TargetWalkOut<'a> {
    harness_containers: &'a mut PathSet,
    test_module_targets: &'a mut FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
}

pub(super) struct TargetWalkSeed<'a> {
    pub(super) pkg_dir: &'a Path,
    pub(super) meta: &'a RustPackageMeta,
    pub(super) entry: &'a Path,
    pub(super) flag: &'static str,
    pub(super) name: &'a str,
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
    workspace_deps: WorkspaceDepGraph,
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
    facts.workspace_deps = workspace_deps;
    let Some(inventory) = inventory else { return };
    collect_test_module_targets(facts, packages, modules);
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
            walk_target(&mut out, seed, modules);
        }
    }
}

fn walk_target(out: &mut TargetWalkOut<'_>, seed: TargetWalkSeed<'_>, modules: &Modules<'_>) {
    let mut filters = libtest::Filters::default();
    let mut visited = fx_set();
    let mut queue = VecDeque::from([(seed.entry, Vec::<String>::new(), false, vec![seed.entry])]);
    while let Some((file, segs, in_test_mod, ancestors)) = queue.pop_front() {
        if !visited.insert((file, segs.clone())) {
            continue;
        }
        let parsed = modules.inventory.get(file).map(|(_, p)| *p);
        filters.observe(&segs, parsed);
        let child_links = modules.child_file_links(file);
        let include_links = modules.includes_for_file(file);
        let has_children = !child_links.is_empty() || !include_links.is_empty();
        if let Some(target) = target_for_node(&seed, file, &segs, in_test_mod, parsed) {
            if target.module_path.is_none()
                && seed.flag == "--test"
                && file == seed.entry
                && has_children
                && parsed.is_some_and(|p| !p.has_test_functions && p.inline.is_empty())
            {
                out.harness_containers.insert(file.to_path_buf());
            }
            filters.push(file, target, parsed, &segs);
        }
        for (inline_scope, mod_name, child, test_only) in child_links {
            if ancestors.contains(child) {
                continue;
            }
            let child_test = in_test_mod || *test_only;
            let mut next_segs = segs.clone();
            next_segs.extend(inline_scope.iter().cloned());
            next_segs.push((*mod_name).to_string());
            let mut next_ancestors = ancestors.clone();
            next_ancestors.push(*child);
            queue.push_back((*child, next_segs, child_test, next_ancestors));
        }
        for (scope, child, _) in include_links {
            let child = *child;
            if ancestors.contains(&child) {
                continue;
            }
            let mut next_ancestors = ancestors.clone();
            next_ancestors.push(child);
            let mut next_segs = segs.clone();
            next_segs.extend(scope.iter().cloned());
            queue.push_back((child, next_segs, in_test_mod, next_ancestors));
        }
    }
    filters.finish(out);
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
