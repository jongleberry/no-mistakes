use super::{copy_dir_all, fixture_dir, git_commit_all, json, report, setup_git_repo, symlink};
use std::path::Path;

fn assert_selected_with_via(
    root: &Path,
    framework: &str,
    input: &[&str],
    expected_changed: &str,
    path_heads: &[&str],
    tests: &[&str],
    via: &str,
) {
    let plan = report(
        root,
        &["tests", "plan", framework, "--full-suite-threshold", "off"],
        input,
    );
    assert_eq!(plan["changed_files"], json!([expected_changed]), "{plan}");
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let selected = plan["selected_tests"].as_array().unwrap();
    for test in tests {
        assert!(
            selected.iter().any(|item| {
                item["test_file"] == *test
                    && item["reasons"].as_array().unwrap().iter().any(|reason| {
                        reason["path"]
                            .as_array()
                            .and_then(|p| p.first())
                            .and_then(|h| h.as_str())
                            .is_some_and(|head| path_heads.contains(&head))
                            && reason["via"]
                                .as_array()
                                .is_some_and(|kinds| kinds.iter().any(|k| k == via))
                    })
            }),
            "{expected_changed} -> {test} ({via}): {plan}"
        );
    }
}

fn retarget_in_git(root: &Path, rel: &str, moved: &str, initial_target: &str, final_target: &str) {
    std::fs::rename(root.join(rel), root.join(moved)).unwrap();
    symlink(initial_target, root.join(rel)).unwrap();
    setup_git_repo(root);
    std::fs::remove_file(root.join(rel)).unwrap();
    symlink(final_target, root.join(rel)).unwrap();
    git_commit_all(root, "retarget inner link");
}

#[test]
fn nested_file_link_retarget_selects_native_and_resource_importers() {
    let cases = [
        ("python", "src/price.py", "moved_price.py", "../src/price.txt", "../moved_price.py", &["test_total.py", "test_nested.py"][..], "python"),
        ("rails", "src/price.rb", "moved_price.rb", "../src/price.txt", "../moved_price.rb", &["test/total_test.rb"][..], "ruby"),
        ("dart", "src/price.dart", "moved_price.dart", "../src/price.txt", "../moved_price.dart", &["test/total_test.dart", "test/package_test.dart"][..], "dart"),
        ("elixir", "src/price.ex", "moved_price.ex", "../src/price.txt", "../moved_price.ex", &["test/total_test.exs"][..], "elixir"),
        ("cargo", "src/price.rs", "moved_price.rs", "../src/price.txt", "../moved_price.rs", &["tests/cart.rs"][..], "rust"),
        ("vitest", "src/price.txt", "moved_price.txt", "../src/cost.tf", "../moved_price.txt", &["read.test.ts", "url.test.ts"][..], "resource"),
    ];
    for (framework, rel, moved, initial_target, final_target, tests, via) in cases {
        let dir = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture_dir("linked-target/native"), dir.path());
        symlink("src", dir.path().join("alias")).unwrap();
        symlink(".", dir.path().join("back")).unwrap();
        symlink(".", dir.path().join("lib")).unwrap();
        retarget_in_git(dir.path(), rel, moved, initial_target, final_target);
        let alias_rel = rel.replacen("src/", "alias/", 1);
        if framework == "cargo" {
            let plan = report(dir.path(), &["tests", "plan", framework, "--full-suite-threshold", "off"], &["--base", "HEAD~1"]);
            assert_selected_with_via_allowing_fallback(&plan, tests[0], via);
        } else {
            assert_selected_with_via(dir.path(), framework, &["--base", "HEAD~1"], rel, &[rel, &alias_rel], tests, via);
            assert_selected_with_via(dir.path(), framework, &["--changed-file", moved], moved, &[moved, &alias_rel], tests, via);
        }
    }
}

