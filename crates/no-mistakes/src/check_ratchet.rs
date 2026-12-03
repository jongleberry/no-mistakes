use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[doc(hidden)]
pub mod advisories;
mod coverage;
pub use coverage::BaselineCoverage;
pub(crate) use coverage::{annotation_head_profile_id, profile_id};
mod entries;
use entries::EntryIndex;
mod io;
pub use io::BaselineRun;

const VERSION: u32 = 1;
const REQUIRED_PREDICATE_OWNER_PROFILE: &str = "required-predicate-owner:";
pub(crate) const NATIVE_FULL_PROFILE: &str = "native-full";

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub fingerprint: String,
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
}

impl BaselineReport {
    pub fn has_failures(&self) -> bool {
        !self.new.is_empty() || !self.stale.is_empty()
    }

    fn compare(
        file: String,
        baseline: Vec<BaselineEntry>,
        mut sites: Vec<BaselineSite>,
        coverage: &BaselineCoverage,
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
        let matches = remaining.match_sites(&sites);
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
        if let BaselineCoverage::Complete { .. } = coverage {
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

    fn document(&self, initialize: bool, unchecked: Vec<BaselineEntry>) -> BaselineDocument {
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
}

pub(crate) fn fingerprint(parts: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    let mut hash = OFFSET;
    for part in parts {
        let part = part.as_ref();
        for byte in (part.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(part.bytes())
        {
            hash = (hash ^ u128::from(byte)).wrapping_mul(PRIME);
        }
    }
    format!("{hash:032x}")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod coverage_tests;
