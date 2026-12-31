// no-mistakes-disable-file test-correspondence: verifies the compiled CLI across graph and runner projections
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn report(root: &Path, args: &[&str]) -> Value {
    let mut command = args.to_vec();
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(root: &Path, runner: &str, changed: &str, extra: &[&str]) -> Vec<String> {
    let mut args = vec![
        "tests",
        "plan",
        runner,
        "--changed-file",
        changed,
        "--full-suite-threshold",
        "off",
    ];
    args.extend_from_slice(extra);
    let plan = report(root, &args);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(plan["warnings"], json!([]), "{plan}");
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn both_runners_keep_plain_and_compiler_targets() {
    let root = crate::saved_fixture::materialize("test-plan", "module-suffixes");
    let only = crate::saved_fixture::materialize("tsconfig", "module-suffixes");
    for runner in ["jest", "vitest"] {
        for changed in [
            "src/Button.tsx",
            "src/Button.ios.tsx",
            "src/card/index.ts",
            "src/card/index.native.ts",
        ] {
            assert_eq!(
                selected(root.path(), runner, changed, &[]),
                ["src/app.test.ts"],
                "{runner} {changed}"
            );
        }
        assert!(selected(root.path(), runner, "src/Button.android.tsx", &[]).is_empty());
        assert_eq!(
            selected(only.path(), runner, "card/index.native.ts", &[]),
            ["view.test.ts"]
        );
        let plain = ["--tsconfig", "plain.json"];
        assert!(selected(root.path(), runner, "src/Button.ios.tsx", &plain).is_empty());
        assert_eq!(
            selected(root.path(), runner, "src/Button.tsx", &plain),
            ["src/app.test.ts"]
        );
    }
}

#[test]
fn compiler_queries_and_runner_checks_use_their_own_targets() {
    let fixture = crate::saved_fixture::materialize("test-plan", "module-suffixes");
    let root = fixture.path();
    let check = report(root, &["resolve-check", "src/app.ts"]);
    for (index, (plain, compiler)) in [
        ("src/Button.tsx", "src/Button.ios.tsx"),
        ("src/card/index.ts", "src/card/index.native.ts"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(check["imports"][index]["compilerTarget"], compiler);
        assert_eq!(report(root, &["dependents", plain])["files"], json!([]));
        let deps = report(root, &["dependents", compiler]);
        assert_eq!(deps["files"][0]["path"], "src/app.ts");
        for file in [plain, compiler] {
            let impact = report(root, &["impacted-checks", file]);
            for runner in ["jest", "vitest"] {
                assert!(
                    impact["checks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|check| check["name"] == runner
                            && check["files"] == json!(["src/app.test.ts"])),
                    "{file}: {impact}"
                );
            }
        }
    }
}

fn assert_deletion(root: &Path, deleted: &str, expected: &str) {
    crate::git_tracked_rule::git(root, &["init", "-q"]);
    crate::git_tracked_rule::git(root, &["add", "."]);
    std::fs::remove_file(root.join(deleted)).unwrap();
    let impact = report(root, &["impacted-checks", deleted]);
    assert_eq!(impact["fallback_triggered"], false, "{impact}");
    for runner in ["jest", "vitest"] {
        assert_eq!(
            selected(root, runner, deleted, &[]),
            [expected],
            "{runner} {deleted}"
        );
        assert!(
            impact["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|check| check["name"] == runner && check["files"] == json!([expected])),
            "{deleted}: {impact}"
        );
    }
}

#[test]
fn deleted_plain_file_keeps_importing_test() {
    let fixture = crate::saved_fixture::materialize("test-plan", "module-suffixes");
    assert_deletion(fixture.path(), "src/Button.tsx", "src/app.test.ts");
}

#[test]
fn deleted_plain_index_keeps_importing_test() {
    let fixture = crate::saved_fixture::materialize("test-plan", "module-suffixes");
    assert_deletion(fixture.path(), "src/card/index.ts", "src/app.test.ts");
}

#[test]
fn deleted_platform_file_keeps_importing_test() {
    let fixture = crate::saved_fixture::materialize("test-plan", "module-suffixes");
    assert_deletion(fixture.path(), "src/Button.ios.tsx", "src/app.test.ts");
}

#[test]
fn deleted_plain_file_without_empty_suffix_keeps_importing_test() {
    let fixture = crate::saved_fixture::materialize("tsconfig", "module-suffixes");
    let root = fixture.path();
    std::fs::copy(root.join("android.json"), root.join("tsconfig.json")).unwrap();
    assert_deletion(root, "Button.tsx", "view.test.ts");
}

#[test]
fn deleted_plain_file_without_module_suffixes_keeps_importing_test() {
    let fixture = crate::saved_fixture::materialize("test-plan", "module-suffixes");
    let root = fixture.path();
    std::fs::copy(root.join("plain.json"), root.join("tsconfig.json")).unwrap();
    assert_deletion(root, "src/Button.tsx", "src/app.test.ts");
}
