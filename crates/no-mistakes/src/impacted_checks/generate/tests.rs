use super::super::{CheckCommand, CheckKind, ImpactedChecksArgs};
use super::generate_impacted_checks;
use std::path::{Path, PathBuf};

fn grouped_targets_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/grouped-targets"),
    )
}

fn request(root: PathBuf, config: Option<PathBuf>, files: &[&str]) -> ImpactedChecksArgs {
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
        generic_only: false,
        timings: false,
        diagnose_empty: false,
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
            name: "dotnet".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "dotnet".to_string(),
                "test".to_string(),
                "dotnet/tests/App.Tests/App.Tests.csproj".to_string(),
                "--no-restore".to_string(),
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
            name: "playwright".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "playwright".to_string(),
                "test".to_string(),
                "--project".to_string(),
                "e2e".to_string(),
                r"e2e/a\.spec\.ts".to_string(),
                r"e2e/b\.spec\.ts".to_string(),
            ],
            files: vec!["e2e/a.spec.ts".to_string(), "e2e/b.spec.ts".to_string()],
        }
    );
    assert_eq!(
        report.checks[2],
        CheckCommand {
            name: "swift".to_string(),
            kind: CheckKind::Test,
            command: vec![
                "swift".to_string(),
                "test".to_string(),
                "--package-path".to_string(),
                "swift/App".to_string(),
                "--filter".to_string(),
                "AppTests".to_string(),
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
