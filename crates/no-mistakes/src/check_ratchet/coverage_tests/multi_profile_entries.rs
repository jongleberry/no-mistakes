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

#[test]
fn distinct_profile_buckets_preserve_disjoint_profile_on_partial_refresh() {
    let mut index = EntryIndex::default();
    index.extend(vec![
        entry("fp-shared", 1, &["ts-a"]),
        entry("fp-shared", 1, &["ts-b"]),
        entry("fp-zero", 0, &["ts-a"]),
    ]);

    assert!(index.consume(&mut site("fp-shared", &["ts-a"])));
    assert!(!index.consume(&mut site("fp-shared", &["ts-a"])));
    assert!(!index.consume(&mut site("fp-zero", &["ts-a"])));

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

    assert!(index.consume(&mut site("fp-rank", &["a", "b"])));
    assert!(index.consume(&mut site("fp-rank", &["a", "b"])));
    assert!(index.consume(&mut site("fp-rank", &["a", "d"])));
    assert!(index.consume(&mut site("fp-rank", &["z"])));
    assert!(!index.consume(&mut site("fp-rank", &["z"])));

    let mut only_profiled = EntryIndex::default();
    only_profiled.extend(vec![entry("fp-only", 1, &["ts-a"])]);
    assert!(!only_profiled.consume(&mut site("fp-only", &[])));

    let mut recorded = EntryIndex::default();
    recorded.record(&site("fp-rec", &["ts-a"]));
    recorded.record(&site("fp-rec", &["ts-b"]));
    let entries = recorded.into_entries();
    assert_eq!(entries.len(), 2);
}

#[test]
fn consumed_allowance_keeps_profiles_outside_the_current_run() {
    let mut index = EntryIndex::default();
    index.extend(vec![entry("shared", 1, &["a", "b"])]);
    let mut observed = site("shared", &["a"]);
    assert!(index.consume(&mut observed));

    let mut refreshed = EntryIndex::default();
    refreshed.record(&observed);
    assert!(refreshed.consume(&mut site("shared", &["b"])));
}
