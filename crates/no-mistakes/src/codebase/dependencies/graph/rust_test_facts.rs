use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

mod cargo_config;
pub(crate) mod default_features;
pub(crate) mod invocations;
mod manifest_files;
mod manifests;
mod modules;
mod name_links;
mod ordinary;
mod ordinary_workspace;
mod owners;
mod resolution;
mod syntax;
pub(crate) use ordinary::{borrowed_files, ordinary_links, resolve_names, target_files};
pub(crate) use ordinary::{ExternalPaths, RustProjection};
pub(crate) use ordinary_workspace::{ordinary_workspace, OrdinaryWorkspace};
mod target_roots;
mod test_modules;
pub use manifests::workspace_deps::{RustManifestTarget, RustPackageMeta, WorkspaceDepGraph};
use manifests::Package;
use modules::Modules;
use resolution::Resolver;
pub(crate) use target_roots::{cargo_target_roots, CargoTargetRoots};
pub use test_modules::RustTestModuleTarget;

#[derive(Default)]
pub struct RustTestFacts {
    crates: FxHashMap<PathBuf, Package>,
    target_owners: owners::TargetOwners,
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
    pub unresolved_fixture_readers: std::collections::BTreeSet<PathBuf>,
    pub unjudgeable_include_files: PathSet,
    pub unjudgeable_test_macro_files: PathSet,
    pub computed_fixture_readers: FxHashMap<PathBuf, PathSet>,
    pub harness_containers: PathSet,
    pub test_module_targets: FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
    include_parents: FxHashMap<PathBuf, Vec<PathBuf>>,
    name_links: FxHashMap<PathBuf, PathSet>,
}

pub(crate) struct InlineTest {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) uses_parent: bool,
}

impl RustTestFacts {
    pub fn owner<'a>(&'a self, path: &'a Path) -> Option<&'a Path> {
        owners::find_owner(path, &self.target_owners, &self.crates)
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
        self.inline.get(path).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn include_parents(&self, path: &Path) -> &[PathBuf] {
        self.include_parents.get(path).map_or(&[], Vec::as_slice)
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
    let mut prep = manifest_files::prepare(root, files, sources, plan_mode, &mut facts);
    let parsed = owners::owned_files(
        owners::OwnershipInput {
            files,
            inventory: &prep.rust_inventory,
            roots: &prep.roots,
            external: &prep.external_targets,
            packages: &prep.crates,
            raw: &prep.raw,
        },
        &mut facts.target_owners,
        sources,
        plan_mode,
    );
    let inventory: PathSet = parsed.iter().map(|(file, _, _)| (*file).clone()).collect();
    let mut test_roots = facts.explicit_tests.clone();
    manifests::include_inferred_targets(&prep.crates, &parsed, &mut prep.roots, &mut test_roots);
    let modules = Modules::new(&parsed, &inventory, &prep.roots, plan_mode);
    if !test_roots.is_empty() {
        facts.test_helpers.extend(
            parsed
                .iter()
                .filter(|(file, _, _)| {
                    !prep.roots.contains(file.as_path())
                        && modules.only_test_roots(file, &test_roots)
                })
                .map(|(file, _, _)| (*file).clone()),
        );
    }
    let mut crate_names: FxHashMap<&str, Vec<&Path>> = fx_map();
    for pkg in prep.crates.values() {
        if let Some(library) = &pkg.library {
            let libraries = crate_names.entry(pkg.library_name.as_str());
            libraries.or_default().push(library.as_path());
        }
    }
    let workspace_deps = prep.dependencies(root, sources);
    let dep_aliases_owned =
        test_modules::collect_dep_aliases(&workspace_deps, &prep.crates, modules.files);
    let dep_aliases: FxHashMap<(&Path, &str), &Path> = dep_aliases_owned
        .iter()
        .map(|(d, a, l)| ((d.as_path(), a.as_str()), *l))
        .collect();
    let mut edges = Vec::new();
    let resolver = Resolver {
        modules: &modules,
        packages: &prep.crates,
        crate_names: &crate_names,
        dep_aliases: &dep_aliases,
        plan_mode,
    };
    for (file, _, parsed) in &parsed {
        let Some(parsed) = parsed else {
            facts.failed.insert((*file).clone());
            continue;
        };
        if modules.test_module(file, parsed) {
            facts.test_only_modules.insert((*file).clone());
        }
        if !parsed.inline.is_empty() {
            facts.inline.insert(
                (*file).clone(),
                parsed
                    .inline
                    .iter()
                    .map(|test| InlineTest {
                        name: test.name.clone(),
                        line: test.line,
                        uses_parent: test.paths.iter().any(|path| {
                            resolver.resolve(path, file).is_some_and(|t| {
                                t.file == file.as_path() && t.inline == test.parent
                            })
                        }),
                    })
                    .collect(),
            );
        }
        for path in parsed
            .paths
            .iter()
            .chain(parsed.inline.iter().flat_map(|t| &t.paths))
        {
            if let Some(target) = resolver.resolve(path, file) {
                if file.as_path() != target.file {
                    edges.push((
                        NodeId::file_in(interner, file),
                        NodeId::file_in(interner, target.file),
                        EdgeKind::RustUse,
                    ));
                }
            }
        }
    }
    for (parent, child) in modules.attachments() {
        edges.push((
            NodeId::file_in(interner, parent),
            NodeId::file_in(interner, child),
            EdgeKind::RustMod,
        ));
    }
    test_modules::populate(
        &mut facts,
        workspace_deps,
        &prep.crates,
        &modules,
        (root, files, plan_mode),
        &mut edges,
        interner,
    );
    facts.crates = prep.crates;
    (facts, edges)
}
