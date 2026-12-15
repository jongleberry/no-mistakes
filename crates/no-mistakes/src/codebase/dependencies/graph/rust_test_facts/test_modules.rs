use super::manifests::workspace_deps::{RustPackageMeta, WorkspaceDepGraph};
use super::manifests::Package;
use super::modules::Modules;
use super::syntax::Parsed;
use super::{Edge, PathInterner, RustTestFacts};
use crate::fx::{fx_set, FxHashMap, PathSet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

mod fixtures;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RustTestModuleTarget {
    pub package_dir: PathBuf,
    pub package_name: String,
    pub manifest_path: PathBuf,
    pub target_flag: &'static str,
    pub target_name: String,
    pub module_path: Option<String>,
    pub unjudgeable_macro: bool,
}

struct TargetWalkOut<'a> {
    harness_containers: &'a mut PathSet,
    test_module_targets: &'a mut FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
}

struct TargetWalkSeed<'a> {
    pkg_dir: &'a Path,
    meta: &'a RustPackageMeta,
    entry: &'a Path,
    flag: &'static str,
    name: &'a str,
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
    all_files: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    facts.workspace_deps = workspace_deps;
    fixtures::record_file_flags(facts, modules);
    collect_test_module_targets(facts, packages, modules);
    fixtures::emit_special_rust_edges(&facts.harness_containers, modules, all_files, edges, interner);
}

fn collect_test_module_targets(
    facts: &mut RustTestFacts,
    packages: &FxHashMap<PathBuf, Package>,
    modules: &Modules<'_>,
) {
    for (dir, meta) in &facts.workspace_deps.packages {
        let mut seeds: Vec<(&Path, &'static str, String)> = Vec::new();
        for target in &meta.targets {
            if target.enabled {
                seeds.push((target.entry.as_path(), target.flag, target.name.clone()));
            }
        }
        let seen: PathSet = seeds.iter().map(|s| s.0.to_path_buf()).collect();
        if let Some(pkg) = packages.get(dir) {
            for &file in modules.inventory.keys() {
                if !seen.contains(file) {
                    if let Some(kind) = pkg.inferred_directory(file, dir) {
                        if let Some(name) = inferred_target_name(file) {
                            let flag = if kind == "tests" { "--test" } else { "--bin" };
                            seeds.push((file, flag, name));
                        }
                    }
                }
            }
        }
        let mut out = TargetWalkOut {
            harness_containers: &mut facts.harness_containers,
            test_module_targets: &mut facts.test_module_targets,
        };
        for (entry, flag, name) in &seeds {
            walk_target(&mut out, TargetWalkSeed { pkg_dir: dir, meta, entry, flag, name }, modules);
        }
    }
}

fn walk_target(out: &mut TargetWalkOut<'_>, seed: TargetWalkSeed<'_>, modules: &Modules<'_>) {
    let mut visited = fx_set();
    let mut queue = VecDeque::new();
    queue.push_back((seed.entry, Vec::<String>::new(), false));
    while let Some((file, segs, in_test_mod)) = queue.pop_front() {
        if !visited.insert(file) {
            continue;
        }
        let parsed = modules.inventory.get(file).map(|(_, p)| *p);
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
            out.test_module_targets.entry(file.to_path_buf()).or_default().push(target);
        }
        for (inline_scope, mod_name, child) in child_links {
            let child_test = in_test_mod
                || parsed.is_some_and(|p| p.modules.iter().any(|m| m.name == *mod_name && m.test_only));
            let mut next_segs = segs.clone();
            next_segs.extend(inline_scope.iter().cloned());
            next_segs.push((*mod_name).to_string());
            queue.push_back((*child, next_segs, child_test));
        }
        for &child in include_links {
            queue.push_back((child, segs.clone(), in_test_mod));
        }
    }
}

fn target_for_node(
    seed: &TargetWalkSeed<'_>,
    file: &Path,
    segs: &[String],
    in_test_mod: bool,
    parsed: Option<&Parsed>,
) -> Option<RustTestModuleTarget> {
    let is_entry = file == seed.entry;
    let is_test = (is_entry && seed.flag == "--test")
        || parsed.is_some_and(|p| p.test_only || p.has_test_functions || !p.inline.is_empty() || in_test_mod);
    if !is_test {
        return None;
    }
    let unjudgeable_macro = parsed.is_some_and(|p| p.unjudgeable_test_macro);
    let single_inline = parsed.and_then(|p| match p.inline.as_slice() {
        [s] if s.parent.is_empty() => Some(s.name.as_str()),
        _ => None,
    });
    let module_path = if unjudgeable_macro || (is_entry && parsed.is_some_and(|p| p.has_test_functions)) {
        None
    } else if is_entry {
        single_inline.map(str::to_string)
    } else if !segs.is_empty() {
        let prefix = segs.join("::");
        let nested = parsed.is_some_and(|p| !p.has_test_functions && !p.test_only && !in_test_mod);
        Some(single_inline.filter(|_| nested).map_or(prefix.clone(), |n| format!("{prefix}::{n}")))
    } else {
        None
    };
    Some(RustTestModuleTarget {
        package_dir: seed.pkg_dir.to_path_buf(), package_name: seed.meta.name.clone(),
        manifest_path: seed.meta.manifest_path.clone(), target_flag: seed.flag,
        target_name: seed.name.to_string(), module_path, unjudgeable_macro,
    })
}

fn inferred_target_name(file: &Path) -> Option<String> {
    let node = if file.file_name().is_some_and(|n| n == "main.rs") {
        file.parent()?.file_name()?
    } else {
        file.file_stem()?
    };
    node.to_str().map(str::to_string)
}
