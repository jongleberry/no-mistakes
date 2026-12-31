use no_mistakes::impacted_checks::{generate_impacted_checks, CheckKind, ImpactedChecksArgs};
use std::path::{Path, PathBuf};

#[test]
fn impacted_checks_consumer_combines_test_targets_and_generic_commands() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/impacted-checks/basic");
    let mut args = ImpactedChecksArgs {
        files: vec![PathBuf::from("src/foo.ts")],
        root,
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        changed_file: Vec::new(),
        changed_files: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        diff_content: None,
        format: None,
        json: false,
        environment: "pre-push".to_string(),
        generic_only: false,
        skip_always: false,
        timings: false,
        full_warning_files: false,
        diagnose_empty: false,
        configuration: None,
    };
    args.generic_only = false;
    let report = generate_impacted_checks(&args).unwrap();
    assert!(!report.fallback_triggered);
    assert!(report.warnings.is_empty());
    assert!(report.empty_result.is_none());
    let commands: Vec<String> = report
        .checks
        .iter()
        .map(|check| check.command.join(" "))
        .collect();
    assert_eq!(
        commands,
        [
            "pnpm exec eslint src/foo.ts",
            "pnpm exec tsc --noEmit",
            "vitest --project unit src/foo.test.ts",
        ]
    );
    assert_eq!(
        report
            .checks
            .iter()
            .filter(|check| check.kind == CheckKind::Test)
            .count(),
        1
    );
}
