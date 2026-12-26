use no_mistakes_ts_facts::extract::ImportKind;

use super::{ImportClassification, ImportResolver, ResolverVisible, ScopedImportResolver};
use crate::ts_resolver::VisiblePathLookup;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// One tsconfig `paths` alias entry matched by a template prefix, tracking
/// whether the alias pattern was exact (no wildcard) or a narrower wildcard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedPrefixEntry {
    pub exact: bool,
    pub targets: Vec<(PathBuf, bool)>,
}

/// Import resolution whose configuration is selected from the importing file.
/// This is the shared graph boundary during automatic workspace resolution.
pub trait ImportResolverFacade: Sync {
    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf>;

    fn custom_conditions(&self, _importer: &Path) -> &[String] {
        &[]
    }

    fn workspace_target(
        &self,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        load: crate::workspace_resolution::WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        workspace.resolve_with_conditions(
            specifier,
            importer,
            visible,
            load,
            self.custom_conditions(importer),
        )
    }

    /// A type-only import can read a declaration beside the JavaScript
    /// implementation. Keep the shared raw lookup independent of load kind.
    fn resolve_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        kind: ImportKind,
    ) -> Option<PathBuf> {
        local_target(self, self.resolve(specifier, importing_file), kind)
    }

    /// True when the importing file's project uses `verbatimModuleSyntax`,
    /// so a plain value import is retained even when referenced only as a type.
    fn verbatim_module_syntax(&self, _importing_file: &Path) -> bool {
        false
    }

    /// TypeScript `compilerOptions.module` selected for this importer, when
    /// the resolver facade has automatic project configuration.
    fn compiler_module(&self, _importing_file: &Path) -> Option<&str> {
        None
    }

    /// Return conservative local resolution targets, including paths that no
    /// longer exist. This keeps deleted-file planning aligned with the
    /// importer-scoped resolver's aliases and compiler options.
    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf>;

    /// Candidate paths for the same operation used by `resolve_for_load`.
    fn resolution_candidates_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        _kind: ImportKind,
    ) -> BTreeSet<PathBuf> {
        self.resolution_candidates(specifier, importing_file)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup>;

    /// Workspace fallback may use a narrower view than the inner resolver.
    /// Supplemental projection caches must retain both identities.
    fn workspace_visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        None
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification;

    /// True when a tsconfig `paths` pattern matches `specifier`.
    /// A `baseUrl` join is not a paths alias.
    /// Each facade must answer explicitly to preserve paths-alias precedence.
    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool;

    /// True when `specifier` matches `paths` only through the catch-all `"*"` entry.
    fn matches_only_catchall_paths_alias(&self, _specifier: &str, _importing_file: &Path) -> bool {
        false
    }

    /// The paths that `paths` and `baseUrl` of the importer's tsconfig give, best
    /// first, without the extensions and index files that an import may leave out.
    /// Empty by default: a facade used for module URL lookups or graph building has to answer.
    fn mapped_paths(&self, _specifier: &str, _importing_file: &Path) -> Vec<PathBuf> {
        Vec::new()
    }

    /// Exact and narrower wildcard tsconfig `paths` entries whose alias prefix starts with
    /// `prefix`, grouped per alias entry with `is_dir` preserving trailing slashes.
    fn mapped_prefix_paths(
        &self,
        _prefix: &str,
        _importing_file: &Path,
    ) -> Vec<MappedPrefixEntry> {
        Vec::new()
    }
}

// Existing graph and runner-config call sites use this shorter name. New
// generic consumers use `ImportResolverFacade` to avoid colliding with their
// local `ImportResolution` context structs.
pub use ImportResolverFacade as ImportResolution;

impl ImportResolverFacade for ImportResolver<'_> {
    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        ImportResolver::resolve(self, specifier, importing_file)
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        ImportResolver::resolution_candidates(self, specifier, importing_file)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        ImportResolver::visible_files(self)
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        ImportResolver::classify_import(
            self,
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
        )
    }

    fn matches_paths_alias(&self, specifier: &str, _importing_file: &Path) -> bool {
        self.matches_alias(specifier)
    }

    fn matches_only_catchall_paths_alias(&self, specifier: &str, _importing_file: &Path) -> bool {
        self.matches_only_catchall_alias(specifier)
    }

    fn mapped_paths(&self, specifier: &str, _importing_file: &Path) -> Vec<PathBuf> {
        ImportResolver::mapped_paths(self, specifier)
    }

    fn mapped_prefix_paths(
        &self,
        prefix: &str,
        _importing_file: &Path,
    ) -> Vec<MappedPrefixEntry> {
        ImportResolver::mapped_prefix_paths(self, prefix)
    }
}

include!("scoped_facade/scoped_impl.rs");
include!("scoped_facade/local_target.rs");

/// Falls back to workspace package manifests for specifiers the wrapped
/// resolver leaves unresolved, so `@scope/package`, its `exports` subpaths, and
/// package `imports` (`#name`) reach the package source the same way import
/// edges reach it. Canonical call resolution wraps the graph's resolver in this
/// type so call edges, resolved call sites, and callable export resolutions
/// follow the same specifiers as the import graph.
///
/// The workspace map is consulted only when the wrapped resolver returns
/// `None`, and only against the visible-file lookup supplied at construction
/// (the graph's own files, exactly what import classification uses), so a
/// workspace entry outside the graph stays unresolved.
pub struct WorkspaceFallbackResolver<'a> {
    inner: &'a dyn ImportResolverFacade,
    workspace: &'a crate::workspace_resolution::IndexedWorkspaceMap,
    visible: &'a dyn VisiblePathLookup,
}

include!("scoped_facade/workspace_fallback_impl.rs");

#[cfg(test)]
#[path = "scoped_facade/workspace_fallback_tests.rs"]
mod workspace_fallback_tests;

#[cfg(test)]
#[path = "scoped_facade/tests.rs"]
mod scoped_facade_tests;
