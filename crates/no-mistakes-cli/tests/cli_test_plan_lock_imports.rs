// no-mistakes-disable-file test-correspondence: exercises the compiled CLI against saved Git revisions
use crate::{common, saved_fixture};
use serde_json::Value;
use std::process::Command;

fn upgrade_with(
    dir: &str,
    config: Option<&str>,
    framework: &str,
    lock: &str,
    extra: &[&str],
) -> Value {
    let fixture = saved_fixture::materialize("test-plan", dir);
    let root = fixture.path();
    if let Some(config) = config {
        std::fs::copy(root.join(config), root.join(".no-mistakes.yml")).unwrap();
    }
    let changed = root.join(lock);
    let upgraded = root.join("upgraded");
    std::fs::rename(&changed, &upgraded).unwrap();
    std::fs::copy(root.join(format!("{lock}.base")), &changed).unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &["commit", "-qm", "base"],
    ] {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    std::fs::copy(upgraded, changed).unwrap();
    if framework == "checks" {
        let mut args = vec!["impacted-checks", "--root", root.to_str().unwrap()];
        args.extend_from_slice(extra);
        args.extend(["--format", "json", lock]);
        let output = common::run(&args);
        assert!(output.status.success(), "{output:?}");
        return serde_json::from_slice(&output.stdout).unwrap();
    }
    let mut args = vec![
        "tests",
        "plan",
        "--full-suite-threshold=off",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        lock,
        "--json",
    ];
    args.extend_from_slice(extra);
    let output = common::run(&args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn upgrade(framework: &str, lock: &str, fallback: bool) -> Value {
    upgrade_with(
        "lock-imports",
        fallback.then_some("fallback.yml"),
        framework,
        lock,
        &["--base", "HEAD"],
    )
}

fn selected(plan: &Value) -> Vec<&str> {
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn uv_imports_and_individual_gaps() {
    let plan = upgrade("python", "uv.lock", false);
    assert_eq!(
        selected(&plan),
        ["tests/test_quill.py", "tests/test_span.py"],
        "{plan}"
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{plan}");
    for name in ["lost-fern", "hidden-elm"] {
        assert!(
            warnings.iter().any(|w| {
                let message = w["message"].as_str().unwrap();
                message.contains(name)
                    && message.contains("Run the affected suite")
                    && message.contains("unaccountedChangedFilesFallback")
            }),
            "{plan}"
        );
    }
}

#[test]
fn poetry_imports() {
    let plan = upgrade("python", "poetry.lock", false);
    assert_eq!(selected(&plan), ["tests/test_quill.py"], "{plan}");
}

#[test]
fn composer_imports_through_setup() {
    let plan = upgrade("php", "composer.lock", false);
    assert_eq!(
        selected(&plan),
        [
            "tests/LegacyTest.php",
            "tests/LitTest.php",
            "tests/WickTest.php"
        ],
        "{plan}"
    );
}

#[test]
fn grouped_upgrade_honors_unaccounted_fallback() {
    let plan = upgrade("python", "uv.lock", true);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        5,
        "{plan}"
    );
}

#[test]
fn mixed_project_checks_only_warn_for_missing_importers() {
    for (lock, expected, gaps) in [
        (
            "composer.lock",
            &[
                "tests/LegacyTest.php",
                "tests/LitTest.php",
                "tests/WickTest.php",
            ][..],
            0,
        ),
        (
            "uv.lock",
            &["tests/test_quill.py", "tests/test_span.py"][..],
            2,
        ),
    ] {
        let report = upgrade("checks", lock, false);
        let files: Vec<_> = report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|check| check["files"][0].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{report}");
        assert_eq!(
            report["warnings"].as_array().unwrap().len(),
            gaps,
            "{report}"
        );
        assert!(
            report["skills"]
                .as_array()
                .unwrap()
                .iter()
                .any(|skill| skill["name"] == "dependency-rules"
                    && skill["files"] == serde_json::json!([lock])),
            "{report}"
        );
    }
    let poetry = upgrade("checks", "poetry.lock", false);
    assert!(
        poetry["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|skill| skill["name"] == "dependency-rules"
                && skill["files"] == serde_json::json!(["poetry.lock"])),
        "{poetry}"
    );
}

#[test]
fn composer_traces_local_function_and_const_helpers() {
    let plan = upgrade_with(
        "lock-imports-php-helpers",
        None,
        "php",
        "composer.lock",
        &["--base", "HEAD"],
    );
    assert_eq!(
        selected(&plan),
        [
            "tests/AliasedConstTest.php",
            "tests/AliasedFunctionTest.php",
            "tests/DirectTest.php",
            "tests/FullyQualifiedCallTest.php",
            "tests/FullyQualifiedConstTest.php",
            "tests/GlobalFallbackCallTest.php",
            "tests/GlobalFallbackConstTest.php",
            "tests/GroupedUseTest.php",
            "tests/UseConstTest.php",
            "tests/UseFunctionTest.php",
        ],
        "{plan}"
    );
    assert!(
        plan["warnings"].as_array().unwrap().is_empty(),
        "{plan}"
    );
}

#[test]
fn composer_warns_when_matching_helper_reaches_no_test() {
    let plan = upgrade_with(
        "lock-imports-php-unlinked",
        None,
        "php",
        "composer.lock",
        &["--base", "HEAD"],
    );
    assert_eq!(selected(&plan), ["tests/DirectTest.php"], "{plan}");
    assert_eq!(
        plan["unaccounted_changed_files"],
        serde_json::json!(["composer.lock"]),
        "{plan}"
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan}");
    let warning = &warnings[0];
    assert_eq!(warning["type"], "package-dependency-untraceable", "{plan}");
    assert_eq!(warning["file"], "composer.lock", "{plan}");
    let message = warning["message"].as_str().unwrap();
    assert!(
        message.contains("fable/lantern")
            && message.contains("src/dynamic_helper.php")
            && message.contains("unaccountedChangedFilesFallback"),
        "{plan}"
    );

    let fallback = upgrade_with(
        "lock-imports-php-unlinked",
        Some("fallback.yml"),
        "php",
        "composer.lock",
        &["--base", "HEAD"],
    );
    assert_eq!(fallback["fallback_triggered"], true, "{fallback}");
    let files: Vec<_> = fallback["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        ["tests/DirectTest.php", "tests/DynamicCallTest.php"],
        "{fallback}"
    );
}

#[test]
fn composer_functions_constants_and_psr0_without_trailing_underscore() {
    let plan = upgrade_with(
        "lock-imports-composer",
        None,
        "php",
        "composer.lock",
        &["--base", "HEAD"],
    );
    assert_eq!(
        selected(&plan),
        [
            "tests/EmberExactTest.php",
            "tests/EmberSubTest.php",
            "tests/GroupedFuncTest.php",
            "tests/HeatConstTest.php",
            "tests/QualifiedCallTest.php",
            "tests/QualifiedConstTest.php",
            "tests/SparkFuncTest.php",
            "tests/WickClassTest.php",
        ],
        "{plan}"
    );
    assert!(
        plan["warnings"].as_array().unwrap().is_empty(),
        "{plan}"
    );
}

#[test]
fn native_lock_gaps_stay_out_of_global_config_fallback() {
    let plan = upgrade_with(
        "lock-imports",
        Some("global-fallback.yml"),
        "python",
        "uv.lock",
        &["--base", "HEAD"],
    );
    assert_eq!(
        selected(&plan),
        ["tests/test_quill.py", "tests/test_span.py"],
        "{plan}"
    );
    assert_eq!(plan["warnings"].as_array().unwrap().len(), 2, "{plan}");

    let missing_base = upgrade_with(
        "lock-imports",
        None,
        "python",
        "uv.lock",
        &["--global-config-fallback", "true"],
    );
    assert_eq!(missing_base["fallback_triggered"], false, "{missing_base}");
    let warnings = missing_base["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| {
            w["type"] == "lockfile-no-baseline"
                && w["file"] == "uv.lock"
                && w["message"]
                    .as_str()
                    .unwrap()
                    .contains("unaccountedChangedFilesFallback")
        }),
        "{missing_base}"
    );
}

#[test]
fn non_owning_runner_warns_when_owner_unconfigured() {
    let report = upgrade_with(
        "lock-imports",
        Some("python-only.yml"),
        "checks",
        "composer.lock",
        &["--base", "HEAD"],
    );
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unaccounted-change" && w["file"] == "composer.lock"),
        "{report}"
    );

    let standalone = upgrade_with(
        "lock-imports",
        None,
        "python",
        "composer.lock",
        &["--base", "HEAD"],
    );
    assert!(
        standalone["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "unaccounted-change" && w["file"] == "composer.lock"),
        "{standalone}"
    );

    let mixed_no_base = upgrade_with("lock-imports", None, "checks", "uv.lock", &[]);
    let warnings = mixed_no_base["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w["type"] == "lockfile-no-baseline" && w["file"] == "uv.lock"),
        "{mixed_no_base}"
    );
    assert!(
        !warnings
            .iter()
            .any(|w| w["type"] == "unaccounted-change" && w["file"] == "uv.lock"),
        "{mixed_no_base}"
    );
}

#[test]
fn php_importer_warning_previews_only_long_lists() {
    for (dir, names) in [
        ("lock-imports-php-2", "`src/One.php`, `src/Two.php`"),
        ("lock-imports-php-7", "`src/Five.php`, `src/Four.php`, `src/One.php`, `src/Seven.php`, `src/Six.php` and 2 more"),
    ] {
        let plan = upgrade_with(dir, None, "php", "composer.lock", &["--base", "HEAD"]);
        assert_eq!(selected(&plan), ["tests/ItemTest.php"]);
        let warning = &plan["warnings"][0];
        assert_eq!(warning["type"], "package-dependency-untraceable");
        let message = warning["message"].as_str().unwrap();
        assert!(message.contains(names), "{message}");
        assert!(message.contains("Run the affected suite or enable unaccountedChangedFilesFallback."));
        assert_eq!(message.contains("--format explain"), dir.ends_with('7'));
        assert!(!plan.to_string().contains("src/Three.php"));
    }
}
