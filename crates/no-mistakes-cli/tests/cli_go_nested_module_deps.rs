use crate::common::{fixture, run, stdout};
use std::path::PathBuf;
use std::process::Command;

fn plan_json(name: &str, changed: &str) -> serde_json::Value {
    let root = fixture(name);
    plan_json_with_args(&root, &["--changed-file", changed])
}

fn plan_json_with_args(root: &std::path::Path, extra: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "tests",
        "plan",
        "go",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    args.extend(["--format", "json"]);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_tests(report: &serde_json::Value) -> Vec<String> {
    report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap().to_owned())
        .collect()
}

fn added_mod_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/go-nested-module-added-mod")
}

fn git_in(root: &std::path::Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

#[test]
fn nested_go_module_replaced_by_parent_keeps_parent_fallback() {
    for changed in ["sdk/sub/sub.go", "sdk/go.mod"] {
        let report = plan_json("go-nested-module-replace", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
            "{changed}: {report}"
        );
    }

    for changed in ["tools/gen/gen.go", "tools/go.mod"] {
        let report = plan_json("go-nested-module-replace", changed);
        assert_eq!(report["fallback_triggered"], false, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            Vec::<String>::new(),
            "{changed}: {report}"
        );
    }
}

#[test]
fn nested_go_module_in_go_work_keeps_parent_fallback_and_own_tests_when_workspace_off() {
    for changed in ["sdk/sub/sub.go", "sdk/go.mod"] {
        let report = plan_json("go-nested-module-gowork", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec![
                "pkg/core/core_test.go",
                "pkg/util/util_test.go",
                "sdk/sub/sub_test.go",
            ],
            "{changed}: {report}"
        );
    }

    for changed in ["tools/gen/gen.go", "tools/go.mod"] {
        let report = plan_json("go-nested-module-gowork", changed);
        assert_eq!(report["fallback_triggered"], false, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            Vec::<String>::new(),
            "{changed}: {report}"
        );
    }
}

#[test]
fn go_work_without_root_go_mod_keeps_use_module_tests() {
    for changed in ["sdk/sub/sub.go", "app/core/core.go"] {
        let report = plan_json("go-nested-module-gowork-no-root-mod", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["app/core/core_test.go", "sdk/sub/sub_test.go"],
            "{changed}: {report}"
        );
    }

    let report = plan_json("go-nested-module-gowork-no-root-mod", "tools/gen/gen.go");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");
}

#[test]
fn nested_go_module_replaced_in_go_work_use_or_sibling_keeps_parent_fallback() {
    for changed in ["sdk/sub/sub.go", "sdk/go.mod"] {
        let report = plan_json("go-nested-module-gowork-replace", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
            "{changed}: {report}"
        );
    }
    let report = plan_json("go-nested-module-gowork-replace", "tools/gen/gen.go");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");

    for changed in ["tools/gen/gen.go", "tools/go.mod"] {
        let report = plan_json("go-nested-module-use-replace", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["pkg/core/core_test.go", "sdk/sub/sub_test.go"],
            "{changed}: {report}"
        );
    }
    let report = plan_json("go-nested-module-use-replace", "other/misc/misc.go");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");

    for changed in ["a/sdk/sub/sub.go", "a/sdk/go.mod"] {
        let report = plan_json("go-nested-module-sibling-replace", changed);
        assert_eq!(report["fallback_triggered"], true, "{changed}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["a/core/core_test.go"],
            "{changed}: {report}"
        );
    }
    let report = plan_json("go-nested-module-sibling-replace", "a/other/misc/misc.go");
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");
}

#[test]
fn newly_added_or_renamed_nested_go_mod_keeps_parent_fallback() {
    let dir = added_mod_dir();
    let root = dir.join("fixture");
    let diffs = dir.join("diffs");

    for diff in ["add_sdk_mod.diff", "rename_sdk_mod.diff"] {
        let diff_path = diffs.join(diff);
        let report = plan_json_with_args(&root, &["--diff", diff_path.to_str().unwrap()]);
        assert_eq!(report["fallback_triggered"], true, "{diff}: {report}");
        assert_eq!(
            selected_tests(&report),
            vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
            "{diff}: {report}"
        );
    }

    let modify_diff = diffs.join("modify_sdk_mod.diff");
    let report = plan_json_with_args(&root, &["--diff", modify_diff.to_str().unwrap()]);
    assert_eq!(report["fallback_triggered"], false, "{report}");
    assert_eq!(selected_tests(&report), Vec::<String>::new(), "{report}");

    let temp = crate::saved_fixture::materialize_path(&root);
    let mod_path = temp.path().join("sdk/go.mod");
    std::fs::remove_file(&mod_path).unwrap();
    git_in(temp.path(), &["init", "-b", "main"]);
    git_in(temp.path(), &["add", "."]);
    git_in(temp.path(), &["commit", "-m", "base"]);
    std::fs::copy(root.join("sdk/go.mod"), &mod_path).unwrap();
    let report = plan_json_with_args(
        temp.path(),
        &["--base", "HEAD", "--changed-file", "sdk/go.mod"],
    );
    assert_eq!(report["fallback_triggered"], true, "base: {report}");
    assert_eq!(
        selected_tests(&report),
        vec!["pkg/core/core_test.go", "pkg/util/util_test.go"],
        "base: {report}"
    );
}
