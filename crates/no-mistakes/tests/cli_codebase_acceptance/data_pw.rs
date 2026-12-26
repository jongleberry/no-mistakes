use super::common::{assert_success, fixture, run, run_in, run_json, stdout};

#[test]
fn data_pw_json_reports_source_and_test() {
    let root = fixture("data-pw");
    let value = run_json(&root, &["data-pw", "search-bar"]);
    assert_eq!(value["value"], "search-bar");

    let source: Vec<&str> = value["source"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["file"].as_str().unwrap())
        .collect();
    assert_eq!(source, vec!["app/search.tsx", "components/widget.tsx"]);

    let test: Vec<&str> = value["test"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["file"].as_str().unwrap())
        .collect();
    assert_eq!(test, vec!["e2e/search.spec.ts"]);
}

#[test]
fn data_pw_include_filters_sections() {
    let root = fixture("data-pw");
    let value = run_json(&root, &["data-pw", "search-bar", "--include", "test"]);
    assert!(value.get("source").is_none());
    assert!(value.get("test").is_some());
}

#[test]
fn data_pw_attribute_override() {
    let root = fixture("data-pw");
    let value = run_json(
        &root,
        &["data-pw", "search-bar", "--attribute", "data-testid"],
    );
    let source: Vec<&str> = value["source"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["file"].as_str().unwrap())
        .collect();
    assert_eq!(source, vec!["components/widget.tsx"]);
}

#[test]
fn data_pw_paths_format() {
    let root = fixture("data-pw");
    let root_arg = root.to_string_lossy();
    let output = run(&[
        "data-pw",
        "search-bar",
        "--root",
        root_arg.as_ref(),
        "--format",
        "paths",
    ]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("app/search.tsx"));
    assert!(text.contains("e2e/search.spec.ts"));
}

#[test]
fn data_pw_human_and_md_formats() {
    let root = fixture("data-pw");
    let human = run_in(&root, &["data-pw", "search-bar"]);
    assert_success(&human);
    assert!(stdout(&human).contains("app/search.tsx:3"));

    let md = run_in(&root, &["data-pw", "search-bar", "--format", "md"]);
    assert_success(&md);
    assert!(stdout(&md).contains("# data-pw `search-bar`"));
}

#[test]
fn data_pw_yml_and_filtered_sections() {
    let root = fixture("data-pw");
    let yml = run_in(&root, &["data-pw", "search-bar", "--format", "yml"]);
    assert_success(&yml);
    assert!(stdout(&yml).contains("value: search-bar"));

    // --include test drops the source section and keeps the test section.
    let human = run_in(&root, &["data-pw", "search-bar", "--include", "test"]);
    assert_success(&human);
    let human_out = stdout(&human);
    assert!(human_out.contains("e2e/search.spec.ts"));
    assert!(!human_out.contains("app/search.tsx"));

    let md = run_in(
        &root,
        &[
            "data-pw",
            "search-bar",
            "--include",
            "test",
            "--format",
            "md",
        ],
    );
    assert_success(&md);
    let md_out = stdout(&md);
    assert!(md_out.contains("## Test"));
    assert!(!md_out.contains("## Source"));
}

#[test]
fn data_pw_without_configured_attributes_errors() {
    // The effects fixture has no tests.playwright.selectors.testIds configured.
    let root = fixture("effects");
    let root_arg = root.to_string_lossy();
    let output = run(&["data-pw", "search-bar", "--root", root_arg.as_ref()]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no selector attributes"));
}

#[test]
fn data_pw_value_not_found_is_empty_success() {
    let root = fixture("data-pw");
    let value = run_json(&root, &["data-pw", "missing-value"]);
    assert!(value["source"].as_array().unwrap().is_empty());
    assert!(value["test"].as_array().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn data_pw_warns_and_lists_unreadable_source() {
    use std::os::unix::fs::PermissionsExt;

    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/data-pw/unreadable-source");
    let copy = crate::saved_fixture::materialize_path(&base.join("fixture"));
    let locked = copy.path().join("app/locked.tsx");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let result = std::panic::catch_unwind(|| {
        let output = run_in(copy.path(), &["data-pw", "checkout", "--format", "json"]);
        assert_success(&output);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("warning: app/locked.tsx:"), "{stderr}");
        let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(value["source"][0]["file"], "app/ok.tsx");
        assert_eq!(value["incompleteFiles"][0]["file"], "app/locked.tsx");
    });
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }

    let clean = run_in(
        &base.join("clean"),
        &["data-pw", "checkout", "--format", "json"],
    );
    assert_success(&clean);
    let value: serde_json::Value = serde_json::from_str(&stdout(&clean)).unwrap();
    assert!(value.get("incompleteFiles").is_none());
    assert_eq!(value["source"].as_array().unwrap().len(), 2);
}

#[cfg(unix)]
#[test]
fn check_reports_unreadable_vite_config_with_two_configs() {
    use std::os::unix::fs::PermissionsExt;

    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unreadable-vite-two-configs");
    let copy = crate::saved_fixture::materialize_path(&base.join("fixture"));
    let locked = copy.path().join("apps/beta/vite.config.ts");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let result = std::panic::catch_unwind(|| {
        let output = run_in(copy.path(), &["check", "--format", "json"]);
        assert_eq!(
            output.status.code(),
            Some(1),
            "stdout: {}\nstderr: {}",
            stdout(&output),
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("incomplete project-root-inference apps/beta/vite.config.ts:"),
            "{stderr}"
        );
        let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let incomplete = value["incomplete"].as_array().unwrap();
        assert!(
            incomplete.iter().any(|entry| {
                entry["consumer"] == "project-root-inference"
                    && entry["file"] == "apps/beta/vite.config.ts"
            }),
            "{value}"
        );
    });
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }

    let clean = run_in(&base.join("clean"), &["check", "--format", "json"]);
    assert_success(&clean);
    let value: serde_json::Value = serde_json::from_str(&stdout(&clean)).unwrap();
    let has_incomplete = value
        .get("incomplete")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|items| !items.is_empty());
    assert!(!has_incomplete, "{value}");
}
