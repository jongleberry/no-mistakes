use super::{copy_dir_all, fixture_dir, git_commit_all, report, setup_git_repo, symlink};
use std::path::Path;

fn selected_names(plan: &serde_json::Value) -> Vec<String> {
    let mut names: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["test_file"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

fn has_warning(plan: &serde_json::Value, kind: &str) -> bool {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["type"] == kind)
}

#[test]
fn plain_vs_linked_parity() {
    let plain = tempfile::tempdir().unwrap();
    let linked = tempfile::tempdir().unwrap();
    let src = fixture_dir("linked-target/parity");
    copy_dir_all(&src, plain.path());
    copy_dir_all(&src, linked.path());

    // Plain directories mirroring the symlinks.
    copy_dir_all(&plain.path().join("src"), &plain.path().join("alias"));
    copy_dir_all(
        &plain.path().join("shared_cfg"),
        &plain.path().join("apps/a/shared"),
    );
    copy_dir_all(
        &plain.path().join("shared_cfg"),
        &plain.path().join("apps/b/shared"),
    );
    copy_dir_all(
        &plain.path().join("shared_a"),
        &plain.path().join("services/api/shared"),
    );
    copy_dir_all(
        &plain.path().join("shared_b"),
        &plain.path().join("services/web/shared"),
    );

    // Directory symlinks.
    symlink("src", linked.path().join("alias")).unwrap();
    symlink("../../shared_cfg", linked.path().join("apps/a/shared")).unwrap();
    symlink("../../shared_cfg", linked.path().join("apps/b/shared")).unwrap();
    symlink("../../shared_a", linked.path().join("services/api/shared")).unwrap();
    symlink("../../shared_b", linked.path().join("services/web/shared")).unwrap();

    let run = |root: &Path, framework: &str, changed: &[&str]| {
        let mut args = Vec::new();
        for file in changed {
            args.push("--changed-file");
            args.push(*file);
        }
        report(
            root,
            &["tests", "plan", framework, "--full-suite-threshold", "off"],
            &args,
        )
    };

    // 1. static, dynamic, require, and import.meta.glob (with negative pattern)
    let p_price = run(plain.path(), "vitest", &["alias/price.ts"]);
    let l_price = run(linked.path(), "vitest", &["src/price.ts"]);
    assert_eq!(l_price["fallback_triggered"], false, "{l_price}");
    assert_eq!(
        selected_names(&p_price),
        selected_names(&l_price),
        "price.ts\nplain: {p_price}\nlinked: {l_price}"
    );
    assert!(
        selected_names(&l_price).contains(&"meta_glob.test.ts".to_string()),
        "{l_price}"
    );
    assert!(
        selected_names(&l_price).contains(&"static.test.ts".to_string()),
        "{l_price}"
    );
    assert!(
        selected_names(&l_price).contains(&"dynamic.test.ts".to_string()),
        "{l_price}"
    );
    assert!(
        selected_names(&l_price).contains(&"require.test.ts".to_string()),
        "{l_price}"
    );

    // 2. excluded file in import.meta.glob
    let p_skip = run(plain.path(), "vitest", &["alias/skip.ts"]);
    let l_skip = run(linked.path(), "vitest", &["src/skip.ts"]);
    assert_eq!(selected_names(&p_skip), selected_names(&l_skip), "skip.ts");
    assert!(
        !selected_names(&l_skip).contains(&"meta_glob.test.ts".to_string()),
        "{l_skip}"
    );

    // 3. exact and wildcard resource reads
    let p_data = run(plain.path(), "vitest", &["alias/data.json"]);
    let l_data = run(linked.path(), "vitest", &["src/data.json"]);
    assert_eq!(l_data["fallback_triggered"], false, "{l_data}");
    assert_eq!(
        selected_names(&p_data),
        selected_names(&l_data),
        "data.json\nplain: {p_data}\nlinked: {l_data}"
    );
    assert_eq!(
        selected_names(&l_data),
        vec!["exact_read.test.ts", "wildcard_read.test.ts"]
    );

    // 4. trigger with ordered exclusion across two links to one folder
    let p_trig = run(
        plain.path(),
        "vitest",
        &["apps/a/shared/config.json", "apps/b/shared/config.json"],
    );
    let l_trig = run(linked.path(), "vitest", &["shared_cfg/config.json"]);
    assert_eq!(
        selected_names(&p_trig),
        selected_names(&l_trig),
        "trigger\nplain: {p_trig}\nlinked: {l_trig}"
    );
    assert!(l_trig["fallback_triggered"].as_bool().unwrap(), "{l_trig}");

    // 5. two-package Python fallback (with unowned file sorting first)
    let p_fb = run(
        plain.path(),
        "python",
        &[
            "aaa_unowned.py",
            "services/api/shared/mod_a.py",
            "services/web/shared/mod_b.py",
        ],
    );
    let l_fb = run(
        linked.path(),
        "python",
        &["aaa_unowned.py", "shared_a/mod_a.py", "shared_b/mod_b.py"],
    );
    assert_eq!(
        selected_names(&p_fb),
        selected_names(&l_fb),
        "python fallback\nplain: {p_fb}\nlinked: {l_fb}"
    );
    assert_eq!(
        selected_names(&l_fb),
        vec!["services/api/test_api.py", "services/web/test_web.py"]
    );
}

#[test]
fn wildcard_read_crosses_directory_link_into_file_link() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/wildcard-file-link"), dir.path());
    symlink("../vendor/foo", dir.path().join("packages/foo")).unwrap();
    symlink(
        "../../shared/config.json",
        dir.path().join("vendor/foo/config.json"),
    )
    .unwrap();
    setup_git_repo(dir.path());

    // Changing the final target selects the wildcard reader.
    let edited = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/config.json"],
    );
    assert_eq!(edited["fallback_triggered"], false, "{edited}");
    assert_eq!(
        selected_names(&edited),
        vec!["wildcard.test.ts"],
        "{edited}"
    );

    // Retargeting the inner file link selects the wildcard reader.
    std::fs::remove_file(dir.path().join("vendor/foo/config.json")).unwrap();
    symlink(
        "../../other.json",
        dir.path().join("vendor/foo/config.json"),
    )
    .unwrap();
    git_commit_all(dir.path(), "retarget inner config");
    let retargeted = report(
        dir.path(),
        &["tests", "plan", "vitest", "--full-suite-threshold", "off"],
        &["--base", "HEAD~1"],
    );
    assert_eq!(retargeted["fallback_triggered"], false, "{retargeted}");
    assert_eq!(
        selected_names(&retargeted),
        vec!["wildcard.test.ts"],
        "{retargeted}"
    );
}

