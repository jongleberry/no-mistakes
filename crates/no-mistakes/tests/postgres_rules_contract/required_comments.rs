use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn prepared_required_comments_dispatch_preserves_findings_and_stale_allow() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-required-comments/fixture");
    let fail = run_filesystem_rules(&fixtures.join("fail"), None).unwrap();
    assert!(
        fail.iter().any(|finding| {
            finding.rule == "postgres-required-comments"
                && finding.message.contains("table has no COMMENT ON TABLE")
        }),
        "{fail:?}"
    );

    let stale = run_filesystem_rules(&fixtures.join("fail-stale-allow"), None).unwrap();
    assert!(
        stale.iter().any(|finding| {
            finding.rule == "postgres-required-comments"
                && finding.target.as_deref() == Some("table:missing")
                && finding
                    .message
                    .contains("stale postgres-required-comments allow entry: table:missing")
        }),
        "{stale:?}"
    );
}
