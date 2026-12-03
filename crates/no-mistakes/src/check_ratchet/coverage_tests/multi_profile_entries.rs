use super::super::entries::EntryIndex;
use super::super::{BaselineEntry, BaselineSite};
use std::collections::BTreeSet;

fn profiles(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

fn entry(fp: &str, count: usize, analysis_profiles: &[&str]) -> BaselineEntry {
    BaselineEntry {
        kind: "sql".to_string(),
        file: "src/db.ts".to_string(),
        fingerprint: fp.to_string(),
        count,
        analysis_profiles: profiles(analysis_profiles),
    }
}

fn site(fp: &str, analysis_profiles: &[&str]) -> BaselineSite {
    BaselineSite {
        kind: "sql".to_string(),
        file: "src/db.ts".to_string(),
        line: Some(1),
        fingerprint: fp.to_string(),
        exemption: None,
        message: None,
        analysis_profiles: profiles(analysis_profiles),
    }
}

fn consume(index: &mut EntryIndex, site: BaselineSite) -> Option<BTreeSet<String>> {
    index.match_sites(&[site]).pop().unwrap()
}

#[test]
fn distinct_profile_buckets_preserve_disjoint_profile_on_partial_refresh() {
    let mut index = EntryIndex::default();
    index.extend(vec![
        entry("fp-shared", 1, &["ts-a"]),
        entry("fp-shared", 1, &["ts-b"]),
        entry("fp-zero", 0, &["ts-a"]),
    ]);

    assert!(consume(&mut index, site("fp-shared", &["ts-a"])).is_some());
    assert!(consume(&mut index, site("fp-shared", &["ts-a"])).is_none());
    assert!(consume(&mut index, site("fp-zero", &["ts-a"])).is_none());

    let remaining = index.into_entries();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].fingerprint, "fp-shared");
    assert_eq!(remaining[0].count, 1);
    assert_eq!(remaining[0].analysis_profiles, profiles(&["ts-b"]));
}

#[test]
fn consume_ranks_exact_then_subset_then_overlap_then_legacy_and_rejects_empty_site() {
    let mut index = EntryIndex::default();
    index.extend(vec![
        entry("fp-rank", 1, &[]),
        entry("fp-rank", 1, &["a", "c"]),
        entry("fp-rank", 1, &["a", "b"]),
        entry("fp-rank", 1, &["a", "b", "retired"]),
    ]);

    assert_eq!(
        consume(&mut index, site("fp-rank", &["a", "b"])),
        Some(profiles(&["a", "b"]))
    );
    assert_eq!(
        consume(&mut index, site("fp-rank", &["a", "b"])),
        Some(profiles(&["a", "b", "retired"]))
    );
    assert_eq!(
        consume(&mut index, site("fp-rank", &["a", "d"])),
        Some(profiles(&["a", "c"]))
    );
    assert_eq!(
        consume(&mut index, site("fp-rank", &["z"])),
        Some(profiles(&[]))
    );
    assert!(consume(&mut index, site("fp-rank", &["z"])).is_none());

    let mut only_profiled = EntryIndex::default();
    only_profiled.extend(vec![entry("fp-only", 1, &["ts-a"])]);
    assert!(consume(&mut only_profiled, site("fp-only", &[])).is_none());

    let mut recorded = EntryIndex::default();
    recorded.record(&site("fp-rec", &["ts-a"]));
    recorded.record(&site("fp-rec", &["ts-b"]));
    let entries = recorded.into_entries();
    assert_eq!(entries.len(), 2);
}

#[test]
fn matching_one_of_two_occurrences_keeps_the_other_allowance() {
    let mut index = EntryIndex::default();
    index.extend(vec![entry("fp-shared", 2, &["a"])]);
    assert!(consume(&mut index, site("fp-shared", &["a"])).is_some());
    let remaining = index.into_entries();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].count, 1);
    assert_eq!(remaining[0].analysis_profiles, profiles(&["a"]));
}

#[test]
fn overlapping_allowances_match_in_either_source_order() {
    use super::super::{BaselineCoverage, BaselineReport};

    for order in [["a", "b"], ["b", "a"]] {
        let sites = order
            .iter()
            .enumerate()
            .map(|(line, profile)| {
                let mut value = site("fp", &[*profile]);
                value.line = Some(line + 1);
                value
            })
            .collect();
        let (report, _) = BaselineReport::compare(
            "baseline.json".into(),
            vec![entry("fp", 1, &["a", "b"]), entry("fp", 1, &["a", "c"])],
            sites,
            &BaselineCoverage::Incomplete,
        );
        assert_eq!(report.baselined.len(), 2);
        assert!(report.new.is_empty());
    }
}
