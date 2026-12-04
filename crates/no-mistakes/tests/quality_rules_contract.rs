use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn configured_quality_rules_dispatch_saved_fixtures_to_metrics_and_evaluators() {
    let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (rule, fixture, expected_files) in [
        ("complexity", "mixed", &["src/app.ts", "src/service.rs"][..]),
        ("crap", "project", &["src/delivery.ts"][..]),
        ("duplication", "project", &["src/refund.ts"][..]),
    ] {
        let root = rules.join(rule).join("fixture").join(fixture);
        let findings = run_filesystem_rules(&root, None).unwrap();
        for expected_file in expected_files {
            assert!(
                findings
                    .iter()
                    .any(|finding| finding.rule == rule && finding.file == *expected_file),
                "{rule} ({expected_file}): {findings:?}"
            );
        }
    }
}

#[test]
fn configured_rust_source_rules_share_one_filesystem_dispatch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture");
    let findings = run_filesystem_rules(&root, None).unwrap();
    let locations: Vec<_> = findings
        .iter()
        .map(|finding| (finding.rule.as_str(), finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(
        locations,
        [
            ("rust-max-lines-per-file", "src/lib.rs", 1),
            ("rust-no-inline-allows", "src/lib.rs", 1),
            ("rust-no-inline-tests", "src/lib.rs", 6),
        ]
    );
}
