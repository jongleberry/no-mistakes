use super::super::{CheckCommand, CheckKind, ImpactedChecksArgs};
use super::generate_impacted_checks;
use std::path::{Path, PathBuf};

fn grouped_targets_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/grouped-targets"),
    )
}

pub(super) fn request(
    root: PathBuf,
    config: Option<PathBuf>,
    files: &[&str],
) -> ImpactedChecksArgs {
    ImpactedChecksArgs {
        files: files.iter().map(PathBuf::from).collect(),
        root,
        config,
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
    }
}

#[test]
fn groups_multi_file_checks_per_execution_target() {
    let args = request(
        grouped_targets_fixture(),
        None,
        &[
            "src/shared.ts",
            "dotnet/src/App/Value.cs",
            "swift/App/Sources/App/Value.swift",
        ],
    );

    let report = generate_impacted_checks(&args).unwrap();
    assert_eq!(report.checks.len(), 5, "{:#?}", report.checks);

    assert_eq!(
        report.checks[0],
        CheckCommand {
            cwd: None,
            name: "dotnet".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "dotnet".to_string(),
                "test".to_string(),
                "dotnet/tests/App.Tests/App.Tests.csproj".to_string(),
                "--no-restore".to_string(),
                "--filter".to_string(),
                "FullyQualifiedName~AlphaTests|FullyQualifiedName~BetaTests".to_string(),
            ],
            files: vec![
                "dotnet/tests/App.Tests/AlphaTests.cs".to_string(),
                "dotnet/tests/App.Tests/BetaTests.cs".to_string(),
            ],
        }
    );
    assert_eq!(
        report.checks[1],
        CheckCommand {
            cwd: None,
            name: "playwright".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "playwright".to_string(),
                "test".to_string(),
                r"e2e/a\.spec\.ts".to_string(),
                r"e2e/b\.spec\.ts".to_string(),
                "--project".to_string(),
                "e2e".to_string(),
            ],
            files: vec!["e2e/a.spec.ts".to_string(), "e2e/b.spec.ts".to_string()],
        }
    );
    assert_eq!(
        report.checks[2],
        CheckCommand {
            cwd: None,
            name: "swift".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "swift".to_string(),
                "test".to_string(),
                "--package-path".to_string(),
                "swift/App".to_string(),
                "--filter".to_string(),
                r"^AppTests\.(AlphaTests|BetaTests)/".to_string(),
            ],
            files: vec![
                "swift/App/Tests/AppTests/AlphaTests.swift".to_string(),
                "swift/App/Tests/AppTests/BetaTests.swift".to_string(),
            ],
        }
    );
    assert_eq!(
        report.checks[3],
        CheckCommand {
            cwd: None,
            name: "vitest".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "vitest".to_string(),
                "--project".to_string(),
                "integration".to_string(),
                "integration/d.test.ts".to_string(),
            ],
            files: vec!["integration/d.test.ts".to_string()],
        }
    );
    assert_eq!(
        report.checks[4],
        CheckCommand {
            cwd: None,
            name: "vitest".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "vitest".to_string(),
                "--project".to_string(),
                "unit".to_string(),
                "src/a.test.ts".to_string(),
                "src/b.test.ts".to_string(),
                "src/c.test.ts".to_string(),
            ],
            files: vec![
                "src/a.test.ts".to_string(),
                "src/b.test.ts".to_string(),
                "src/c.test.ts".to_string(),
            ],
        }
    );
}

