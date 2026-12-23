use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

mod cargo_config;
mod collect;
pub(crate) mod default_features;
pub(crate) mod invocations;
mod manifest_files;
mod manifests;
mod modules;
mod ordinary;
mod ordinary_workspace;
mod owners;
mod resolution;
mod syntax;
pub(crate) use ordinary::{ordinary_links, target_files, ExternalPaths, RustProjection};
pub(crate) use ordinary_workspace::{ordinary_workspace, OrdinaryWorkspace};
mod target_roots;
mod test_modules;
mod uncertainty;
pub use manifests::workspace_deps::{RustManifestTarget, RustPackageMeta, WorkspaceDepGraph};
use manifests::Package;
pub(crate) use target_roots::{cargo_target_roots, CargoTargetRoots};
pub use test_modules::RustTestModuleTarget;
pub use uncertainty::{RustUncertainty, RustUncertaintyKind, RustUncertaintyReach};

#[derive(Default)]
pub struct RustTestFacts {
    crates: FxHashMap<PathBuf, Package>,
    target_owners: FxHashMap<PathBuf, Vec<PathBuf>>,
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
    /// Uncertain constructs in files that one package owns.
    pub uncertainties: FxHashMap<PathBuf, Vec<RustUncertainty>>,
    /// The same for files that several packages compile.
    pub shared_uncertainties: FxHashMap<PathBuf, Vec<RustUncertainty>>,
    /// Statically written reads: the files read and the line of each read.
    pub static_reads: FxHashMap<PathBuf, Vec<(PathBuf, usize)>>,
    /// The first place in each Rust file that could read another file. Any
    /// test in a package that depends on its package may reach that code.
    pub reading_files: std::collections::BTreeMap<PathBuf, RustUncertainty>,
    pub computed_fixture_readers: FxHashMap<PathBuf, PathSet>,
    pub harness_containers: PathSet,
    pub test_module_targets: FxHashMap<PathBuf, Vec<RustTestModuleTarget>>,
    include_parents: FxHashMap<PathBuf, Vec<PathBuf>>,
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
    /// Every package recorded as compiling a file: one for a sole owner,
    /// several for a shared file, none when no target walk recorded it.
    pub(crate) fn shared_owners(&self, path: &Path) -> &[PathBuf] {
        self.target_owners.get(path).map_or(&[], Vec::as_slice)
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

pub(super) use collect::collect;
