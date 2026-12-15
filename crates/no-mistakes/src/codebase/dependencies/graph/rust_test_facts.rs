use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

mod manifest_files;
mod manifests;
mod modules;
mod owners;
use owners::find_owner;
mod resolution;
mod syntax;
mod test_modules;
pub use manifests::workspace_deps::{RustManifestTarget, RustPackageMeta, WorkspaceDepGraph};
use manifests::Package;
use modules::Modules;
use resolution::Resolver;
pub use test_modules::RustTestModuleTarget;

#[derive(Default)]
pub struct RustTestFacts {
    crates: FxHashMap<PathBuf, Package>,
    target_owners: FxHashMap<PathBuf, Option<PathBuf>>,
    explicit_tests: PathSet,
    test_only_modules: PathSet,
    test_helpers: PathSet,
    inline: FxHashMap<PathBuf, Vec<InlineTest>>,
    pub failed: PathSet,
    pub failed_manifests: PathSet,
    pub(crate) parsed_manifest_dirs: PathSet,
    pub workspace_deps: WorkspaceDepGraph,
    pub macro_def_files: PathSet,
    pub macro_export_files: PathSet,
    pub unjudgeable_include_files: PathSet,
    pub unjudgeable_test_macro_files: PathSet,
    pub harness_containers: PathSet,
    pub test_module_targets: FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
}

pub(crate) struct InlineTest {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) uses_parent: bool,
}

impl RustTestFacts {
    pub fn owner<'a>(&'a self, path: &'a Path) -> Option<&'a Path> {
        find_owner(path, &self.target_owners, &self.crates)
    }

    pub(crate) fn explicit_test(&self, path: &Path) -> bool {
        self.explicit_tests.contains(path)
    }

    pub(crate) fn test_only_module(&self, path: &Path) -> bool {
        self.test_only_modules.contains(path)
    }

    pub(crate) fn explicit_test_helper(&self, path: &Path) -> bool {
        self.test_helpers.contains(path)
    }

    pub(crate) fn inline(&self, path: &Path) -> &[InlineTest] {
        self.inline.get(path).map(Vec::as_slice).unwrap_or_default()
    }
}

pub(super) fn collect(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    interner: &PathInterner,
    plan_mode: bool,
) -> (RustTestFacts, Vec<Edge>) {
    let mut facts = RustTestFacts::default();
    let mut roots = PathSet::default();
    let loaded = manifest_files::load(root, files, sources, plan_mode);
    let (manifests, raw_manifests, failed_manifests) =
        (loaded.manifests, loaded.raw, loaded.failed);
    facts.failed_manifests = failed_manifests;
    facts.parsed_manifest_dirs.extend(manifests.keys().cloned());
    let inherited_editions: FxHashMap<_, _> = manifests
        .iter()
        .filter_map(|(directory, manifest)| {
            let explicit = manifest.workspace_path(directory);
            let workspace = if let Some(path) = explicit {
                manifests.get(&path)
            } else {
                directory
                    .ancestors()
                    .filter_map(|path| manifests.get(path))
                    .find(|manifest| manifest.is_workspace())
            };
            Some((
                directory.clone(),
                workspace?.workspace_edition()?.to_owned(),
            ))
        })
        .collect();
    let rust_inventory: PathSet = files
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "rs"))
        .cloned()
        .collect();
    let mut external_targets = Vec::new();
    let mut crates = fx_map();
    for (directory, manifest) in manifests {
        manifest.record_explicit_targets(
            &directory,
            &mut facts.target_owners,
            &mut external_targets,
        );
        let inherited = inherited_editions.get(&directory).map(String::as_str);
        if let Some(package) = manifest.package(
            &directory,
            inherited,
            &rust_inventory,
            &mut roots,
            &mut facts.explicit_tests,
        ) {
            crates.insert(directory, package);
        }
    }
    let parsed = owners::owned_files(
        files, &rust_inventory, &roots, &external_targets, &crates, &mut facts.target_owners, sources, plan_mode,
    );
    let inventory: PathSet = parsed.iter().map(|(file, _, _)| (*file).clone()).collect();
    let mut test_roots = facts.explicit_tests.clone();
    manifests::include_inferred_targets(&crates, &parsed, &mut roots, &mut test_roots);
    let modules = Modules::new(&parsed, &inventory, &roots, plan_mode);
    if !test_roots.is_empty() {
        facts.test_helpers.extend(
            parsed.iter().filter(|(file, _, _)| !roots.contains(file.as_path()) && modules.only_test_roots(file, &test_roots)).map(|(file, _, _)| (*file).clone()),
        );
    }
    let mut crate_names: FxHashMap<&str, Vec<&Path>> = fx_map();
    for pkg in crates.values() {
        if let Some(library) = &pkg.library {
            crate_names.entry(pkg.library_name.as_str()).or_default().push(library.as_path());
        }
    }
    let workspace_deps = plan_mode.then(|| WorkspaceDepGraph::collect(&raw_manifests, &crates, &rust_inventory)).unwrap_or_default();
    let dep_aliases_owned = if plan_mode { test_modules::collect_dep_aliases(&workspace_deps, &crates, modules.files) } else { Vec::new() };
    let dep_aliases: FxHashMap<(&Path, &str), &Path> = dep_aliases_owned
        .iter()
        .map(|(d, a, l)| ((d.as_path(), a.as_str()), *l))
        .collect();
    let mut edges = Vec::new();
    let resolver = Resolver { modules: &modules, packages: &crates, crate_names: &crate_names, dep_aliases: &dep_aliases, plan_mode };
    for (file, _, parsed) in &parsed {
        let Some(parsed) = parsed else {
            facts.failed.insert((*file).clone());
            continue;
        };
        if modules.test_module(file, parsed) { facts.test_only_modules.insert((*file).clone()); }
        if !parsed.inline.is_empty() {
            facts.inline.insert((*file).clone(), parsed.inline.iter().map(|test| InlineTest {
                name: test.name.clone(),
                line: test.line,
                uses_parent: test.paths.iter().any(|path| resolver.resolve(path, file).is_some_and(|t| t.file == file.as_path() && t.inline == test.parent)),
            }).collect());
        }
        for path in parsed.paths.iter().chain(parsed.inline.iter().flat_map(|t| &t.paths)) {
            if let Some(target) = resolver.resolve(path, file) {
                if file.as_path() != target.file {
                    edges.push((NodeId::file_in(interner, file), NodeId::file_in(interner, target.file), EdgeKind::RustUse));
                }
            }
        }
    }
    for (parent, child) in modules.attachments() {
        edges.push((NodeId::file_in(interner, parent), NodeId::file_in(interner, child), EdgeKind::RustMod));
    }
    if plan_mode {
        test_modules::populate(&mut facts, workspace_deps, &crates, &modules, files, &mut edges, interner);
    }
    facts.crates = crates;
    (facts, edges)
}
