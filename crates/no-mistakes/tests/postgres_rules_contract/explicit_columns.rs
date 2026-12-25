use no_mistakes::check_runner::{run_all_with_options, AnalysisOptions};
use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn explicit_columns_dispatches_prepared_embedded_stars_and_width_advisories() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture");
    let findings = run_filesystem_rules(&base.join("embedded"), None).unwrap();
    let locations: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "postgres-explicit-columns")
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(locations, [("src/query.ts", 4, Some("orders"))]);

    let results = run_all_with_options(
        base.join("system-width"),
        None,
        None,
        false,
        false,
        AnalysisOptions::default(),
    )
    .unwrap();
    assert!(results.rules.is_empty(), "{:#?}", results.rules);
    assert_eq!(results.advisories.len(), 4, "{:#?}", results.advisories);
    assert!(
        results.advisories.iter().any(|finding| {
            finding.rule == "postgres-explicit-columns"
                && finding.file == "queries.mts"
                && finding.line == 3
                && finding
                    .message
                    .contains("column count depends on the PostgreSQL version")
        }),
        "{:#?}",
        results.advisories
    );
}
