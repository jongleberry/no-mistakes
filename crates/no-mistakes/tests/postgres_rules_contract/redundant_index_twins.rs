use no_mistakes::check_runner::{run_all_with_options, AnalysisOptions};
use std::path::Path;

#[test]
fn prepared_redundant_index_narrower_partial_twins_dispatch_preserves_advisories_and_rules() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index");
    let root = base.join("fixture/narrower-partial-twins");

    let results = run_all_with_options(
        root.clone(),
        Some(base.join("configs/narrower-partial-twins.yml")),
        None,
        false,
        false,
        AnalysisOptions::default(),
    )
    .unwrap();
    assert_eq!(results.advisories.len(), 14, "{:#?}", results.advisories);
    assert_eq!(results.rules.len(), 8, "{:#?}", results.rules);
    assert!(
        results.advisories.iter().any(|finding| {
            finding.rule == "postgres-redundant-index"
                && finding.file == "migrations/001.sql"
                && finding.line == 3
                && finding.message.contains("events.premium_owner")
        }),
        "{:#?}",
        results.advisories
    );
    assert!(
        results.advisories.iter().any(|finding| {
            finding.rule == "postgres-redundant-index"
                && finding.file == "schema.json"
                && finding.line == 8
                && finding.message.contains("events.generated_owner")
        }),
        "{:#?}",
        results.advisories
    );
    assert!(
        results.advisories.iter().all(|finding| {
            !finding.message.contains("events.excluded_owner")
                && !finding.message.contains("events.trial_owner")
        }),
        "{:#?}",
        results.advisories
    );

    let excluded = run_all_with_options(
        root,
        Some(base.join("configs/narrower-partial-twins-excluded-catalog.yml")),
        None,
        false,
        false,
        AnalysisOptions::default(),
    )
    .unwrap();
    assert!(excluded.advisories.is_empty(), "{:#?}", excluded.advisories);
    assert!(excluded.rules.is_empty(), "{:#?}", excluded.rules);
}
