use no_mistakes_core::check_ratchet::advisories;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::Path;

#[test]
fn query_reached_per_item_baseline_survives_forwarded_helper_line_moves() {
    use no_mistakes_core::check_ratchet::{BaselineCoverage, BaselineReport};
    let root = Path::new("/repo");
    let config = NoMistakesConfig {
        rules: vec![
            serde_yaml::from_str("rule: query-reached-per-item\nscope: repository\n").unwrap(),
        ],
        ..Default::default()
    };
    let coverage = BaselineCoverage::planned(root, &config, &Default::default()).unwrap();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let facts = Default::default();
    let sites = |line: Option<usize>| {
        let path = line
            .map(|n| format!("assemble → execute (pages.mts:{n}) → "))
            .unwrap_or_default();
        let suffix = line
            .map(|n| format!(" via load → assemble → execute (pages.mts:{n})"))
            .unwrap_or_default();
        let cases = [
            (
                format!("batch: per-item callback argument `load` reaches `postgres` via replay → load → {path}write"),
                Some(format!("postgres: replay → load → {path}write")),
            ),
            (
                format!("batch: per-item callback argument `load` reaches `postgres` via load → {path}write"),
                Some(format!("postgres: load → {path}write")),
            ),
            (
                format!("per-item callback argument to `load` has an unresolved target{suffix}"),
                None,
            ),
            (
                format!("per-item callback argument to `load` has an unresolved target{suffix} (occurrence 1)"),
                None,
            ),
            (
                format!("per-item callback argument to `load` has an unresolved target{suffix} (occurrence 2)"),
                None,
            ),
        ];
        let findings = cases.map(|(message, target)| RuleFinding {
            rule: "query-reached-per-item".into(),
            file: "entry.mts".into(),
            line: 1,
            message,
            import: Some("load".into()),
            target,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
        advisories::sites(
            root,
            &sources,
            &facts,
            &config,
            &findings,
            &[],
            &mut Default::default(),
        )
    };
    for before in [None, Some(5)] {
        let (initial, unchecked) =
            BaselineReport::compare("baseline.json".into(), vec![], sites(before), &coverage);
        let baseline = initial.document(true, unchecked);
        let (report, _) = BaselineReport::compare(
            "baseline.json".into(),
            baseline.entries,
            sites(Some(12)),
            &coverage,
        );
        assert!(!report.has_failures(), "{report:?}");
        assert_eq!(report.baselined.len(), 5);
        assert!(report.baselined.iter().all(|site| site
            .message
            .as_deref()
            .unwrap()
            .contains("pages.mts:12")));
    }

    let legacy_entries: Vec<_> = sites(Some(5))
        .into_iter()
        .map(|site| no_mistakes_core::check_ratchet::BaselineEntry {
            kind: site.kind,
            file: site.file,
            fingerprint: site.legacy_fingerprints[0].clone(),
            count: 1,
            analysis_profiles: Default::default(),
        })
        .collect();
    let (migrated, unchecked) = BaselineReport::compare(
        "baseline.json".into(),
        legacy_entries,
        sites(Some(12)),
        &coverage,
    );
    assert!(!migrated.has_failures(), "{migrated:?}");
    assert_eq!(migrated.baselined.len(), 5);
    assert_eq!(
        migrated
            .document(false, unchecked)
            .entries
            .iter()
            .map(|entry| entry.count)
            .sum::<usize>(),
        5
    );
}

#[test]
fn legacy_detail_and_helper_line_stripping_handle_file_scope_and_malformed_brackets() {
    use no_mistakes_core::check_ratchet::advisories::legacy::{detail, without_helper_lines};

    assert_eq!(detail("a.ts", None, "a.ts: empty"), "empty");
    assert_eq!(detail("a.ts", Some(3), "a.ts:3: bad"), "bad");
    assert_eq!(
        without_helper_lines("bad; helper lines [2, 4] tail"),
        "bad tail"
    );
    assert_eq!(
        without_helper_lines("bad; helper lines [2"),
        "bad; helper lines [2"
    );
    assert_eq!(
        without_helper_lines("bad; helper lines [a]"),
        "bad; helper lines [a]"
    );
}
