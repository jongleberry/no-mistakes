use super::options::{CacheSpec, Options};
use super::{evaluate, hit, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

#[test]
fn rule_id_hit_and_evaluate_preserve_diagnostics() {
    assert_eq!(RULE_ID, "github-actions-cache-key-policy");
    let finding = hit("ci.yml", 4, "missing key".to_string());
    assert_eq!(finding.rule, RULE_ID);
    assert_eq!(finding.line, 4);

    let invalid = evaluate(
        "ci.yml",
        "jobs: [",
        false,
        &Options::default(),
        &|_| None,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    );
    assert_eq!(invalid.findings.len(), 1);
    assert!(invalid.findings[0].message.contains("Invalid YAML"));

    let opts = Options {
        caches: vec![CacheSpec {
            path: ".cache/widgets".into(),
            lockfile: "widgets.lock".into(),
            key_parts: vec!["runner.os".into()],
        }],
        ..Options::default()
    };
    let unaligned = evaluate(
        "ci.yml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/workflows/alias.yml"
        )),
        false,
        &opts,
        &|_| None,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    );
    assert_eq!(unaligned.findings.len(), 1);
    assert!(unaligned.findings[0]
        .message
        .contains("could not be aligned"));
}
