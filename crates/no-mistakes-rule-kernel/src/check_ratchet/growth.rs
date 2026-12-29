use super::{BaselineEntry, BaselineReport, BaselineSite, Coverage};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BaselineWriteMode {
    #[default]
    ReadOnly,
    Write,
    WriteAllowGrowth,
    Transfer(u128),
}

impl BaselineWriteMode {
    pub fn writes(self) -> bool {
        !matches!(self, Self::ReadOnly)
    }

    pub fn allows_growth(self) -> bool {
        matches!(self, Self::WriteAllowGrowth)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineGrowth {
    pub kind: String,
    pub previous: usize,
    pub current: usize,
    pub added: usize,
    pub files: BTreeMap<String, usize>,
}

pub(super) fn summarize_growth(
    previous_entries: &[BaselineEntry],
    written_entries: &[BaselineEntry],
    added_sites: &[BaselineSite],
) -> Vec<BaselineGrowth> {
    let mut added_by_kind: BTreeMap<String, (usize, BTreeMap<String, usize>)> = BTreeMap::new();
    for site in added_sites {
        let entry = added_by_kind.entry(site.kind.clone()).or_default();
        entry.0 += 1;
        *entry.1.entry(site.file.clone()).or_default() += 1;
    }
    if added_by_kind.is_empty() {
        return Vec::new();
    }
    let previous = count_by_kind(previous_entries);
    let current = count_by_kind(written_entries);
    added_by_kind
        .into_iter()
        .map(|(kind, (added, files))| BaselineGrowth {
            previous: previous.get(kind.as_str()).copied().unwrap_or(0),
            current: current.get(kind.as_str()).copied().unwrap_or(0),
            added,
            files,
            kind,
        })
        .collect()
}

fn count_by_kind(entries: &[BaselineEntry]) -> BTreeMap<&str, usize> {
    let mut totals = BTreeMap::new();
    for entry in entries {
        *totals.entry(entry.kind.as_str()).or_default() += entry.count;
    }
    totals
}

impl BaselineReport {
    /// Mark the first baseline publication as written.
    ///
    /// `initial_entries` must be the validated entries generated from this
    /// report with `initialize=true`. Reusing entries from an already-populated
    /// baseline drops sites that were already baselined before this run.
    pub fn mark_initial_write(
        self,
        initial_entries: Vec<BaselineEntry>,
        coverage: &impl Coverage,
    ) -> Self {
        Self::compare(
            self.baseline_file,
            initial_entries,
            self.new.into_iter().chain(self.exempted).collect(),
            coverage,
        )
        .0
        .finish_written()
    }

    /// Mark a growth-accepting rewrite of an existing baseline as written.
    pub fn mark_growth_written(
        self,
        previous_entries: &[BaselineEntry],
        written_entries: Vec<BaselineEntry>,
        coverage: &impl Coverage,
    ) -> Self {
        let growth = summarize_growth(previous_entries, &written_entries, &self.new);
        let sites: Vec<_> = self
            .baselined
            .into_iter()
            .chain(self.new)
            .chain(self.exempted)
            .collect();
        let mut updated = Self::compare(self.baseline_file, written_entries, sites, coverage)
            .0
            .finish_written();
        updated.growth = growth;
        updated
    }
}
