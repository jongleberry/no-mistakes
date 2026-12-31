/// Rarely populated per-file import target metadata, boxed out-of-line so
/// ordinary files keep `FileImportTargets` compact.
#[derive(Default)]
pub(crate) struct FileImportExtras {
    pub(crate) ambiguous_exports: Box<[PathBuf]>,
    runtime_callbacks: FxHashMap<(u32, NodeId), RuntimeBodyCallbacks>,
    pub(crate) runtime_members: FxHashMap<String, FxHashMap<String, NodeId>>,
    /// Factory-free runner calls awaiting project-specific Jest resolution.
    pub(crate) manual_mocks: ManualMockLoads,
    unknown_mock_lines: Vec<ManualWarning>,
    pub(crate) injected: Vec<PathBuf>,
    /// Unconfirmed imports retained for test selection alone.
    pub(crate) possible_edges: Vec<Edge>,
    /// `import.meta.glob` alias patterns or bases that no tsconfig path names.
    pub(crate) unresolved_glob_aliases: Vec<(String, u32)>,
    /// Targets matched by readable `import.meta.glob` calls in this file.
    pub(crate) glob_targets: Vec<GlobImportTarget>,
    /// Code-matching parts of `import.meta.glob` calls whose targets are unknown.
    pub(crate) unresolved_globs: Vec<no_mistakes_ts_facts::extract::ComputedGlob>,
    /// Classified prefixes for non-relative template `import()` / `require()` calls.
    pub(crate) template_prefixes: FxHashMap<String, TemplatePrefixTarget>,
}

enum SpecifierImportTargets {
    Single {
        kind: ImportKind,
        in_aggregate: bool,
        record: ImportTargetRecord,
    },
    Multiple {
        aggregate: Option<ImportTargetRecord>,
        by_kind: Vec<(ImportKind, ImportTargetRecord)>,
    },
}

impl SpecifierImportTargets {
    fn new(kind: ImportKind, record: ImportTargetRecord, include_in_aggregate: bool) -> Self {
        Self::Single {
            kind,
            in_aggregate: include_in_aggregate,
            record,
        }
    }

    fn aggregate(&self) -> Option<&ImportTargetRecord> {
        match self {
            Self::Single {
                in_aggregate,
                record,
                ..
            } => in_aggregate.then_some(record),
            Self::Multiple { aggregate, .. } => aggregate.as_ref(),
        }
    }

    fn get_kind(&self, kind: ImportKind) -> Option<&ImportTargetRecord> {
        match self {
            Self::Single { kind: k, record, .. } => (*k == kind).then_some(record),
            Self::Multiple { by_kind, .. } => by_kind
                .iter()
                .find_map(|(k, record)| (*k == kind).then_some(record)),
        }
    }

    fn iter_by_kind(&self) -> SpecifierByKindIter<'_> {
        match self {
            Self::Single { kind, record, .. } => SpecifierByKindIter::Single(Some((kind, record))),
            Self::Multiple { by_kind, .. } => SpecifierByKindIter::Multiple(by_kind.iter()),
        }
    }

    fn values_by_kind(&self) -> impl Iterator<Item = &ImportTargetRecord> {
        self.iter_by_kind().map(|(_, record)| record)
    }

    fn keys_by_kind(&self) -> impl Iterator<Item = &ImportKind> {
        self.iter_by_kind().map(|(kind, _)| kind)
    }

    fn merge(&mut self, kind: ImportKind, next: ImportTargetRecord, include_in_aggregate: bool) {
        if let Self::Single {
            kind: existing_kind,
            in_aggregate,
            record,
        } = self
        {
            if *existing_kind == kind && *in_aggregate == include_in_aggregate {
                merge_record(record, next);
                return;
            }
            let prev_kind = *existing_kind;
            let prev_in_agg = *in_aggregate;
            let prev_record = std::mem::replace(
                record,
                ImportTargetRecord::from(ImportTarget::Unresolved),
            );
            let aggregate = prev_in_agg.then(|| prev_record.clone());
            *self = Self::Multiple {
                aggregate,
                by_kind: vec![(prev_kind, prev_record)],
            };
        }
        let Self::Multiple { aggregate, by_kind } = self else {
            unreachable!()
        };
        if let Some((_, existing)) = by_kind.iter_mut().find(|(k, _)| *k == kind) {
            merge_record(existing, next.clone());
        } else {
            by_kind.push((kind, next.clone()));
        }
        if !include_in_aggregate {
            return;
        }
        if let Some(agg) = aggregate {
            merge_record(agg, next);
        } else {
            *aggregate = Some(next);
        }
    }

    fn shrink_to_fit(&mut self) {
        if let Self::Multiple { by_kind, .. } = self {
            by_kind.shrink_to_fit();
        }
    }
}

enum SpecifierByKindIter<'a> {
    Single(Option<(&'a ImportKind, &'a ImportTargetRecord)>),
    Multiple(std::slice::Iter<'a, (ImportKind, ImportTargetRecord)>),
}

impl<'a> Iterator for SpecifierByKindIter<'a> {
    type Item = (&'a ImportKind, &'a ImportTargetRecord);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Single(item) => item.take(),
            Self::Multiple(iter) => iter.next().map(|(kind, record)| (kind, record)),
        }
    }
}
