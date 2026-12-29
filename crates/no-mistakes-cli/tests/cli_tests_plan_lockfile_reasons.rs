// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/tests-plan-lockfile/pnpm-shared-dep-reasons")
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn setup_repo() -> tempfile::TempDir {
    let fixture = fixture_dir();
    let dir = crate::saved_fixture::materialize_path(&fixture.join("initial"));
    let root = dir.path();
    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.email", "test@test.com"]);
    git(root, &["config", "user.name", "Test"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "initial"]);
    std::fs::copy(
        fixture.join("after/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "lockfile-only"]);
    std::fs::copy(
        fixture.join("after/packages/app/package.json"),
        root.join("packages/app/package.json"),
    )
    .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "lockfile-and-manifest"]);
    dir
}

fn run_plan(root: &Path, prefix: &[&str], head: &str) -> Value {
    let out = Command::new(bin())
        .args(prefix)
        .args([
            "--root",
            root.to_str().unwrap(),
            "--base",
            "HEAD~2",
            "--head",
            head,
            "--format",
            "json",
            "--lock-timeout",
            "120",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{prefix:?} {head}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn summary(plan: &Value) -> Vec<(String, String, usize)> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            (
                test["test_file"].as_str().unwrap().to_string(),
                test["confidence"].as_str().unwrap().to_string(),
                test["reasons"].as_array().unwrap().len(),
            )
        })
        .collect()
}

fn count_changed_file(plan: &Value, file: &str) -> usize {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|test| test["reasons"].as_array().unwrap())
        .filter(|reason| reason["changed_file"] == file)
        .count()
}

#[test]
fn pnpm_and_manifest_bumps_trace_each_package_once_per_changed_file() {
    let repo = setup_repo();
    let expected_lockfile = [
        ("packages/app/src/conf.test.ts", "high", 1),
        ("packages/app/src/direct-importer.test.ts", "high", 1),
        ("packages/app/src/lazy-only.test.ts", "medium", 1),
        ("packages/app/src/t1.test.ts", "high", 2),
        ("packages/app/src/t2.test.ts", "high", 2),
        ("packages/app/src/t3.test.ts", "high", 2),
    ]
    .map(|(f, c, n)| (f.to_string(), c.to_string(), n))
    .to_vec();
    let expected_both = expected_lockfile
        .iter()
        .map(|(f, c, n)| (f.clone(), c.clone(), n * 2))
        .collect::<Vec<_>>();

    for prefix in [&["tests", "plan", "vitest"][..], &["tests", "plan"][..]] {
        let mut detailed = prefix.to_vec();
        detailed.push("--full-suite-threshold=off");
        let lock_only = run_plan(repo.path(), &detailed, "HEAD~1");
        assert_eq!(summary(&lock_only), expected_lockfile, "{prefix:?} A");
        assert_eq!(count_changed_file(&lock_only, "pnpm-lock.yaml"), 9);
        assert_eq!(lock_only["warnings"], serde_json::json!([]));

        let both = run_plan(repo.path(), &detailed, "HEAD");
        assert_eq!(summary(&both), expected_both, "{prefix:?} B");
        assert_eq!(count_changed_file(&both, "pnpm-lock.yaml"), 9);
        assert_eq!(count_changed_file(&both, "packages/app/package.json"), 9);
        assert_eq!(both["warnings"], serde_json::json!([]));

        // Count unique readers, even when both packages reach the same three files.
        let mut args = prefix.to_vec();
        args.extend(["--full-suite-threshold", "6"]);
        assert_eq!(run_plan(repo.path(), &args, "HEAD"), both);
        *args.last_mut().unwrap() = "3";
        let compact = run_plan(repo.path(), &args, "HEAD");
        assert_eq!(compact["selected_tests"], serde_json::json!([]));
        assert_eq!(compact["fallback_triggered"], true);
        assert!(compact["fallback_reason"]
            .as_str()
            .unwrap()
            .contains("Selected 6 of "));
    }
}

