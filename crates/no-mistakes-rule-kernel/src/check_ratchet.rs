//! Profile-aware matching and report construction for the shared check baseline.

mod document;
mod entries;
mod growth;

use document::VERSION;
pub use document::{fingerprint, fingerprint_bytes, validate};
use entries::EntryIndex;
pub use growth::{BaselineGrowth, BaselineWriteMode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Coverage of the producers that were enabled for the current check.
pub trait Coverage {
    fn is_complete(&self) -> bool;
    fn retain_unchecked_profiles(&self, site: &BaselineSite, profiles: &mut BTreeSet<String>);
    fn retain_unchecked_entry(&self, entry: &mut BaselineEntry) -> bool;
    fn can_transfer_owner_profile(
        &self,
        _site: &BaselineSite,
        _entry_profiles: &BTreeSet<String>,
    ) -> bool {
        false
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BaselineEntry {
    pub kind: String,
    pub file: String,
    pub fingerprint: String,
    pub count: usize,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub analysis_profiles: BTreeSet<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineDocument {
    pub version: u32,
    pub entries: Vec<BaselineEntry>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineSite {
    pub kind: String,
    pub file: String,
    /// Source location when the persisted baseline key is synthetic.
    #[serde(skip)]
    pub diagnostic_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub fingerprint: String,
    /// Pre-upgrade fingerprints accepted during matching and migrated on write.
    #[serde(skip)]
    pub legacy_fingerprints: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exemption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip)]
    pub analysis_profiles: BTreeSet<String>,
}

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineCounts {
    pub new: usize,
    pub baselined: usize,
    pub exempted: usize,
    pub stale: usize,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineReport {
    pub baseline_file: String,
    pub baseline_updated: bool,
    pub counts: BTreeMap<String, BaselineCounts>,
    pub new: Vec<BaselineSite>,
    pub baselined: Vec<BaselineSite>,
    pub exempted: Vec<BaselineSite>,
    pub stale: Vec<BaselineEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub growth: Vec<BaselineGrowth>,
}

impl BaselineReport {
    pub fn has_failures(&self) -> bool {
        !self.new.is_empty() || !self.stale.is_empty()
    }

    pub fn compare(
        file: String,
        baseline: Vec<BaselineEntry>,
        mut sites: Vec<BaselineSite>,
        coverage: &impl Coverage,
    ) -> (Self, Vec<BaselineEntry>) {
        sites.sort_by(|a, b| {
            (&a.kind, &a.file, a.line, &a.fingerprint).cmp(&(
                &b.kind,
                &b.file,
                b.line,
                &b.fingerprint,
            ))
        });
        let mut remaining = EntryIndex::default();
        remaining.extend(baseline);
        let matches = remaining.match_sites(&sites, coverage);
        let mut report = Self {
            baseline_file: file,
            ..Self::default()
        };
        for (mut site, matched) in sites.into_iter().zip(matches) {
            let counts = report.counts.entry(site.kind.clone()).or_default();
            if site.exemption.is_some() {
                counts.exempted += 1;
                report.exempted.push(site);
                continue;
            }
            if let Some(mut matched_profiles) = matched {
                coverage.retain_unchecked_profiles(&site, &mut matched_profiles);
                site.analysis_profiles.extend(matched_profiles);
                counts.baselined += 1;
                report.baselined.push(site);
            } else {
                counts.new += 1;
                report.new.push(site);
            }
        }
        let mut unchecked = Vec::new();
        if coverage.is_complete() {
            for mut entry in remaining.into_entries() {
                if coverage.retain_unchecked_entry(&mut entry) {
                    unchecked.push(entry);
                } else {
                    report.stale.push(entry);
                }
            }
            for entry in &report.stale {
                report.counts.entry(entry.kind.clone()).or_default().stale += entry.count;
            }
        }
        (report, unchecked)
    }

    pub fn document(&self, initialize: bool, unchecked: Vec<BaselineEntry>) -> BaselineDocument {
        let mut counts = EntryIndex::default();
        counts.extend(unchecked);
        let initial = self.new.iter().filter(|_| initialize);
        for site in self.baselined.iter().chain(initial) {
            counts.record(site);
        }
        BaselineDocument {
            version: VERSION,
            entries: counts.into_entries(),
        }
    }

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

    /// Mark a refresh of an existing baseline as written.
    pub fn mark_refresh_written(self) -> Self {
        self.finish_written()
    }

    fn finish_written(mut self) -> Self {
        for entry in self.stale.drain(..) {
            self.counts
                .get_mut(&entry.kind)
                .expect("stale kind was counted")
                .stale = 0;
        }
        self.counts
            .retain(|_, counts| counts.new + counts.baselined + counts.exempted > 0);
        self.baseline_updated = true;
        self
    }
}

#[cfg(test)]
mod tests;