#[test]
fn merge_generic_checks_still_dedups_against_grouped_test_command() {
    let root = grouped_targets_fixture();
    let config = Some(Path::new(&root).join("dedup.no-mistakes.yml"));
    let args = request(root, config, &["src/shared.ts"]);

    let report = generate_impacted_checks(&args).unwrap();
    assert_eq!(report.checks.len(), 1, "{:#?}", report.checks);
    assert_eq!(
        report.checks[0],
        CheckCommand {
            cwd: None,
            name: "vitest".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "vitest".to_string(),
                "--project".to_string(),
                "unit".to_string(),
                "src/a.test.ts".to_string(),
                "src/b.test.ts".to_string(),
                "src/c.test.ts".to_string(),
            ],
            files: vec![
                "src/a.test.ts".to_string(),
                "src/b.test.ts".to_string(),
                "src/c.test.ts".to_string(),
                "src/shared.ts".to_string(),
            ],
        }
    );
}

fn environment_fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/environment-and-skip-always"),
    )
}

#[test]
fn environment_and_skip_always_control_selection_and_whole_repo_checks() {
    let root = environment_fixture();

    let default_report =
        generate_impacted_checks(&request(root.clone(), None, &["src/a.ts"])).unwrap();
    let default_names: Vec<_> = default_report
        .checks
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(default_names, vec!["knip", "oxlint", "vitest"]);
    let default_vitest = default_report
        .checks
        .iter()
        .find(|c| c.name == "vitest")
        .unwrap();
    assert_eq!(default_vitest.files, vec!["src/a.test.ts"]);

    let mut pr_args = request(root.clone(), None, &["src/a.ts"]);
    pr_args.environment = "pullRequest".to_string();
    pr_args.skip_always = true;
    let pr_report = generate_impacted_checks(&pr_args).unwrap();
    let pr_names: Vec<_> = pr_report.checks.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(pr_names, vec!["oxlint", "vitest"]);
    let pr_vitest = pr_report
        .checks
        .iter()
        .find(|c| c.name == "vitest")
        .unwrap();
    assert_eq!(pr_vitest.files.len(), 2, "{:#?}", pr_vitest);
    assert!(pr_vitest.files.contains(&"src/a.test.ts".to_string()));

    let mut supersedes_args = request(
        root.clone(),
        Some(root.join("supersedes.yml")),
        &["src/a.ts"],
    );
    supersedes_args.generic_only = true;
    supersedes_args.skip_always = true;
    let supersedes_report = generate_impacted_checks(&supersedes_args).unwrap();
    let supersedes_names: Vec<_> = supersedes_report
        .checks
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(supersedes_names, vec!["oxlint"]);

    let mut empty_args = request(root, None, &["README.md"]);
    empty_args.generic_only = true;
    empty_args.skip_always = true;
    let empty_report = generate_impacted_checks(&empty_args).unwrap();
    assert!(empty_report.checks.is_empty());
    assert_eq!(
        empty_report.empty_result.as_ref().map(|r| r.code.as_str()),
        Some("no-impacted-checks")
    );
}

#[test]
fn equal_truncation_counts_keep_one_warning_per_framework() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let args = request(
        repo.join("test-cases/impacted-checks/multi-framework"),
        Some(repo.join("fixtures/impacted-checks/group-truncation.no-mistakes.yml")),
        &["src/value.ts"],
    );
    let report = generate_impacted_checks(&args).unwrap();
    let groups: Vec<_> = report
        .warnings
        .iter()
        .filter(|warning| warning.r#type == "test-plan-group-truncated")
        .map(|warning| warning.file.as_str())
        .collect();
    assert_eq!(groups, ["playwright.groups[0]", "vitest.groups[0]"]);
}

#[test]
fn mdx_imports_select_impacted_checks() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/mdx-imports"),
    );
    for file in ["note.jsx", "src/components/badge.astro"] {
        let report = generate_impacted_checks(&request(root.clone(), None, &[file]))
            .expect("generate impacted-checks");
        let names: Vec<_> = report.checks.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["render"], "expected render check for {file}");
    }
    let fenced = generate_impacted_checks(&request(root, None, &["fenced.jsx"]))
        .expect("generate impacted-checks");
    assert!(
        fenced.checks.is_empty(),
        "fenced.jsx should not select render"
    );
}
