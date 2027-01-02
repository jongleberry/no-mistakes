use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockInventorySite {
    pub key: String,
    pub file: String,
    pub line: usize,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnanalyzedLockSite {
    pub file: String,
    pub line: usize,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockInventoryBaselineSite {
    pub key: String,
    pub file: String,
    pub category: String,
}

fn default_unanalyzed_count() -> usize {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockInventoryBaselineUnanalyzed {
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub reason: String,
    #[serde(default = "default_unanalyzed_count")]
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockInventoryUnanalyzedDelta {
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub reason: String,
    pub baseline_count: usize,
    pub current_count: usize,
    #[serde(skip)]
    pub growth_lines: BTreeSet<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LockInventoryBaseline {
    pub sites: Vec<LockInventoryBaselineSite>,
    pub unanalyzed: Vec<LockInventoryBaselineUnanalyzed>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockInventoryReport {
    pub sites: Vec<LockInventorySite>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reason_counts: BTreeMap<String, usize>,
    pub counts: BTreeMap<String, usize>,
    pub unanalyzed: Vec<UnanalyzedLockSite>,
    pub unanalyzed_by_reason: BTreeMap<String, usize>,
    pub unanalyzed_by_directory: BTreeMap<String, usize>,
    pub baseline_file: String,
    pub baseline_unanalyzed: bool,
    pub added: Vec<LockInventorySite>,
    pub removed: Vec<LockInventoryBaselineSite>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unmarked: Vec<LockInventorySite>,
    pub unanalyzed_added: Vec<LockInventoryUnanalyzedDelta>,
    pub unanalyzed_removed: Vec<LockInventoryUnanalyzedDelta>,
    pub baseline_updated: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub failed_scans: Vec<UnanalyzedLockSite>,
    /// The byte offset (for a helper call written in the file of its query,
    /// the SQL column) and place of each unmarked site in inserted text, by
    /// file and key. Their findings can read alike, and are still one for each
    /// site.
    #[serde(skip)]
    pub inserted_rows: BTreeMap<(String, String), (usize, usize)>,
    /// Typed executor evidence by inventory key, independent of baseline text.
    #[serde(skip)]
    pub query_gaps: BTreeMap<String, super::QueryGap>,
    #[serde(skip)]
    pub(super) legacy_sites: BTreeMap<String, OriginalKey>,
    #[serde(skip)]
    pub(super) original_keys: BTreeMap<String, OriginalKey>,
    #[serde(skip)]
    pub(super) observed_parse_failures: Vec<UnanalyzedLockSite>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OriginalKey {
    pub group: u128,
    pub changed: bool,
    pub key: String,
}

impl LockInventoryReport {
    pub fn is_clean(&self) -> bool {
        if !self.unmarked.is_empty() {
            return false;
        }
        if self.baseline_unanalyzed {
            self.added.is_empty()
                && self.removed.is_empty()
                && self.unanalyzed_added.is_empty()
                && self.unanalyzed_removed.is_empty()
                && self.failed_scans.is_empty()
        } else {
            self.added.is_empty()
                && self.removed.is_empty()
                && self.unanalyzed.is_empty()
                && self.unanalyzed_removed.is_empty()
        }
    }

    pub fn unanalyzed_baseline_entries(&self) -> Vec<LockInventoryBaselineUnanalyzed> {
        let mut entries: Vec<_> = self
            .unanalyzed
            .iter()
            .map(|gap| LockInventoryBaselineUnanalyzed {
                file: gap.file.clone(),
                key: gap.key.clone(),
                line: gap.key.is_none().then_some(gap.line),
                reason: gap.reason.clone(),
                count: 1,
            })
            .collect();
        entries.sort();
        entries
    }
}
