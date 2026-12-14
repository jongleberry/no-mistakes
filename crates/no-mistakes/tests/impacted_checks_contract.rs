use no_mistakes::impacted_checks::{generate_impacted_checks, CheckKind, ImpactedChecksArgs};
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn generic_args(root: PathBuf, files: &[&str]) -> ImpactedChecksArgs {
    ImpactedChecksArgs {
        files: files.iter().map(PathBuf::from).collect(),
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
        generic_only: true,
        skip_always: false,
        timings: false,
        diagnose_empty: false,
    }
}

#[test]
fn impacted_checks_consumer_combines_test_targets_and_generic_commands() {
    let root = repo_root().join("test-cases/impacted-checks/basic");
    let mut args = generic_args(root, &["src/foo.ts"]);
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

#[test]
fn repository_declarations_select_lint_and_format_through_full_planner() {
    let report = generate_impacted_checks(&generic_args(
        repo_root(),
        &[
            "packages/no-mistakes/index.d.ts",
            "packages/no-mistakes/scripts/api.test.js",
            "fixtures/node-api/executed-postgres-sql/public.mts",
        ],
    ))
    .unwrap();
    let commands: Vec<String> = report
        .checks
        .iter()
        .map(|check| check.command.join(" "))
        .collect();
    assert_eq!(
        commands,
        [
            "pnpm run fmt:js:check",
            "pnpm run lint:duplicates",
            "pnpm run lint:js",
        ]
    );
    assert!(report.warnings.is_empty());
    assert!(!report.fallback_triggered);
}

#[test]
fn impacted_checks_edits_route_to_crate_and_contract_without_workspace_fallback() {
    let files = [
        "crates/no-mistakes-impacted-checks/src/generic.rs",
        "crates/no-mistakes-impacted-checks/Cargo.toml",
        "crates/no-mistakes/src/impacted_checks/generate/generic.rs",
        "crates/no-mistakes/tests/impacted_checks_contract.rs",
    ];
    let report = generate_impacted_checks(&generic_args(repo_root(), &files)).unwrap();
    assert!(!report.fallback_triggered);
    let cargo_checks = |file: &str| {
        let mut names: Vec<String> = report
            .checks
            .iter()
            .filter(|check| {
                check.command.first().map(String::as_str) == Some("cargo")
                    && check.files.iter().any(|matched| matched == file)
            })
            .map(|check| check.name.clone())
            .collect();
        names.sort();
        names
    };

    for file in [
        "crates/no-mistakes-impacted-checks/src/generic.rs",
        "crates/no-mistakes-impacted-checks/Cargo.toml",
    ] {
        assert_eq!(
            cargo_checks(file),
            vec![
                "rust-impacted-checks-contract",
                "rust-impacted-checks-validation",
            ],
            "{file}",
        );
    }

    assert_eq!(
        cargo_checks("crates/no-mistakes/src/impacted_checks/generate/generic.rs"),
        vec![
            "rust-architecture-validation",
            "rust-impacted-checks-contract",
        ],
    );

    assert_eq!(
        cargo_checks("crates/no-mistakes/tests/impacted_checks_contract.rs"),
        vec!["rust-impacted-checks-contract"],
    );
}
