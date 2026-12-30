use no_mistakes::test_support::{git_init, materialize_saved_fixture, rule_fixture_root};
use no_mistakes_invocation::RepoPath;

fn init_file_ignored_component(component: &std::path::Path) {
    std::fs::rename(
        RepoPath::resolve_os_path(component, ".gitignore.file-ignore"),
        RepoPath::resolve_os_path(component, ".gitignore"),
    )
    .unwrap();
    git_init(component);
    assert!(std::process::Command::new("git")
        .current_dir(component)
        .args([
            "add",
            "-f",
            ".gitignore",
            "placeholder.js",
            "sample.test.js",
        ])
        .status()
        .unwrap()
        .success());
}

fn check_rules(root: &std::path::Path, config: &std::path::Path) -> serde_json::Value {
    let direct: serde_json::Value = serde_json::from_str(
        &crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root, "config": config
        })))
        .unwrap(),
    )
    .unwrap();
    direct["rules"].clone()
}

fn batch_check_rules(
    batch_root: &std::path::Path,
    report_root: &std::path::Path,
    config: &std::path::Path,
) -> serde_json::Value {
    let batch: serde_json::Value = serde_json::from_str(
        &crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": batch_root,
            "reports": [{"type": "check", "root": report_root, "config": config}]
        })))
        .unwrap(),
    )
    .unwrap();
    batch["reports"][0]["result"]["rules"].clone()
}

#[test]
fn duplicate_body_non_git_parent_matches_standalone_and_batch_for_nested_literals() {
    let review = rule_fixture_root("test-no-duplicate-bodies").with_file_name("review");
    let saved =
        materialize_saved_fixture(&RepoPath::resolve_os_path(&review, "include-scope/nested"));
    let root = saved.path();
    init_file_ignored_component(&RepoPath::resolve_os_path(root, "component"));

    let literal_cfg = RepoPath::resolve_os_path(root, "literal-only.yml");
    let glob_cfg = RepoPath::resolve_os_path(root, "glob-only.yml");
    let project_cfg = RepoPath::resolve_os_path(root, "project-only.yml");

    for (config, expected_rules) in [
        (&literal_cfg, 1usize),
        (&glob_cfg, 0usize),
        (&project_cfg, 2usize),
    ] {
        let direct = check_rules(root, config);
        let batch = batch_check_rules(root, root, config);
        assert_eq!(direct.as_array().unwrap().len(), expected_rules, "{direct}");
        assert_eq!(direct, batch);
    }

    std::fs::rename(
        RepoPath::resolve_os_path(root, ".gitignore.fixture"),
        RepoPath::resolve_os_path(root, ".gitignore"),
    )
    .unwrap();
    let direct_ignored = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root, "config": literal_cfg
    })));
    let batch_ignored =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root, "reports": [{"type": "check", "config": literal_cfg}]
        })));
    for err in [
        direct_ignored.unwrap_err().to_string(),
        batch_ignored.unwrap_err().to_string(),
    ] {
        assert!(err.contains("component/sample.test.js"), "{err}");
    }
    let project_direct = check_rules(root, &project_cfg);
    let project_batch = batch_check_rules(root, root, &project_cfg);
    assert_eq!(project_direct.as_array().unwrap().len(), 1);
    assert_eq!(project_direct[0]["file"], "component/sample.test.js");
    assert_eq!(project_direct, project_batch);
}

#[test]
fn duplicate_body_non_git_batch_ignores_outer_gitignore_for_nested_report_root() {
    let review = rule_fixture_root("test-no-duplicate-bodies").with_file_name("review");
    for outer_ignore in [
        None,
        Some((".gitignore.fixture", ".gitignore")),
        Some((".gitignore.nested-component", ".gitignore")),
        Some((".gitignore.nested-component", ".ignore")),
    ] {
        let saved = materialize_saved_fixture(&RepoPath::resolve_os_path(&review, "include-scope"));
        let batch = saved.path();
        // A leftover .git directory without HEAD must not enable parent ignores.
        if outer_ignore == Some((".gitignore.nested-component", ".gitignore")) {
            std::fs::rename(batch.join(".git.incomplete"), batch.join(".git")).unwrap();
        }
        if let Some((fixture, target)) = outer_ignore {
            std::fs::rename(
                RepoPath::resolve_os_path(batch, fixture),
                RepoPath::resolve_os_path(batch, target),
            )
            .unwrap();
        }
        let nested = RepoPath::resolve_os_path(batch, "nested");
        init_file_ignored_component(&RepoPath::resolve_os_path(&nested, "component"));
        for (config_name, expected_rules) in [("literal-only.yml", 1usize), ("project-only.yml", 2)]
        {
            let config = RepoPath::resolve_os_path(&nested, config_name);
            let direct = check_rules(&nested, &config);
            let aggregate = batch_check_rules(batch, &nested, &config);
            assert_eq!(
                direct.as_array().unwrap().len(),
                expected_rules,
                "{outer_ignore:?} {config_name}: {direct}"
            );
            assert!(
                direct
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|rule| rule["file"] == "component/sample.test.js"),
                "{outer_ignore:?} {config_name}: {direct}"
            );
            assert_eq!(direct, aggregate, "{outer_ignore:?} {config_name}");
        }
    }
}
