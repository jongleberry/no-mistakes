use no_mistakes_invocation::RepoPath;

#[test]
fn duplicate_body_checks_reject_stale_literal_includes() {
    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies")
        .with_file_name("review")
        .join("include-scope");
    let saved = no_mistakes::test_support::materialize_saved_fixture(&fixture);
    let root = saved.path();
    let direct = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root
    })));
    let aggregate =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root, "reports": [{"type":"check"}]
        })));
    for error in [
        direct.unwrap_err().to_string(),
        aggregate.unwrap_err().to_string(),
    ] {
        assert!(error.contains("spec/missing.test.js"), "{error}");
    }
}

#[test]
fn duplicate_body_checks_include_nested_project_files() {
    use no_mistakes::test_support::{
        git_add_all, git_commit_all, git_init, materialize_saved_fixture, rule_fixture_root,
    };

    let review = rule_fixture_root("test-no-duplicate-bodies").with_file_name("review");
    let fixture = RepoPath::resolve_os_path(&review, "include-scope/nested");
    let saved = materialize_saved_fixture(&fixture);
    let root = saved.path();
    let component = RepoPath::resolve_os_path(root, "component");
    git_init(&component);
    git_commit_all(&component, "sample");
    git_init(root);
    git_add_all(root);
    let direct = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root
    })))
    .unwrap();
    let aggregate =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root, "reports": [{"type":"check"}]
        })))
        .unwrap();
    let direct: serde_json::Value = serde_json::from_str(&direct).unwrap();
    let aggregate: serde_json::Value = serde_json::from_str(&aggregate).unwrap();
    assert_eq!(direct["rules"][0]["file"], "component/sample.test.js");
    assert_eq!(direct["rules"].as_array().unwrap().len(), 2);
    assert_eq!(direct["advisories"], serde_json::json!([]));
    assert_eq!(
        direct["advisories"],
        aggregate["reports"][0]["result"]["advisories"]
    );
    assert_eq!(direct["rules"], aggregate["reports"][0]["result"]["rules"]);
}

#[test]
fn duplicate_body_report_uses_its_own_root_for_untracked_checkouts() {
    use no_mistakes::test_support::{git_init, materialize_saved_fixture, rule_fixture_root};

    let review = rule_fixture_root("test-no-duplicate-bodies").with_file_name("review");
    let saved = materialize_saved_fixture(&review.join("include-scope"));
    let batch = saved.path();
    std::fs::rename(batch.join(".gitignore.fixture"), batch.join(".gitignore")).unwrap();
    git_init(batch);
    let root = batch.join("nested");
    git_init(&root);
    git_init(&RepoPath::resolve_os_path(&root, "component"));
    let config = RepoPath::resolve_os_path(&root, "literal-only.yml");
    let direct = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root, "config": config
    })))
    .unwrap();
    let aggregate =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": batch, "reports": [{"type":"check", "root":root, "config":config}]
        })))
        .unwrap();
    let direct: serde_json::Value = serde_json::from_str(&direct).unwrap();
    let aggregate: serde_json::Value = serde_json::from_str(&aggregate).unwrap();
    assert_eq!(direct["rules"][0]["file"], "component/sample.test.js");
    assert_eq!(direct["rules"], aggregate["reports"][0]["result"]["rules"]);
}
