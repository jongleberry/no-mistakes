use super::{BaselineEntry, BaselineSite};
use std::collections::{BTreeMap, BTreeSet};

type EntryKey = (String, String, String);
type ProfileCounts = BTreeMap<BTreeSet<String>, usize>;

#[derive(Default)]
pub(super) struct EntryIndex(BTreeMap<EntryKey, ProfileCounts>);

impl EntryIndex {
    pub(super) fn extend(&mut self, entries: Vec<BaselineEntry>) {
        for entry in entries {
            *self
                .0
                .entry((entry.kind, entry.file, entry.fingerprint))
                .or_default()
                .entry(entry.analysis_profiles)
                .or_default() += entry.count;
        }
    }

    pub(super) fn consume(&mut self, site: &mut BaselineSite) -> bool {
        let key = (
            site.kind.clone(),
            site.file.clone(),
            site.fingerprint.clone(),
        );
        let Some(buckets) = self.0.get_mut(&key) else {
            return false;
        };
        let Some(profiles) = take_best_profile_bucket(buckets, &site.analysis_profiles) else {
            return false;
        };
        site.analysis_profiles.extend(profiles);
        if buckets.is_empty() {
            self.0.remove(&key);
        }
        true
    }

    pub(super) fn record(&mut self, site: &BaselineSite) {
        *self
            .0
            .entry((
                site.kind.clone(),
                site.file.clone(),
                site.fingerprint.clone(),
            ))
            .or_default()
            .entry(site.analysis_profiles.clone())
            .or_default() += 1;
    }

    pub(super) fn into_entries(self) -> Vec<BaselineEntry> {
        self.0
            .into_iter()
            .flat_map(|((kind, file, fingerprint), buckets)| {
                buckets.into_iter().filter(|(_, count)| *count > 0).map(
                    move |(analysis_profiles, count)| BaselineEntry {
                        kind: kind.clone(),
                        file: file.clone(),
                        fingerprint: fingerprint.clone(),
                        count,
                        analysis_profiles,
                    },
                )
            })
            .collect()
    }
}

fn take_best_profile_bucket(
    buckets: &mut ProfileCounts,
    site_profiles: &BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    let mut best = None;
    for (entry_profiles, count) in buckets.iter() {
        if *count == 0 {
            continue;
        }
        let rank = if entry_profiles == site_profiles {
            0
        } else if !site_profiles.is_empty() && site_profiles.is_subset(entry_profiles) {
            1
        } else if entry_profiles.intersection(site_profiles).next().is_some() {
            2
        } else if entry_profiles.is_empty() {
            3
        } else {
            continue;
        };
        let len = entry_profiles.len();
        if best
            .as_ref()
            .is_none_or(|(best_rank, best_len, _)| (rank, len) < (*best_rank, *best_len))
        {
            best = Some((rank, len, entry_profiles));
        }
    }
    let (_, _, profiles) = best?;
    let profiles = profiles.clone();
    let count = buckets.get_mut(&profiles).expect("matched bucket");
    *count -= 1;
    if *count == 0 {
        buckets.remove(&profiles);
    }
    Some(profiles)
}
