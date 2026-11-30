use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn configured_rules_dispatch_saved_migrations_to_their_evaluators() {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (rule, fixture, target) in [
        (
            "postgres-constraint-validate",
            "fail-missing",
            "comments.comments_body_check",
        ),
        (
            "postgres-require-named-constraints",
            "fail-fk",
            "children.FOREIGN KEY",
        ),
        (
            "postgres-require-fk-on-delete",
            "fail",
            "children.parent_id",
        ),
    ] {
        let root = rules.join(rule).join("fixture").join(fixture);
        let findings = run_filesystem_rules(&root, None).unwrap();
        assert!(
            findings.iter().any(|finding| finding.rule == rule
                && finding.target.as_deref() == Some(target)
                && finding.file == "migrations/001.sql"),
            "{rule}: {findings:?}"
        );
    }
}
