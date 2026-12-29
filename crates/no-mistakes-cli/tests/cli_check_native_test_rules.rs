use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn test_no_skips_mounts_check_json_snapshot() {
    let root = rules_path("test-no-skips", "mounts", "");
    assert_saved_fixture(
        "test_no_skips_mounts",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_child_failures_check_json_snapshot() {
    let source = rules_path("test-no-skips", "child-failures", "");
    let copy = super::saved_fixture::materialize_path(&source);
    let root = copy.path().to_path_buf();
    // Saved under another name, so that no committed module is unreadable.
    let harness = root.join("unreadable/harness.rs");
    std::fs::rename(harness.with_extension("rs.fixture"), harness).unwrap();
    assert_saved_fixture(
        "test_no_skips_child_failures",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_identity_check_json_snapshot() {
    let root = rules_path("test-no-skips", "identity", "");
    assert_saved_fixture(
        "test_no_skips_identity",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_native_check_json_snapshot() {
    let root = rules_path("test-no-skips", "fixture", "");
    assert_saved_fixture(
        "test_no_skips_native",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            (
                "allow_conditional",
                root.clone(),
                root.join("allow-conditional.yml"),
            ),
            ("partial", root.clone(), root.join("partial.yml")),
        ],
    );
}

#[test]
fn test_no_skips_rust_modules_check_json_snapshot() {
    let root = rules_path("test-no-skips", "rust-modules", "");
    assert_saved_fixture(
        "test_no_skips_rust_modules",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("partial", root.clone(), root.join("partial.yml")),
        ],
    );
}

#[test]
fn test_no_duplicate_bodies_native_check_json_snapshot() {
    let root = rules_path("test-no-duplicate-bodies", "native", "");
    assert_saved_fixture(
        "test_no_duplicate_bodies_native",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("partial", root.clone(), root.join("partial.yml")),
        ],
    );
}

#[test]
fn test_no_skips_xctest_bases_check_json_snapshot() {
    let root = rules_path("test-no-skips", "xctest-bases", "");
    assert_saved_fixture(
        "test_no_skips_xctest_bases",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("report", root.clone(), root.join("report.yml")),
            (
                "allow_conditional",
                root.clone(),
                root.join("allow-conditional.yml"),
            ),
        ],
    );
}

#[test]
fn test_no_duplicate_bodies_xctest_bases_check_json_snapshot() {
    let root = rules_path("test-no-duplicate-bodies", "xctest-bases", "");
    assert_saved_fixture(
        "test_no_duplicate_bodies_xctest_bases",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("report", root.clone(), root.join("report.yml")),
            ("ignore", root.clone(), root.join("ignore.yml")),
        ],
    );
}

#[test]
fn test_no_live_repository_scan_native_check_json_snapshot() {
    let root = rules_path("test-no-live-repository-scan", "native", "");
    assert_saved_fixture(
        "test_no_live_repository_scan_native",
        &[
            ("go", root.clone(), root.join("go.yml")),
            ("go_report", root.clone(), root.join("go-report.yml")),
            ("csharp", root.clone(), root.join("csharp.yml")),
            ("swift", root.clone(), root.join("swift.yml")),
            ("csharp_names", root.clone(), root.join("csharp-names.yml")),
            ("swift_names", root.clone(), root.join("swift-names.yml")),
        ],
    );
}

#[test]
fn test_no_retries_native_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture/native", "");
    assert_saved_fixture(
        "test_no_retries_native",
        &[("native", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_cfg_alternatives_check_json_snapshot() {
    let root = rules_path("test-no-skips", "cfg-alternatives", "");
    assert_saved_fixture(
        "test_no_skips_cfg_alternatives",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_path_overrides_check_json_snapshot() {
    let root = rules_path("test-no-skips", "path-overrides", "");
    assert_saved_fixture(
        "test_no_skips_path_overrides",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_module_paths_check_json_snapshot() {
    let root = rules_path("test-no-skips", "module-paths", "");
    assert_saved_fixture(
        "test_no_skips_module_paths",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn test_no_skips_cargo_targets_check_json_snapshot() {
    let root = rules_path("test-no-skips", "cargo-targets", "");
    assert_saved_fixture(
        "test_no_skips_cargo_targets",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("partial", root.clone(), root.join("partial.yml")),
        ],
    );
}

#[test]
fn test_no_retries_nextest_latin1_check_json_snapshot() {
    let cases = ["disabled", "enabled", "utf8"].map(|case| {
        let root = rules_path("test-no-retries", "fixture/nextest-latin1", case);
        let config = root.join(".no-mistakes.yml");
        (case, root, config)
    });
    assert_saved_fixture("test_no_retries_nextest_latin1", &cases);
}

#[test]
fn multilingual_skips_and_duplicate_bodies() {
    let root = rules_path("test-no-skips", "multilingual", "");
    let result = super::check_json_snapshot::assert_saved_fixture_report(
        "multilingual_tests",
        &[
            ("all", root.clone(), root.join(".no-mistakes.yml")),
            ("allowed", root.clone(), root.join("allowed.yml")),
        ],
        &[],
        &[],
    );
    let all = result["all"]["report"]["rules"].as_array().unwrap();
    for file in [
        "test_math.py",
        "test_edges.py",
        "MathTest.php",
        "NamespaceTest.php",
        "InheritedTest.php",
        "math_spec.rb",
        "MathTest.java",
        "MathTest.kt",
    ] {
        for rule in ["test-no-skips", "test-no-duplicate-bodies"] {
            assert!(
                all.iter().any(|r| r["file"] == file && r["rule"] == rule),
                "{file}: {rule}"
            );
        }
    }
    let conditional = |item: &&serde_json::Value| item["target"] == "conditional";
    assert_eq!(all.iter().filter(conditional).count(), 17);
    let allowed = result["allowed"]["report"]["rules"].as_array().unwrap();
    assert_eq!(allowed.len() + 17, all.len());
}

#[test]
fn multilingual_setup_skips_without_duplicate_bodies() {
    let root = rules_path("test-no-skips", "setup", "");
    assert_saved_fixture(
        "multilingual_setup",
        &[
            ("all", root.clone(), root.join(".no-mistakes.yml")),
            ("allowed", root.clone(), root.join("allowed.yml")),
        ],
    );
}

#[test]
fn multilingual_test_containers() {
    let root = rules_path("test-no-skips", "containers", "");
    assert_saved_fixture(
        "multilingual_containers",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn multilingual_discovery_and_analysis_gaps() {
    let root = rules_path("test-no-skips", "discovery", "");
    assert_saved_fixture(
        "multilingual_discovery",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("conditional", root.clone(), root.join("allowed.yml")),
            ("unresolved", root.clone(), root.join("report.yml")),
        ],
    );
}

#[test]
fn multilingual_inherited_tests_and_hooks() {
    let root = rules_path("test-no-skips", "inheritance", "");
    assert_saved_fixture(
        "multilingual_inherited",
        &[("python", root.clone(), root.join(".no-mistakes.yml"))],
    );
    assert_saved_fixture(
        "multilingual_metadata",
        &[("ruby_and_jvm", root.clone(), root.join("other.yml"))],
    );
}

#[test]
fn python_block_discovery_check_json_snapshot() {
    let root = rules_path("test-no-skips", "python-blocks", "");
    let repro = rules_path("test-no-skips", "python-repro", "");
    assert_saved_fixture(
        "python_block_discovery",
        &[
            (
                "reproduction",
                repro.clone(),
                repro.join(".no-mistakes.yml"),
            ),
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("allow_conditional", root.clone(), root.join("allowed.yml")),
        ],
    );
}

#[test]
fn python_binding_discovery_check_json_snapshot() {
    let root = rules_path("test-no-skips", "python-bindings", "");
    let overrides = rules_path("test-no-skips", "python-overrides", "");
    assert_saved_fixture(
        "python_binding_discovery",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            (
                "overrides",
                overrides.clone(),
                overrides.join(".no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn python_assigned_marks_check_json_snapshot() {
    let root = rules_path("test-no-skips", "python-assigned", "");
    assert_saved_fixture(
        "python_assigned_marks",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn python_helper_marks_check_json_snapshot() {
    let root = rules_path("test-no-skips", "python-helpers", "");
    assert_saved_fixture(
        "python_helper_marks",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn python_surviving_bindings_check_json_snapshot() {
    let root = rules_path("test-no-skips", "python-survivors", "");
    assert_saved_fixture(
        "python_survivors",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn python_marked_alias_survives_source_deletion() {
    let root = rules_path("test-no-skips", "python-mark-deletion", "");
    assert_saved_fixture(
        "python_mark_deletion",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn django_check_json_snapshot() {
    let root = rules_path("test-no-skips", "django", "");
    assert_saved_fixture(
        "django",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("extended", root.clone(), root.join("extended.yml")),
            ("inheritance", root.clone(), root.join("inheritance.yml")),
            ("collection", root.clone(), root.join("collection.yml")),
            ("unknown", root.clone(), root.join("unconfigured.yml")),
            ("invalid_skip", root.clone(), root.join("test-no-skips.yml")),
            (
                "invalid_duplicate",
                root.clone(),
                root.join("test-no-duplicate-bodies.yml"),
            ),
        ],
    );
}
