use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn prepared_column_requires_trigger_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-requires-trigger/fixture");
    let fail = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-column-requires-trigger"
                && finding.target.as_deref() == Some("table:orders")
                && finding
                    .message
                    .contains("BEFORE UPDATE FOR EACH ROW trigger executing fn_touch_updated_at()")
        }),
        "{fail:?}"
    );

    let stale = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        stale.iter().any(|finding| {
            finding.rule == "postgres-column-requires-trigger"
                && finding.target.as_deref() == Some("table:missing")
                && finding
                    .message
                    .contains("stale postgres-column-requires-trigger allow entry: table:missing")
        }),
        "{stale:?}"
    );
}
