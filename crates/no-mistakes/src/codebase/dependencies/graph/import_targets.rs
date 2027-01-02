#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportTarget<P = Arc<Path>> {
    File(P),
    /// A node builtin or external package. It cannot import a project module.
    External,
    Unresolved,
    Ambiguous,
}
pub type ImportTargetMap = FxHashMap<Arc<Path>, FileImportTargets>;
include!("import_targets_dynamic.rs");
include!("import_targets_extras.rs");

#[derive(Default)]
pub struct FileImportTargets {
    used_exports: Box<[Option<Arc<Path>>]>,
    records: FxHashMap<Arc<str>, SpecifierImportTargets>,
    extras: Option<Box<FileImportExtras>>,
    // Lazy runner mappings need the emitted load after the resolver is gone.
    static_require: bool,
    literal_dynamic_imports: bool,
}

#[derive(Clone)]
pub struct ImportTargetRecord {
    target: ImportTarget<Arc<Path>>,
    // A paths alias can shadow a distinct runtime workspace entry.
    workspace_entry: Option<FileNode>,
    runtime_preference: RuntimePreference,
    dependency_eligible: bool,
    literal_require_export: bool,
    graph_edges: u8,
}

pub(crate) const ORDERED_IMPORT_EDGES: [EdgeKind; 7] = [
    EdgeKind::Import,
    EdgeKind::TypeImport,
    EdgeKind::DynamicImport,
    EdgeKind::ConditionalDynamicImport,
    EdgeKind::Require,
    EdgeKind::ConditionalRequire,
    EdgeKind::RequireResolve,
];

pub(crate) const fn import_edge_bit(kind: EdgeKind) -> u8 {
    match kind {
        EdgeKind::Import => 1 << 0,
        EdgeKind::TypeImport => 1 << 1,
        EdgeKind::DynamicImport => 1 << 2,
        EdgeKind::ConditionalDynamicImport => 1 << 3,
        EdgeKind::Require => 1 << 4,
        EdgeKind::RequireResolve => 1 << 5,
        EdgeKind::ConditionalRequire => 1 << 6,
        _ => 0,
    }
}

impl FileImportTargets {
    /// The warning is per importer. Require evidence for the traversed edge
    /// and reject a partial answer even when another specifier reaches it.
    pub(crate) fn proves_dynamic_target(&self, parent: &Path) -> bool {
        // A single resolved file can still have runtime alternatives, e.g. moduleSuffixes.
        if !self.literal_dynamic_imports || self.extras().is_some_and(|extras| {
            extras.possible_edges.iter().any(|(_, _, kind)| {
                matches!(kind, EdgeKind::DynamicImport | EdgeKind::ConditionalDynamicImport)
            })
        }) {
            return false;
        }
        let mut found = false;
        for record in self.records.values().filter_map(|r| r.get_kind(ImportKind::Dynamic)) {
            if record.workspace_entry.is_some() {
                return false;
            }
            match &record.target {
                ImportTarget::External => continue,
                ImportTarget::File(target) if record.graph_edges == import_edge_bit(EdgeKind::DynamicImport) => {
                    found |= target.as_ref() == parent;
                }
                ImportTarget::File(_) | ImportTarget::Unresolved | ImportTarget::Ambiguous => return false,
            }
        }
        found
    }

    pub(crate) fn extras(&self) -> Option<&FileImportExtras> {
        self.extras.as_deref()
    }

    pub(crate) fn extras_mut(&mut self) -> &mut FileImportExtras {
        self.extras.get_or_insert_with(Box::default)
    }

    fn record_static_load(
        &mut self,
        resolver: &dyn ImportResolution,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        importer: &Path,
    ) {
        self.static_require = crate::codebase::ts_resolver::workspace_import_kind(
            resolver, workspace, importer, ImportKind::Static,
        ) == ImportKind::Require;
    }

    fn emitted_load(&self, kind: &ImportKind) -> ImportKind {
        if self.static_require && *kind == ImportKind::Static { ImportKind::Require } else { *kind }
    }

    pub fn get(&self, specifier: &str) -> Option<&ImportTarget<Arc<Path>>> {
        self.records
            .get(specifier)
            .and_then(SpecifierImportTargets::aggregate)
            .map(|record| &record.target)
    }

    pub fn get_for_kind(
        &self,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&ImportTarget<Arc<Path>>> {
        self.record_for_kind(specifier, kind)
            .map(|record| &record.target)
    }

    pub(crate) fn record_for_kind(
        &self,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&ImportTargetRecord> {
        self.records.get(specifier)?.get_kind(kind)
    }

    fn merge(
        &mut self,
        specifier: Arc<str>,
        kind: ImportKind,
        next: ImportTargetRecord,
        include_in_aggregate: bool,
    ) {
        match self.records.entry(specifier) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.get_mut().merge(kind, next, include_in_aggregate);
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(SpecifierImportTargets::new(kind, next, include_in_aggregate));
            }
        }
    }

    pub(crate) fn shrink_to_fit(&mut self) {
        for value in self.records.values_mut() {
            value.shrink_to_fit();
        }
        self.records.shrink_to_fit();
    }
}

fn merge_record(current: &mut ImportTargetRecord, next: ImportTargetRecord) {
    if current.runtime_preference != next.runtime_preference {
        current.runtime_preference = RuntimePreference::Resolved;
    }
    current.literal_require_export &= next.literal_require_export;
    current.workspace_entry = current.workspace_entry.take().or(next.workspace_entry);
    current.graph_edges |= next.graph_edges;
    if current.target == next.target {
        current.dependency_eligible |= next.dependency_eligible;
    } else {
        current.target = ImportTarget::Ambiguous;
    }
}

include!("import_pass.rs");

impl From<ImportTarget<Arc<Path>>> for ImportTargetRecord {
    fn from(target: ImportTarget<Arc<Path>>) -> Self {
        Self {
            target,
            workspace_entry: None,
            runtime_preference: RuntimePreference::Resolved,
            dependency_eligible: true,
            literal_require_export: false,
            graph_edges: 0,
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn merge_import_target_for_kind(
    map: &mut ImportTargetMap,
    importer: Arc<Path>,
    specifier: Arc<str>,
    kind: ImportKind,
    next: impl Into<ImportTargetRecord>,
    include_in_aggregate: bool,
) {
    map.entry(importer).or_default().merge(
        specifier, kind, next.into(), include_in_aggregate,
    );
}
