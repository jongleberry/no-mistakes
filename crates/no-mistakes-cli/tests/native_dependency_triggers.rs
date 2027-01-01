// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled no-mistakes binary. Core helpers only prepare Git fixtures.
use std::path::Path;

use crate::common;

use common::{fixture, run, stdout};
use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};

#[test]
fn test_plan_swift_deleted_package_manifest_honors_project_trigger() {
    let (status, fallback, selected) =
        deleted_package_tests(&fixture("swift-test-plan"), "delete-core-package.diff", &[]);
    assert!(status.success());
    assert!(fallback);
    assert_eq!(
        selected,
        [
            "swift-clients/apps/android/Tests/ExampleAndroidTests/DeviceTests.swift",
            "swift-clients/core/Tests/ExampleCoreTests/APIClientTests.swift",
            "swift-clients/ui/Tests/ExampleUITests/RSSFeedListViewModelTests.swift",
        ]
    );
}

#[test]
fn test_plan_swift_deleted_package_manifest_with_two_packages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-manifest-trigger");
    let fixture = materialize_saved_fixture(&root);
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");
    std::fs::remove_file(root.join("ink/Package.swift")).unwrap();
    git_commit_all(root, "delete manifest");
    for revisions in [
        &[][..],
        &["--base", "HEAD~"],
        &["--base", "HEAD~", "--head", "HEAD"],
    ] {
        let (status, fallback, selected) = deleted_package_tests(root, "delete.diff", revisions);
        assert!(status.success());
        assert!(fallback, "{revisions:?}");
        assert_eq!(
            selected,
            [
                "ink/Tests/InkTests/InkTests.swift",
                "paper/Tests/PaperTests/PaperTests.swift"
            ],
            "{revisions:?}"
        );
    }
}

#[test]
fn test_plan_swift_deleted_package_manifest_without_trigger_stays_package_scoped() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-manifest-trigger");
    let (status, fallback, selected) = deleted_package_tests(&root, "delete-paper.diff", &[]);
    assert!(status.success());
    assert!(fallback);
    assert_eq!(selected, ["paper/Tests/PaperTests/PaperTests.swift"]);
}

fn deleted_package_tests(
    root: &Path,
    diff: &str,
    revisions: &[&str],
) -> (std::process::ExitStatus, bool, Vec<String>) {
    let diff_path = root.join(diff);
    let mut args = vec![
        "test",
        "plan",
        "swift",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff_path.to_str().unwrap(),
        "--full-suite-threshold",
        "off",
        "--json",
    ];
    args.extend_from_slice(revisions);
    let output = run(&args);
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect();
    (
        output.status,
        plan["fallback_triggered"].as_bool().unwrap(),
        selected,
    )
}

#[test]
fn native_dependency_triggers_require_an_unknown_comparison_for_handled_files() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dependency-baseline-incomplete");
    for (framework, files) in [
        ("swift", &["Package.resolved"][..]),
        (
            "dotnet",
            &[
                "App.csproj",
                "Directory.Packages.props",
                "packages.lock.json",
            ],
        ),
    ] {
        let fixture = materialize_saved_fixture(&fixtures.join(framework));
        let root = fixture.path();
        git_init(root);
        git_commit_all(root, "base");
        let config = root.join("triggers.yml");
        for file in files {
            for (base, triggered) in [(None, true), (Some("absent"), true), (Some("HEAD"), false)] {
                let mut args = vec![
                    "tests",
                    "plan",
                    framework,
                    "--root",
                    root.to_str().unwrap(),
                    "--config",
                    config.to_str().unwrap(),
                    "--changed-file",
                    file,
                    "--full-suite-threshold",
                    "off",
                    "--json",
                ];
                if let Some(base) = base {
                    args.extend(["--base", base]);
                }
                let output = run(&args);
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
                assert_eq!(
                    plan["fallback_triggered"], triggered,
                    "{file} {base:?}: {plan}"
                );
                assert_eq!(
                    plan["fallback_reason"]
                        .as_str()
                        .is_some_and(|reason| reason.contains("toolchain")),
                    triggered,
                    "{file} {base:?}: {plan}"
                );
            }
        }
    }
}
