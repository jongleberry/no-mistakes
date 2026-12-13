use super::{
    fingerprint, validate, BaselineDocument, BaselineEntry, BaselineReport, BaselineSite, Coverage,
    EntryIndex, VERSION,
};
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
        diagnostic_file: None,
        kind: "sql".to_string(),
        file: "src/db.ts".to_string(),
        line: Some(1),
        fingerprint: fp.to_string(),
        legacy_fingerprints: Vec::new(),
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

struct TestCoverage {
    complete: bool,
}

impl Coverage for TestCoverage {
    fn is_complete(&self) -> bool {
        self.complete
    }

    fn retain_unchecked_profiles(&self, _site: &BaselineSite, _profiles: &mut BTreeSet<String>) {}

    fn retain_unchecked_entry(&self, entry: &mut BaselineEntry) -> bool {
        assert!(
            self.complete,
            "incomplete coverage must not classify remaining entries"
        );
        entry
            .analysis_profiles
            .retain(|profile| profile == "unchecked");
        !entry.analysis_profiles.is_empty()
    }
}

#[test]
fn overlapping_allowances_match_in_either_source_order() {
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
            &TestCoverage { complete: false },
        );
        assert_eq!(report.baselined.len(), 2);
        assert!(report.new.is_empty());
    }
}

#[test]
fn version_one_fingerprint_pins_input_framing() {
    assert_eq!(
        fingerprint(["postgres", "SELECT 1", "low"]),
        "20be7c9140da235becc2f4c7acb1a4e8"
    );
}

#[test]
fn validate_document_rejects_every_malformed_entry_shape() {
    let valid_entry = BaselineEntry {
        kind: "unanalyzable".to_string(),
        file: "src/a.ts".to_string(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    let check_err = |version, entries| {
        assert!(validate(&BaselineDocument { version, entries }).is_err());
    };
    check_err(VERSION + 1, vec![valid_entry.clone()]);
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "../escape.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "src//a.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "unknown-kind".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "advisory:   ".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            fingerprint: "A".repeat(32),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            count: 0,
            ..valid_entry.clone()
        }],
    );
    check_err(VERSION, vec![valid_entry.clone(), valid_entry]);
}

#[test]
fn refresh_prunes_stale_entries_without_accepting_new_sites() {
    let coverage = TestCoverage { complete: true };
    let mut exempt = site("fp-exempt", &[]);
    exempt.exemption = Some("waived".into());
    let (report, unchecked) = BaselineReport::compare(
        "baseline.json".into(),
        vec![
            entry("fp-stale", 2, &[]),
            entry("fp-mixed", 3, &["checked", "unchecked"]),
        ],
        vec![site("fp-new", &[]), exempt],
        &coverage,
    );

    assert_eq!(report.counts["sql"].stale, 2);
    assert_eq!(report.stale[0].fingerprint, "fp-stale");
    assert_eq!(
        report.document(false, unchecked).entries,
        vec![entry("fp-mixed", 3, &["unchecked"])]
    );

    let report = report.mark_refresh_written();
    assert!(report.baseline_updated);
    assert!(report.has_failures());
    assert!(report.stale.is_empty());
    assert_eq!(report.counts["sql"].stale, 0);
    assert_eq!(report.new[0].fingerprint, "fp-new");
    assert_eq!(report.exempted[0].fingerprint, "fp-exempt");
}

#[test]
fn initial_write_moves_current_sites_to_baselined() {
    let coverage = TestCoverage { complete: true };
    let fp = fingerprint(["current"]);
    let mut current = site(&fp, &["active"]);
    current.kind = "unanalyzable".into();
    let (report, unchecked) =
        BaselineReport::compare("baseline.json".into(), Vec::new(), vec![current], &coverage);
    let document = report.document(true, unchecked);
    validate(&document).expect("first baseline document must be valid");
    let mut expected = entry(&fp, 1, &["active"]);
    expected.kind = "unanalyzable".into();
    assert_eq!(document.entries, vec![expected]);

    let report = report.mark_initial_write(document.entries, &coverage);
    assert!(report.baseline_updated);
    assert!(!report.has_failures());
    assert_eq!(report.counts["unanalyzable"].baselined, 1);
    assert_eq!(report.baselined[0].fingerprint, fp);
}

#[test]
fn legacy_fingerprints_match_after_exact_and_migrate_on_document() {
    let coverage = TestCoverage { complete: true };
    let mut exact = site("fp-new", &["a"]);
    exact.legacy_fingerprints = vec!["fp-legacy".into()];
    let mut migrated = site("fp-migrated", &["a"]);
    migrated.line = Some(2);
    migrated.legacy_fingerprints = vec!["fp-missing".into(), "fp-legacy".into()];
    let mut added = site("fp-added", &["a"]);
    added.line = Some(3);
    added.legacy_fingerprints = vec!["fp-other".into()];

    let (report, unchecked) = BaselineReport::compare(
        "baseline.json".into(),
        vec![entry("fp-new", 1, &["a"]), entry("fp-legacy", 1, &[])],
        vec![exact, migrated, added],
        &coverage,
    );
    assert_eq!(report.counts["sql"].baselined, 2);
    assert_eq!(report.counts["sql"].new, 1);
    assert_eq!(report.counts["sql"].stale, 0);
    assert_eq!(report.new[0].fingerprint, "fp-added");

    let document = report.document(false, unchecked);
    assert_eq!(
        document.entries,
        vec![entry("fp-migrated", 1, &["a"]), entry("fp-new", 1, &["a"]),]
    );
}