#[test]
fn wide_manifest_bump_preserves_every_package_route_and_reader() {
    let fixture = fixture_dir().with_file_name("wide-manifests");
    let dir = crate::saved_fixture::materialize_path(&fixture.join("initial"));
    let root = dir.path();
    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.email", "test@test.com"]);
    git(root, &["config", "user.name", "Test"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "initial"]);
    for name in ["api", "app", "web"] {
        let file = format!("packages/{name}/package.json");
        std::fs::copy(fixture.join("after").join(&file), root.join(file)).unwrap();
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "-m", "bump both packages"]);
    let expected = fixture.join("expected");
    let compare = |args: &[&str], file: &str| {
        let out = Command::new(bin())
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut baseline = std::fs::read_to_string(expected.join(file)).unwrap();
        // The Markdown renderer and the CLI each add a newline after the table.
        if file == "comment.md" {
            baseline.push_str("\n\n");
        }
        assert_eq!(String::from_utf8(out.stdout).unwrap(), baseline, "{file}");
    };
    for (format, file) in [("json", "plan.json"), ("markdown", "comment.md")] {
        compare(
            &[
                "tests",
                "plan",
                "vitest",
                "--full-suite-threshold=off",
                "--base",
                "HEAD~1",
                "--head",
                "HEAD",
                "--format",
                format,
            ],
            file,
        );
    }
    compare(
        &[
            "tests",
            "graph",
            expected.join("plan.json").to_str().unwrap(),
            "--format",
            "json",
        ],
        "graph.json",
    );
    let observations = std::fs::read(fixture.join("observations.json")).unwrap();
    let observations: no_mistakes::TestAuditObservationsArtifact =
        serde_json::from_slice(&observations).unwrap();
    let plan: no_mistakes::TestPlan =
        serde_json::from_slice(&std::fs::read(expected.join("plan.json")).unwrap()).unwrap();
    let artifact = no_mistakes::TestAuditPlanArtifact {
        schema_version: 1,
        provenance: observations.provenance.clone(),
        changed_files: plan.changed_files.clone(),
        changed_symbols: Vec::new(),
        plan,
    };
    let audit = no_mistakes::audit_test_selection(&artifact, &observations).unwrap();
    assert_eq!(
        format!("{}\n", serde_json::to_string(&audit).unwrap()),
        std::fs::read_to_string(expected.join("audit.json")).unwrap()
    );
}

#[test]
fn playwright_lockfile_import_covers_both_owners_in_either_package_order() {
    let fixture = fixture_dir().with_file_name("playwright-package-order");
    for case in ["alpha-only", "setup-first", "import-first"] {
        let dir = crate::saved_fixture::materialize_path(&fixture.join("initial"));
        let root = dir.path();
        if case == "import-first" {
            for file in ["setup.ts", "e2e/shared.spec.ts"] {
                std::fs::copy(fixture.join(case).join(file), root.join(file)).unwrap();
            }
        }
        git(root, &["init", "-b", "main"]);
        git(root, &["config", "user.email", "test@test.com"]);
        git(root, &["config", "user.name", "Test"]);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-m", "initial"]);
        // Alpha alone reaches only the first owner through its setup hook.
        let bump = if case == "alpha-only" {
            "alpha-only.yaml"
        } else {
            "after.yaml"
        };
        std::fs::copy(fixture.join(bump), root.join("pnpm-lock.yaml")).unwrap();
        git(root, &["commit", "-am", "bump dependencies"]);
        let out = Command::new(bin())
            .args([
                "tests",
                "plan",
                "playwright",
                "--full-suite-threshold=off",
                "--base",
                "HEAD~1",
                "--head",
                "HEAD",
                "--format",
                "json",
            ])
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{case}: {out:?}");
        let expected = fixture.join("expected").join(format!("{case}.json"));
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            std::fs::read_to_string(expected).unwrap(),
            "{case}"
        );
    }
}