#[test]
fn nested_file_link_retarget_selects_path_consumers() {
    let fixture = fixture_dir("linked-target/paths");
    let cases = [
        ("vitest", "src/spawn.js", "moved_spawn.js", "../src/price.txt", "../moved_spawn.js", &["spawn.test.ts"][..], "process"),
        ("vitest", "src/exec.js", "moved_exec.js", "../src/price.txt", "../moved_exec.js", &["exec.test.ts"][..], "process"),
        ("vitest", "src/fork.js", "moved_fork.js", "../src/price.txt", "../moved_fork.js", &["fork.test.ts"][..], "process"),
        ("vitest", "src/server.js", "moved_server.js", "../src/price.txt", "../moved_server.js", &["server.test.ts"][..], "process"),
        ("vitest", "src/setup.js", "moved_setup.js", "../src/price.txt", "../moved_setup.js", &["spawn.test.ts"][..], "vitest-setup"),
        ("vitest", "src/workflow.js", "moved_workflow.js", "../src/price.txt", "../moved_workflow.js", &["workflow.test.ts"][..], "workflow-run"),
        ("vitest", "src/actions/local/action.yml", "moved_action.yml", "../../../src/price.txt", "../../../moved_action.yml", &["workflow.test.ts"][..], "workflow-uses"),
        ("vitest", "src/doc.txt", "moved_doc.txt", "../src/price.txt", "../moved_doc.txt", &["doc.test.ts"][..], "md"),
        ("vitest", "src/route.js", "moved_route.js", "../src/price.txt", "../moved_route.js", &["route.test.ts"][..], "dependency"),
    ];
    for (framework, rel, moved, initial_target, final_target, tests, via) in cases {
        let dir = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture.join("common"), dir.path());
        copy_dir_all(&fixture.join("alias"), dir.path());
        symlink("src", dir.path().join("alias")).unwrap();
        retarget_in_git(dir.path(), rel, moved, initial_target, final_target);
        let inner_heads: &[&str] = if via == "vitest-setup" { &[rel, moved] } else { &[rel] };
        assert_selected_with_via(dir.path(), framework, &["--base", "HEAD~1"], rel, inner_heads, tests, via);
        assert_selected_with_via(dir.path(), framework, &["--changed-file", moved], moved, &[moved], tests, via);
    }
}

#[test]
fn nested_dir_link_retarget_selects_route_root_importers() {
    let fixture = fixture_dir("linked-target/paths");
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture.join("common"), dir.path());
    copy_dir_all(&fixture.join("alias"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    retarget_in_git(dir.path(), "src/app", "real_app", "../src/actions", "../real_app");
    assert_selected_with_via(dir.path(), "vitest", &["--base", "HEAD~1"], "src/app", &["src/app"], &["route.test.ts"], "route");
    assert_selected_with_via(
        dir.path(),
        "vitest",
        &["--changed-file", "real_app/admin/page.tsx"],
        "real_app/admin/page.tsx",
        &["real_app/admin/page.tsx"],
        &["route.test.ts"],
        "route",
    );
}

#[test]
fn go_import_through_link_excludes_test_files() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/go-test-file"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "go", "--full-suite-threshold", "off"],
        &["--changed-file", "src/price_test.go"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let files: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["src/price_test.go"], "{plan}");
}

#[test]
fn untraced_change_behind_directory_link_falls_back_to_linking_package() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/untraced-fallback"), dir.path());
    symlink("../../shared", dir.path().join("services/api/shared")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "python", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/plugin.py"],
    );
    assert_eq!(plan["changed_files"], json!(["shared/plugin.py"]), "{plan}");
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_selected_with_via_allowing_fallback(
        &plan,
        "services/api/test_api.py",
        "native source fallback",
    );
}

fn assert_selected_with_via_allowing_fallback(plan: &serde_json::Value, test: &str, via: &str) {
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected.iter().any(|item| {
            item["test_file"] == test
                && item["reasons"].as_array().unwrap().iter().any(|reason| {
                    reason["via"]
                        .as_array()
                        .is_some_and(|kinds| kinds.iter().any(|k| k == via))
                })
        }),
        "{test} ({via}): {plan}"
    );
}

#[test]
fn workflow_package_script_resolves_from_manifest_link_directory() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/workflow-package"), dir.path());
    symlink("pkgs/app", dir.path().join("app")).unwrap();
    symlink(
        "../../shared/package.json",
        dir.path().join("pkgs/app/package.json"),
    )
    .unwrap();
    assert_selected_with_via(
        dir.path(),
        "vitest",
        &["--changed-file", "pkgs/app/run.js"],
        "pkgs/app/run.js",
        &["pkgs/app/run.js"],
        &["workflow.test.ts"],
        "workflow-run",
    );
    let unrelated = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/run.js"],
    );
    assert_eq!(unrelated["fallback_triggered"], false, "{unrelated}");
    assert_eq!(unrelated["selected_tests"], json!([]), "{unrelated}");
}
