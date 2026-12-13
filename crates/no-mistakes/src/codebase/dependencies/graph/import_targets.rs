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
}

impl FileImportTargets {
    pub(crate) fn get(&self, specifier: &str) -> Option<&ImportTarget> {
        self.records
            .get(specifier)
            .and_then(|records| records.aggregate.as_ref())
            .map(|record| &record.target)
    }

    pub(crate) fn get_for_kind(
        &self,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&ImportTarget> {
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

    fn merge(&mut self, specifier: String, kind: ImportKind, next: ImportTargetRecord) {
        let records = self.records.entry(specifier).or_default();
        match records.by_kind.entry(kind) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                merge_record(entry.get_mut(), next.clone());
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(next.clone());
            }
        }
        if let Some(aggregate) = &mut records.aggregate {
            merge_record(aggregate, next);
        } else {
            records.aggregate = Some(next);
        }
    }
}

fn merge_record(current: &mut ImportTargetRecord, next: ImportTargetRecord) {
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
        }
    }
}

pub(crate) fn merge_import_target_for_kind(
    map: &mut ImportTargetMap,
    importer: &Path,
    specifier: impl Into<String>,
    kind: ImportKind,
    next: impl Into<ImportTargetRecord>,
) {
    map.entry(importer.to_path_buf())
        .or_default()
        .merge(specifier.into(), kind, next.into());
}

impl DepGraph {
    pub(crate) fn injected_targets(&self, file: &Path) -> &[PathBuf] {
        self.import_targets.get(file).map_or(&[], |targets| &targets.injected)
    }

    pub(crate) fn import_target(&self, importer: &Path, specifier: &str) -> Option<&ImportTarget> {
        self.import_targets.get(importer)?.get(specifier)
    }

    pub(crate) fn import_target_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&ImportTarget> {
        self.import_targets
            .get(importer)?
            .get_for_kind(specifier, kind)
    }

    #[doc(hidden)]
    pub fn is_external_node_builtin(&self, importer: &Path, specifier: &str) -> bool {
        // An unmatched bare package may be a runtime-only project alias.
        specifier.starts_with("node:")
            && matches!(
                self.import_target(importer, specifier),
                Some(ImportTarget::External)
            )
    }

    #[doc(hidden)]
    pub fn resolved_import_file(&self, importer: &Path, specifier: &str) -> Option<&Path> {
        match self.import_target(importer, specifier)? {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn resolved_import_file_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&Path> {
        match self.import_target_for_kind(importer, specifier, kind)? {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn local_import_resolutions(
        &self,
    ) -> impl Iterator<Item = (&Path, impl Iterator<Item = (&str, Option<&Path>, ImportKind)>)> {
        self.import_targets.iter().map(|(importer, targets)| {
            let imports = targets.records.iter().flat_map(|(specifier, records)| {
                records.by_kind.iter().filter_map(|(kind, record)| {
                    let resolved = match &record.target {
                        ImportTarget::File(path) if record.dependency_eligible => {
                            Some(path.as_path())
                        }
                        ImportTarget::Unresolved if record.dependency_eligible => None,
                        ImportTarget::File(_)
                        | ImportTarget::Unresolved
                        | ImportTarget::External
                        | ImportTarget::Ambiguous => return None,
                    };
                    Some((specifier.as_str(), resolved, *kind))
                })
            });
            (importer.as_path(), imports)
        })
    }
}
