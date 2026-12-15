use no_mistakes::check_runner::{run_all_with_options, AnalysisOptions};
use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn prepared_grouping_dispatch_preserves_select_sites_and_recovery() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-grouping-not-aggregation/fixture");
    let findings = run_filesystem_rules(&base.join("shared-walk"), None).unwrap();
    let mut sites: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-grouping-not-aggregation")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("queries.sql", 1, Some("aggregate-existence-test")),
            ("queries.sql", 4, Some("distinct-join-filter")),
            ("queries.sql", 8, Some("distinct-over-unique-key")),
        ]
    );

    let results = run_all_with_options(
        base.clone(),
        Some(base.join("recovery.yml")),
        None,
        false,
        false,
        AnalysisOptions::default(),
    )
    .unwrap();
    let mut recovered: Vec<_> = results
        .advisories
        .iter()
        .filter(|finding| finding.rule == "postgres-grouping-not-aggregation")
        .map(|finding| {
            let column_label = finding
                .message
                .rsplit_once(" (")
                .and_then(|(_, tail)| tail.strip_suffix(')'));
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
                column_label,
            )
        })
        .collect();
    recovered.sort_unstable();
    assert_eq!(
        recovered,
        [
            (
                "recovery/raw/recovery-controls.sql",
                2,
                Some("distinct-over-unique-key"),
                Some("SQL column 1"),
            ),
            (
                "recovery/raw/recovery-controls.sql",
                6,
                Some("distinct-over-unique-key"),
                Some("SQL column 1"),
            ),
            (
                "recovery/src/recovery-controls.ts",
                6,
                Some("distinct-over-unique-key"),
                Some("source column 5"),
            ),
            (
                "recovery/src/recovery-controls.ts",
                10,
                Some("distinct-over-unique-key"),
                Some("source column 5"),
            ),
        ]
    );
}
