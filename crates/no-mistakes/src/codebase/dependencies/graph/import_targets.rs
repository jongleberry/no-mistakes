#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImportTarget {
    File(PathBuf),
    /// A node builtin or external package. It cannot import a project module.
    External,
    Unresolved,
    Ambiguous,
}

pub(crate) type ImportTargetMap = FxHashMap<PathBuf, FileImportTargets>;

#[derive(Default)]
pub(crate) struct FileImportTargets {
    injected: Vec<PathBuf>,
    /// `import.meta.glob` alias patterns or bases that no tsconfig path names.
    pub(crate) unresolved_glob_aliases: Vec<(String, u32)>,
    records: FxHashMap<String, SpecifierImportTargets>,
}

#[derive(Default)]
struct SpecifierImportTargets {
    aggregate: Option<ImportTargetRecord>,
    by_kind: FxHashMap<ImportKind, ImportTargetRecord>,
}

#[derive(Clone)]
pub(crate) struct ImportTargetRecord {
    target: ImportTarget,
    // A paths alias can shadow a distinct runtime workspace entry.
    workspace_entry: Option<FileNode>,
    dependency_eligible: bool,
    literal_require_export: bool,
}

impl FileImportTargets {
    pub(crate) fn get(&self, specifier: &str) -> Option<&ImportTarget> {
        self.records
            .get(specifier)
            .and_then(|records| records.aggregate.as_ref())
            .map(|record| &record.target)
    }

    pub(crate) fn get_for_kind(&self, specifier: &str, kind: ImportKind) -> Option<&ImportTarget> {
        self.record_for_kind(specifier, kind)
            .map(|record| &record.target)
    }

    pub(crate) fn record_for_kind(
        &self,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&ImportTargetRecord> {
        self.records.get(specifier)?.by_kind.get(&kind)
    }

    fn merge(
        &mut self,
        specifier: String,
        kind: ImportKind,
        next: ImportTargetRecord,
        include_in_aggregate: bool,
    ) {
        let records = self.records.entry(specifier).or_default();
        match records.by_kind.entry(kind) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                merge_record(entry.get_mut(), next.clone());
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(next.clone());
            }
        }
        if !include_in_aggregate {
            return;
        }
        if let Some(aggregate) = &mut records.aggregate {
            merge_record(aggregate, next);
        } else {
            records.aggregate = Some(next);
        }
    }
}

fn merge_record(current: &mut ImportTargetRecord, next: ImportTargetRecord) {
    current.literal_require_export &= next.literal_require_export;
    current.workspace_entry = current.workspace_entry.take().or(next.workspace_entry);
    if current.target == next.target {
        current.dependency_eligible |= next.dependency_eligible;
    } else {
        current.target = ImportTarget::Ambiguous;
    }
}

pub(crate) struct ImportPass {
    pub(crate) edges: Vec<Edge>,
    pub(crate) targets: ImportTargetMap,
}

impl Default for ImportPass {
    fn default() -> Self {
        Self {
            edges: Vec::new(),
            targets: fx_map(),
        }
    }
}

impl std::ops::Deref for ImportPass {
    type Target = Vec<Edge>;

    fn deref(&self) -> &Self::Target {
        &self.edges
    }
}

impl From<ImportTarget> for ImportTargetRecord {
    fn from(target: ImportTarget) -> Self {
        Self {
            target,
            workspace_entry: None,
            dependency_eligible: true,
            literal_require_export: false,
        }
    }
}

pub(crate) fn merge_import_target_for_kind(
    map: &mut ImportTargetMap,
    importer: &Path,
    specifier: impl Into<String>,
    kind: ImportKind,
    next: impl Into<ImportTargetRecord>,
    include_in_aggregate: bool,
) {
    map.entry(importer.to_path_buf()).or_default().merge(
        specifier.into(),
        kind,
        next.into(),
        include_in_aggregate,
    );
}
