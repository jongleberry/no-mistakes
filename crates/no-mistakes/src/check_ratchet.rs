use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[doc(hidden)]
pub mod advisories;
mod coverage;
pub use coverage::BaselineCoverage;
mod io;
pub use io::BaselineRun;

const VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BaselineEntry {
    pub kind: String,
    pub file: String,
    pub fingerprint: String,
    pub count: usize,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineDocument {
    pub version: u32,
    pub entries: Vec<BaselineEntry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineSite {
    pub kind: String,
    pub file: String,
    pub line: usize,
    pub fingerprint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exemption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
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
        coverage: BaselineCoverage,
    ) -> (Self, Vec<BaselineEntry>) {
        sites.sort_by(|a, b| {
            (&a.kind, &a.file, a.line, &a.fingerprint).cmp(&(
                &b.kind,
                &b.file,
                b.line,
                &b.fingerprint,
            ))
        });
        let mut remaining = index(baseline);
        let mut report = Self {
            baseline_file: file,
            ..Self::default()
        };
        for site in sites {
            let counts = report.counts.entry(site.kind.clone()).or_default();
            if site.exemption.is_some() {
                counts.exempted += 1;
                report.exempted.push(site);
                continue;
            }
            let key = (&site.kind, &site.file, &site.fingerprint);
            let left = remaining
                .get_mut(key.0)
                .and_then(|files| files.get_mut(key.1))
                .and_then(|entries| entries.get_mut(key.2));
            if let Some(left) = left.filter(|left| **left > 0) {
                *left -= 1;
                counts.baselined += 1;
                report.baselined.push(site);
            } else {
                counts.new += 1;
                report.new.push(site);
            }
        }
        let mut unchecked = Vec::new();
        if let BaselineCoverage::Complete { .. } = coverage {
            (report.stale, unchecked) = entries(remaining)
                .into_iter()
                .partition(|entry| coverage.checked(entry));
            for entry in &report.stale {
                report.counts.entry(entry.kind.clone()).or_default().stale += entry.count;
            }
        }
        (report, unchecked)
    }

    fn document(&self, initialize: bool) -> BaselineDocument {
        let mut counts = EntryIndex::new();
        let initial = self.new.iter().filter(|_| initialize);
        for site in self.baselined.iter().chain(initial) {
            *counts
                .entry(site.kind.clone())
                .or_default()
                .entry(site.file.clone())
                .or_default()
                .entry(site.fingerprint.clone())
                .or_default() += 1;
        }
        BaselineDocument {
            version: VERSION,
            entries: entries(counts),
        }
    }
}

type EntryIndex = BTreeMap<String, BTreeMap<String, BTreeMap<String, usize>>>;

fn index(entries: Vec<BaselineEntry>) -> EntryIndex {
    let mut result = EntryIndex::new();
    for entry in entries {
        result
            .entry(entry.kind)
            .or_default()
            .entry(entry.file)
            .or_default()
            .insert(entry.fingerprint, entry.count);
    }
    result
}

fn entries(index: EntryIndex) -> Vec<BaselineEntry> {
    index
        .into_iter()
        .flat_map(|(kind, files)| {
            files.into_iter().flat_map(move |(file, entries)| {
                let kind = kind.clone();
                entries.into_iter().filter(|(_, count)| *count > 0).map(
                    move |(fingerprint, count)| BaselineEntry {
                        kind: kind.clone(),
                        file: file.clone(),
                        fingerprint,
                        count,
                    },
                )
            })
        })
        .collect()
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