#[test]
fn deletion_only_behind_directory_link_and_deleted_target_dir_fall_back() {
    for remove_whole_dir in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture_dir("linked-target/untraced-fallback"), dir.path());
        symlink("../../shared", dir.path().join("services/api/shared")).unwrap();
        setup_git_repo(dir.path());
        if remove_whole_dir {
            std::fs::remove_dir_all(dir.path().join("shared")).unwrap();
        } else {
            std::fs::remove_file(dir.path().join("shared/plugin.py")).unwrap();
        }
        git_commit_all(dir.path(), "delete behind link");
        let plan = report(
            dir.path(),
            &["tests", "plan", "python", "--full-suite-threshold", "off"],
            &["--base", "HEAD~1"],
        );
        assert_eq!(
            selected_names(&plan),
            vec!["services/api/test_api.py"],
            "remove_whole_dir={remove_whole_dir}: {plan}"
        );
        assert!(
            has_warning(&plan, "untraced-deleted-file"),
            "remove_whole_dir={remove_whole_dir}: {plan}"
        );
    }
}

#[test]
fn linked_ruby_require_with_dotted_name_probes_exact_file() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/ruby-dotted"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();

    let dotted = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "src/price.service.rb"],
    );
    assert_eq!(dotted["fallback_triggered"], false, "{dotted}");
    assert_eq!(
        selected_names(&dotted),
        vec!["test/total_test.rb"],
        "{dotted}"
    );

    let plain = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "src/price.rb"],
    );
    let via_ruby = plain["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| {
            item["test_file"] == "test/total_test.rb"
                && item["reasons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["via"] == serde_json::json!(["ruby"]))
        });
    assert!(!via_ruby, "{plain}");
}

