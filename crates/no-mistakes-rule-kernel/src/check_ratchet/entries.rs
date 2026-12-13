use super::{BaselineEntry, BaselineSite, Coverage};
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

    pub(super) fn match_sites(
        &mut self,
        sites: &[BaselineSite],
        coverage: &impl Coverage,
    ) -> Vec<Option<BTreeSet<String>>> {
        let mut matches = vec![None; sites.len()];
        self.match_all_tiers(sites, &mut matches, |entry, site| {
            profile_rank(entry, &site.analysis_profiles)
        });
        if coverage.is_complete() {
            self.match_all_tiers(sites, &mut matches, |entry, site| {
                coverage
                    .can_transfer_owner_profile(site, entry)
                    .then_some(0)
            });
        }
        matches
    }

    fn match_all_tiers(
        &mut self,
        sites: &[BaselineSite],
        matches: &mut [Option<BTreeSet<String>>],
        rank: impl Fn(&BTreeSet<String>, &BaselineSite) -> Option<u8>,
    ) {
        self.match_pass(sites, matches, None, &rank);
        let max_legacy = sites
            .iter()
            .filter(|site| site.exemption.is_none())
            .map(|site| site.legacy_fingerprints.len())
            .max()
            .unwrap_or(0);
        for tier in 0..max_legacy {
            self.match_pass(sites, matches, Some(tier), &rank);
        }
    }

    fn match_pass(
        &mut self,
        sites: &[BaselineSite],
        matches: &mut [Option<BTreeSet<String>>],
        tier: Option<usize>,
        rank: &impl Fn(&BTreeSet<String>, &BaselineSite) -> Option<u8>,
    ) {
        let mut groups: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (index, site) in sites.iter().enumerate() {
            if site.exemption.is_some() || matches[index].is_some() {
                continue;
            }
            let Some(fp) = tier.map_or(Some(site.fingerprint.as_str()), |tier| {
                site.legacy_fingerprints
                    .get(tier)
                    .map(String::as_str)
                    .filter(|&legacy| legacy != site.fingerprint.as_str())
            }) else {
                continue;
            };
            groups
                .entry((site.kind.clone(), site.file.clone(), fp.to_owned()))
                .or_default()
                .push(index);
        }
        for (key, mut group) in groups {
            let Some(counts) = self.0.get_mut(&key) else {
                continue;
            };
            group.sort_by_key(|&site| &sites[site].analysis_profiles);
            match_group(counts, sites, &group, matches, rank);
        }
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

fn profile_rank(entry: &BTreeSet<String>, site: &BTreeSet<String>) -> Option<u8> {
    if entry == site {
        Some(0)
    } else if !site.is_empty() && site.is_subset(entry) {
        Some(1)
    } else if !entry.is_disjoint(site) {
        Some(2)
    } else {
        entry.is_empty().then_some(3)
    }
}

fn match_group(
    counts: &mut ProfileCounts,
    sites: &[BaselineSite],
    group: &[usize],
    matches: &mut [Option<BTreeSet<String>>],
    rank: &impl Fn(&BTreeSet<String>, &BaselineSite) -> Option<u8>,
) {
    let mut buckets: Vec<_> = counts.iter_mut().filter(|(_, count)| **count > 0).collect();
    let mut occupants = vec![Vec::new(); buckets.len()];
    let mut assignments = vec![None; group.len()];
    let edges: Vec<Vec<usize>> = group
        .iter()
        .map(|&site| {
            let mut eligible: Vec<_> = buckets
                .iter()
                .enumerate()
                .filter_map(|(id, (profiles, _))| {
                    rank(profiles, &sites[site]).map(|rank| (rank, profiles.len(), id))
                })
                .collect();
            eligible.sort_unstable();
            eligible.into_iter().map(|(_, _, id)| id).collect()
        })
        .collect();
    // Reassign previous matches along an augmenting path when a site has fewer choices.
    for start in 0..group.len() {
        let mut parents = vec![None; buckets.len()];
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(site) = queue.pop_front() {
            let mut free = None;
            for &bucket in &edges[site] {
                if parents[bucket].is_some() {
                    continue;
                }
                parents[bucket] = Some(site);
                if occupants[bucket].len() < *buckets[bucket].1 {
                    free = Some(bucket);
                    break;
                }
                queue.extend(occupants[bucket].iter().copied());
            }
            let Some(mut bucket) = free else { continue };
            loop {
                let owner = parents[bucket].expect("visited bucket has a parent");
                occupants[bucket].push(owner);
                let Some(previous) = assignments[owner].replace(bucket) else {
                    break;
                };
                occupants[previous].retain(|&other| other != owner);
                bucket = previous;
            }
            break;
        }
    }
    for (bucket, occupants) in buckets.iter_mut().zip(occupants) {
        *bucket.1 -= occupants.len();
        for site in occupants {
            matches[group[site]] = Some(bucket.0.clone());
        }
    }
}
