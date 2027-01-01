use std::path::PathBuf;

#[test]
fn cli_parity_builders_cover_defaults_and_validation() {
    let plan = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("vitest".to_string()),
        root: Some("project".to_string()),
        changed_files: vec!["src/app.ts".to_string()],
        entrypoints: vec![
            crate::options::EntrypointOption::Path("src/app.ts".to_string()),
            crate::options::EntrypointOption::Symbol(crate::options::EntrypointSymbolOption {
                file: "src/api.ts".to_string(),
                symbol: Some("handler".to_string()),
            }),
        ],
        include_symbols: true,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(plan.environment, "pre-push");
    assert_eq!(plan.entrypoints, vec!["src/app.ts", "src/api.ts"]);
    assert_eq!(
        plan.entrypoint_symbols,
        vec![None, Some("handler".to_string())]
    );

    // from_git_diff passes through to PlanArgs unchanged, alongside base/head
    // staying unset — the CLI's --base/--head desugar happens later in
    // `collect_changed_files`, not in this options-to-args mapping.
    let from_git_diff_plan = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("vitest".to_string()),
        from_git_diff: Some("origin/main...HEAD".to_string()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        from_git_diff_plan.from_git_diff,
        Some("origin/main...HEAD".to_string())
    );
    assert_eq!(from_git_diff_plan.base, None);
    assert_eq!(from_git_diff_plan.head, None);

    let stdin_plan = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("vitest".to_string()),
        diff_stdin: true,
        ..Default::default()
    })
    .unwrap();
    assert!(stdin_plan.diff_stdin);
    assert_eq!(stdin_plan.diff_command, None);
    assert_eq!(stdin_plan.diff, None);
    assert_eq!(stdin_plan.diff_content, None);

    let command_plan = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("vitest".to_string()),
        diff_command: Some("git diff".to_string()),
        ..Default::default()
    })
    .unwrap();
    assert!(!command_plan.diff_stdin);
    assert_eq!(command_plan.diff_command, Some("git diff".to_string()));
    assert_eq!(command_plan.diff, None);
    assert_eq!(command_plan.diff_content, None);

    let conflicting_diff = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("vitest".to_string()),
        diff_stdin: true,
        diff_command: Some("git diff".to_string()),
        ..Default::default()
    })
    .unwrap_err();
    assert!(conflicting_diff.to_string().contains("mutually exclusive"));

    let why = crate::cli_parity::build_why_args(crate::options::TestsWhyOptions {
        test: Some("src/app.test.ts".to_string()),
        changed: Some("src/app.ts".to_string()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(why.test, PathBuf::from("src/app.test.ts"));
    assert_eq!(why.changed, Some(PathBuf::from("src/app.ts")));

    let impacted =
        crate::cli_parity::build_impacted_checks_args(crate::options::ImpactedChecksOptions {
            changed_files: vec!["src/app.ts".to_string()],
            diff: Some("diff --git a/src/app.ts b/src/app.ts".to_string()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(impacted.changed_file, vec![PathBuf::from("src/app.ts")]);
    assert!(impacted.diff.is_none());
    assert_eq!(
        impacted.diff_content,
        Some("diff --git a/src/app.ts b/src/app.ts".to_string())
    );
    assert_eq!(impacted.environment, "pre-push");
    assert!(!impacted.skip_always);

    let configured_impacted =
        crate::cli_parity::build_impacted_checks_args(crate::options::ImpactedChecksOptions {
            changed_files: vec!["src/app.ts".to_string()],
            environment: Some("pullRequest".to_string()),
            generic_only: true,
            skip_always: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(configured_impacted.environment, "pullRequest");
    assert!(configured_impacted.generic_only);
    assert!(configured_impacted.skip_always);

    let stdin_impacted =
        crate::cli_parity::build_impacted_checks_args(crate::options::ImpactedChecksOptions {
            diff_stdin: true,
            ..Default::default()
        })
        .unwrap();
    assert!(stdin_impacted.diff_stdin);

    let impact = crate::cli_parity::build_impact_args(crate::options::TestsImpactOptions {
        root: Some("project".to_string()),
        entrypoints: vec![crate::options::EntrypointOption::Symbol(
            crate::options::EntrypointSymbolOption {
                file: "src/api.ts".to_string(),
                symbol: Some("handler".to_string()),
            },
        )],
        include_symbols: true,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(impact.entrypoints, vec!["src/api.ts"]);
    assert_eq!(impact.entrypoint_symbols, vec![Some("handler".to_string())]);
    assert!(impact.include_symbols);

    let jest = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("jest".to_string()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        jest.framework,
        Some(no_mistakes::tests::TestFramework::Jest)
    );

    let invalid_framework = crate::cli_parity::build_plan_args(crate::options::TestsPlanOptions {
        framework: Some("vittest".to_string()),
        ..Default::default()
    })
    .unwrap_err();
    let message = invalid_framework.to_string();
    assert!(message.contains("unknown test framework: vittest"));
    assert!(message.contains("expected one of"));
    assert!(message.contains("vitest"));

    let missing_test = crate::cli_parity::build_why_args(Default::default()).unwrap_err();
    assert!(missing_test.to_string().contains("test is required"));
}

#[path = "cli_parity_tests/documents.rs"]
mod documents;