#[test]
fn linked_go_testdata_selects_package_tests() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/go-testdata"), dir.path());
    symlink("../shared/fixtures", dir.path().join("pkg/testdata")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "go", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/fixtures/x.json"],
    );
    assert_eq!(
        plan["changed_files"],
        serde_json::json!(["shared/fixtures/x.json"]),
        "{plan}"
    );
    assert_eq!(selected_names(&plan), vec!["pkg/a_test.go"], "{plan}");
    let via_testdata = plan["selected_tests"][0]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["via"] == serde_json::json!(["go-testdata"]));
    assert!(via_testdata, "{plan}");
}

#[test]
fn linked_python_cross_package_import_and_patch() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/python-cross-pkg"), dir.path());
    symlink(
        "../../../shared",
        dir.path().join("pkg_b/src/shared_lib/alias"),
    )
    .unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "python", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.py"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(selected_names(&plan), vec!["pkg_a/test_a.py"], "{plan}");
}

#[test]
fn linked_cargo_fixtures_selects_package_tests() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/cargo-fixtures"), dir.path());
    symlink("../../shared_data", dir.path().join("crates/app/fixtures")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "cargo", "--full-suite-threshold", "off"],
        &["--changed-file", "shared_data/sample.json"],
    );
    assert_eq!(
        selected_names(&plan),
        vec!["crates/app/tests/app_test.rs"],
        "{plan}"
    );
}

#[test]
fn linked_src_proxy_triggers_global_config_fallback() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/linked-proxy"), dir.path());
    symlink("shared_src", dir.path().join("src")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "vitest", "--environment", "ci", "--full-suite-threshold", "off"],
        &["--changed-file", "shared_src/proxy.ts"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(selected_names(&plan), vec!["app.test.ts"], "{plan}");
}

#[test]
fn linked_ruby_cross_app_require_by_name() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/ruby-cross-app"), dir.path());
    symlink("../../shared", dir.path().join("apps/b/alias")).unwrap();
    let plan = report(
        dir.path(),
        &["tests", "plan", "rails", "--full-suite-threshold", "off"],
        &["--changed-file", "shared/price.rb"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(
        selected_names(&plan),
        vec!["apps/a/test/a_test.rb"],
        "{plan}"
    );
}

#[test]
fn linked_native_reads_and_cargo_binary_select_consumers() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/native-reads"), dir.path());
    symlink("data", dir.path().join("alias")).unwrap();
    symlink("tools", dir.path().join("linked")).unwrap();
    symlink("binaries", dir.path().join("src")).unwrap();
    for (framework, changed, expected) in [
        ("python", "data/price.txt", &["test_price.py"][..]),
        (
            "go",
            "data/price.txt",
            &["directory_test.go", "price_test.go"],
        ),
        ("vitest", "tools/main.rs", &["workflow.test.ts"]),
        ("vitest", "linked", &["workflow.test.ts"]),
        ("vitest", "src", &["workflow.test.ts"]),
        (
            "vitest",
            "binaries/bin/nested/main.rs",
            &["workflow.test.ts"],
        ),
    ] {
        let plan = report(
            dir.path(),
            &["tests", "plan", framework, "--full-suite-threshold", "off"],
            &["--changed-file", changed],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(selected_names(&plan), expected, "{plan}");
    }
}

#[test]
fn retargeted_fixture_directory_tracks_all_readers() {
    assert_fixture_readers("data", "change.diff");
    assert_fixture_readers("old", "missing.diff");
    assert_fixture_readers("old", "nested.diff");
}

fn assert_fixture_readers(target: &str, diff: &str) {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/cargo-retarget"), dir.path());
    symlink(target, dir.path().join("fixtures")).unwrap();
    if diff == "nested.diff" {
        symlink("../empty", dir.path().join("old/nested")).unwrap();
    }
    let plan = report(
        dir.path(),
        &["tests", "plan", "cargo", "--full-suite-threshold", "off"],
        &["--diff", diff],
    );
    assert_eq!(
        selected_names(&plan),
        [
            "tests/direct.rs",
            "tests/file.rs",
            "tests/folder.rs",
            "tests/repo.rs"
        ],
        "{plan}"
    );
}
