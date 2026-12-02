use super::{BaselineEntry, BaselineSite};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct EntryIndex(BTreeMap<(String, String, String), (usize, BTreeSet<String>)>);

impl EntryIndex {
    pub(super) fn extend(&mut self, entries: Vec<BaselineEntry>) {
        for entry in entries {
            let (count, profiles) = self
                .0
                .entry((entry.kind, entry.file, entry.fingerprint))
                .or_default();
            *count += entry.count;
            profiles.extend(entry.analysis_profiles);
        }
    }

    pub(super) fn consume(&mut self, site: &mut BaselineSite) -> bool {
        let key = (
            site.kind.clone(),
            site.file.clone(),
            site.fingerprint.clone(),
        );
        let Some((count, profiles)) = self.0.get_mut(&key).filter(|(count, _)| *count > 0) else {
            return false;
        };
        *count -= 1;
        site.analysis_profiles.extend(profiles.iter().cloned());
        true
    }

    pub(super) fn record(&mut self, site: &BaselineSite) {
        let key = (
            site.kind.clone(),
            site.file.clone(),
            site.fingerprint.clone(),
        );
        let (count, profiles) = self.0.entry(key).or_default();
        *count += 1;
        profiles.extend(site.analysis_profiles.iter().cloned());
    }

    pub(super) fn into_entries(self) -> Vec<BaselineEntry> {
        self.0
            .into_iter()
            .filter(|(_, (count, _))| *count > 0)
            .map(
                |((kind, file, fingerprint), (count, analysis_profiles))| BaselineEntry {
                    kind,
                    file,
                    fingerprint,
                    count,
                    analysis_profiles,
                },
            )
            .collect()
    }
}
