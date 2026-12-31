#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportClassification {
    possible_targets: Vec<PathBuf>,
    resolver_target: Option<PathBuf>,
    workspace_target: Option<PathBuf>,
    workspace_recognized: bool,
    typescript_workspace_checked: bool,
}

impl ImportClassification {
    /// Only test plans may follow these additional candidates.
    #[doc(hidden)]
    pub fn possible_paths(&self) -> impl Iterator<Item = &Path> {
        self.possible_targets.iter().map(PathBuf::as_path)
    }

    pub fn preferred_path(&self) -> Option<&Path> {
        self.resolver_target
            .as_deref()
            .or(self.workspace_target.as_deref())
    }

    /// A configured workspace miss is final for TypeScript symbol queries.
    pub fn typescript_preferred_path(&self) -> Option<&Path> {
        if self.typescript_workspace_checked {
            self.resolver_path()
        } else {
            self.preferred_path()
        }
    }

    /// A value load can have both a compiler target and a distinct package
    /// entry. Neither a paths alias nor a rejected package is a second load.
    pub fn additional_runtime_path(&self, kind: ImportKind) -> Option<&Path> {
        if !self.typescript_workspace_checked || matches!(kind, ImportKind::Type | ImportKind::RequireResolve) {
            return None;
        }
        let target = self.resolver_path()?;
        self.workspace_path().filter(|entry| *entry != target)
    }

    #[doc(hidden)]
    pub fn into_runtime_projection(mut self) -> Self {
        self.resolver_target.clone_from(&self.workspace_target);
        self
    }

    /// Runtime consumers follow the package implementation when visible.
    /// A type-only operation still uses the compiler projection.
    #[doc(hidden)]
    pub fn visible_load_path(&self, kind: ImportKind, files: &dyn VisiblePathLookup) -> Option<&Path> {
        if kind == ImportKind::Type {
            return self.typescript_preferred_path();
        }
        self.runtime_preferred_path()
            .filter(|path| files.contains_visible(path))
            .or_else(|| self.resolver_path())
    }

    /// Playwright loads a resolved source alias directly. A declaration or
    /// TypeScript package projection still needs the runtime package entry.
    pub fn runtime_preferred_path(&self) -> Option<&Path> {
        if self.prefers_workspace_runtime() {
            self.workspace_path()
        } else {
            self.resolver_path()
        }
    }

    #[doc(hidden)]
    pub fn prefers_workspace_runtime(&self) -> bool {
        self.workspace_path().is_some()
            && (self.typescript_workspace_checked || self.resolver_path().is_none_or(is_declaration_path))
    }

    pub fn resolver_path(&self) -> Option<&Path> {
        self.resolver_target.as_deref()
    }

    pub fn workspace_path(&self) -> Option<&Path> {
        self.workspace_target.as_deref()
    }

    #[doc(hidden)]
    pub fn typescript_workspace_checked(&self) -> bool {
        self.typescript_workspace_checked
    }

    /// True when the importer's own tsconfig resolution produced no target:
    /// either nothing resolved at all, or only the TypeScript workspace
    /// fallback filled `resolver_target` after that resolution missed. A
    /// tsconfig `paths` pattern that owns the specifier decides the outcome
    /// in that case; the workspace package must not claim it instead.
    pub fn bare_resolver_missed(&self) -> bool {
        self.typescript_workspace_checked || self.resolver_target.is_none()
    }

    pub fn is_unresolved_external(&self) -> bool {
        self.resolver_target.is_none()
            && self.workspace_target.is_none()
            && !self.workspace_recognized
    }

    #[doc(hidden)]
    pub fn unresolved() -> Self {
        Self {
            possible_targets: Vec::new(),
            resolver_target: None,
            workspace_target: None,
            workspace_recognized: false,
            typescript_workspace_checked: false,
        }
    }
}

/// Request-scoped memo table shared by graph consumers that classify imports.
///
/// The cache owns only resolution outcomes, so sharing it does not make lazy
/// traversal prepare any other graph consumer.
#[derive(Default)]
pub struct ImportResolutionCache {
    raw_entries: DashMap<ResolveKey, Option<PathBuf>, rustc_hash::FxBuildHasher>,
    final_entries: DashMap<ClassificationKey, ImportClassification, rustc_hash::FxBuildHasher>,
    classifications: std::sync::atomic::AtomicUsize,
    requests: std::sync::atomic::AtomicUsize,
    shares_exact_scopes: bool,
    // Catalog selection depends only on the importer, so exact-scope sharers reuse it.
    importer_selections: Arc<ImporterSelectionCache>,
    catalog: std::sync::atomic::AtomicUsize,
}

impl ImportResolutionCache {
    /// Share raw results between resolvers whose exact visibility scopes differ.
    /// Callers must prove the later scope is a subset of the earlier one and
    /// that every cached positive target stays visible in it, so a
    /// first-visible candidate in the earlier scope stays first in the later.
    pub fn sharing_exact_scopes() -> Self {
        Self {
            shares_exact_scopes: true,
            ..Self::default()
        }
    }

    pub(crate) fn shares_exact_scopes(&self) -> bool {
        self.shares_exact_scopes
    }

    /// Exact-scope caches hold catalog selection indexes and resolutions, so
    /// they bind to the first catalog that attaches and refuse any other.
    fn binds_catalog(&self, catalog: &TsConfigCatalog) -> bool {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        let address = std::ptr::from_ref(catalog) as usize;
        !self.shares_exact_scopes
            || self
                .catalog
                .compare_exchange(0, address, AcqRel, Acquire)
                .map_or_else(|bound| bound == address, |_| true)
    }

    fn attach_to<'a>(&'a self, mut scoped: ScopedImportResolver<'a>) -> ScopedImportResolver<'a> {
        if !self.binds_catalog(scoped.catalog) {
            return scoped;
        }
        if self.shares_exact_scopes {
            scoped.importer_selections = Arc::clone(&self.importer_selections);
        }
        if let Some(resolver) = scoped.fixed_resolver.as_mut() {
            resolver.shared_cache = Some(self);
        }
        scoped.shared_cache = Some(self);
        scoped
    }

    pub fn clear(&self) {
        self.raw_entries.clear();
        self.final_entries.clear();
    }

    #[doc(hidden)]
    pub fn classification_count(&self) -> usize {
        self.classifications
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn request_count(&self) -> usize {
        self.requests.load(std::sync::atomic::Ordering::Relaxed)
    }
}
