use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};
/// File to its Cargo roots and module paths, for files with HTTP facts.
pub(crate) type RouteScopes = std::collections::BTreeMap<PathBuf, Vec<(PathBuf, Vec<String>)>>;
mod cargo_config;
pub(crate) mod default_features;
pub(crate) mod doctests;
pub(crate) mod invocations;
mod links;
mod literal_includes;
mod manifest_files;
mod manifests;
mod modules;
mod name_links;
mod ordinary;
pub mod ordinary_workspace;
mod owners;
mod resolution;
mod shared_files;
pub(super) use shared_files::rust_names;
mod syntax;
mod test_files;
pub(crate) use ordinary::{borrowed_files, ordinary_links, resolve_names, target_files, LostNames};
pub(crate) use ordinary::{Borrowed, BuildTargetGap, ExternalPaths, RustProjection, UnreadInclude};
pub use ordinary_workspace::{ordinary_workspace, OrdinaryWorkspace};
pub use test_files::InlineTest;
mod target_roots;
mod test_modules;
pub use manifests::workspace_deps::{RustManifestTarget, RustPackageMeta, WorkspaceDepGraph};
use manifests::Package;
use modules::Modules;
#[cfg(any(test, feature = "test-support"))]
pub use owners::parse_rust_for_test;
use resolution::Resolver;
#[doc(hidden)]
pub use target_roots::{cargo_target_roots, CargoTargetRoots};
pub use test_modules::RustTestModuleTarget;
#[doc(hidden)]
pub use test_modules::{materialize_rust_fixture_edges, RustFixtureSeeds};

#[derive(Default)]
pub struct RustTestFacts {
    pub doctests: doctests::Libraries,
    crates: FxHashMap<PathBuf, Package>,
    target_owners: owners::TargetOwners,
    explicit_tests: PathSet,
    test_only_modules: PathSet,
    test_helpers: PathSet,
    /// Unparsed files compiled only by a test target or test-only code.
    unparsed_test_readers: PathSet,
    files_with_tests: PathSet,
    test_only_files: PathSet,
    bench_only_files: PathSet,
    non_bench_inputs: PathSet,
    /// Used file to the users linked only through a glob or conditional import.
    added_links: FxHashMap<PathBuf, PathSet>,
    inline: FxHashMap<PathBuf, Vec<InlineTest>>,
    pub(crate) excluded_dirs: Vec<PathBuf>,
    pub macro_module_users: PathSet,
    pub failed: PathSet,
    pub failed_manifests: PathSet,
    #[doc(hidden)]
    pub parsed_manifest_dirs: PathSet,
    pub workspace_deps: WorkspaceDepGraph,
    pub macro_def_files: PathSet,
    pub macro_export_files: PathSet,
    pub unresolved_fixture_readers: std::collections::BTreeSet<PathBuf>,
    pub unjudgeable_include_files: PathSet,
    pub unjudgeable_test_macro_files: PathSet,
    pub computed_fixture_readers: FxHashMap<PathBuf, PathSet>,
    pub(crate) deferred_fixture_readers: Option<test_modules::DeferredFixtureReaders>,
    pub harness_containers: PathSet,
    pub disabled_features: FxHashMap<PathBuf, String>,
    pub test_module_targets: FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
    compiled: test_modules::compiled::Compiled,
    stand_ins: PathSet,
    include_parents: FxHashMap<PathBuf, Vec<PathBuf>>,
    name_links: FxHashMap<PathBuf, PathSet>,
    /// The folders of the other packages that compile a file.
    borrowers: FxHashMap<PathBuf, Vec<PathBuf>>,
    unread_includes: Vec<UnreadInclude>,
}

pub(super) fn collect(
    root: &Path,
    files: &std::sync::Arc<Vec<PathBuf>>,
    sources: &SourceStore,
    interner: &PathInterner,
    plan_mode: bool,
    defer_fixtures: bool,
    shared_links: Option<&std::sync::Arc<super::LinkedInputs>>,
) -> (RustTestFacts, Vec<Edge>) {
    let links = shared_links.map(AsRef::as_ref);
    let mut facts = RustTestFacts::default();
    let mut prep = manifest_files::prepare(root, files, sources, plan_mode, &mut facts);
    let workspace_deps = prep.dependencies(root, sources);
    let parsed = owners::owned_files(
        owners::OwnershipInput {
            files,
            inventory: &prep.rust_inventory,
            roots: &prep.roots,
            external: &prep.external_targets,
            packages: &prep.crates,
            raw: &prep.raw,
            graph: &workspace_deps,
            links,
            failed_manifests_empty: facts.failed_manifests.is_empty(),
        },
        &mut facts.target_owners,
        sources,
        plan_mode,
    );
    let inventory: PathSet = parsed.iter().map(|(file, _, _)| (*file).clone()).collect();
    let mut test_roots = facts.explicit_tests.clone();
    manifests::include_inferred_targets(&prep.crates, &parsed, &mut prep.roots, &mut test_roots);
    let modules = Modules::new(
        &parsed,
        &inventory,
        &prep.roots,
        &facts.target_owners.build_files(),
        plan_mode,
        links,
    );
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
        if let Some(lib) = &pkg.library {
            let libraries = crate_names.entry(pkg.library_name.as_str()).or_default();
            libraries.push(lib.as_path());
        }
    }
    let dep_aliases_owned =
        test_modules::collect_dep_aliases(&workspace_deps, &prep.crates, modules.files);
    let dep_aliases: FxHashMap<(&Path, &str), &Path> = dep_aliases_owned
        .iter()
        .map(|(d, a, l)| ((d.as_path(), a.as_str()), *l))
        .collect();
    let make_resolver = || Resolver {
        modules: &modules,
        packages: &prep.crates,
        crate_names: &crate_names,
        dep_aliases: &dep_aliases,
        plan_mode,
        through: Default::default(),
        targets: Default::default(),
        searched: Default::default(),
        rivals: Default::default(),
        globs: Default::default(),
    };
    let resolver = make_resolver();
    resolver.index_globs();
    let proven = literal_includes::classify_failed(
        literal_includes::ClassifyInputs {
            parsed: &parsed,
            modules: &modules,
            packages: &prep.crates,
            workspace_deps: &workspace_deps,
            sources,
            plan_mode,
        },
        &mut facts,
    );
    let mut edges = links::collect(&parsed, &resolver, make_resolver, interner, &mut facts);
    for (parent, child) in modules.attachments() {
        edges.push((
            NodeId::file_in(interner, parent),
            NodeId::file_in(interner, child),
            EdgeKind::RustMod,
        ));
    }
    let inventory = test_modules::FixtureInventory {
        root,
        files,
        fragments: &proven,
        links: shared_links,
    };
    facts.workspace_deps = workspace_deps;
    facts.doctests = doctests::libraries(&prep, &modules, sources);
    test_modules::populate(
        &mut facts,
        &prep.crates,
        &modules,
        plan_mode.then_some(inventory),
        &mut edges,
        interner,
        defer_fixtures,
    );
    facts.crates = prep.crates;
    (facts, edges)
}
