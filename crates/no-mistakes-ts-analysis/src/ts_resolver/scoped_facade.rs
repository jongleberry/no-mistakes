use no_mistakes_ts_facts::extract::ImportKind;

use super::{ImportClassification, ImportResolver, ResolverVisible, ScopedImportResolver};
use crate::ts_resolver::VisiblePathLookup;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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

    /// Resolve one runtime import operation. TypeScript-only resolution does
    /// not depend on the operation, but workspace package fallbacks use it to
    /// select the matching conditional export.
    fn resolve_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        _kind: ImportKind,
    ) -> Option<PathBuf> {
        self.resolve(specifier, importing_file)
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
}

impl ImportResolverFacade for ScopedImportResolver<'_> {
    fn custom_conditions(&self, importer: &Path) -> &[String] {
        self.conditions_for(importer)
    }

    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        ScopedImportResolver::resolve(self, specifier, importing_file)
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        ScopedImportResolver::resolution_candidates(self, specifier, importing_file)
    }

    fn verbatim_module_syntax(&self, importing_file: &Path) -> bool {
        ScopedImportResolver::verbatim_module_syntax_for(self, importing_file)
    }

    fn compiler_module(&self, importing_file: &Path) -> Option<&str> {
        ScopedImportResolver::compiler_module_for(self, importing_file)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.visible.as_ref().map(ResolverVisible::lookup)
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        ScopedImportResolver::classify_import(
            self,
            specifier,
            importing_file,
            workspace,
            visible_files,
            kind,
        )
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        ScopedImportResolver::matches_paths_alias(self, specifier, importing_file)
    }
}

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
