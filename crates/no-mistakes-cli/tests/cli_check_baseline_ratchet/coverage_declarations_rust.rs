use super::check;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;

fn counts(report: &Value) -> &Value {
    &report["baselineRatchet"]["counts"]["advisory:coverage-patch"]
}

fn files_in(items: &Value) -> BTreeSet<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn coverage_patch_distinguishes_rust_named_fns_inside_closures_and_preserves_ordinal_shifts() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-closure",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    fs::copy(
        fixture.join("initial/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("initial/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, written) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");
    assert_eq!(counts(&written)["baselined"], 1, "{written}");

    // Inserting a covered closure above `make_first` shifts `closure#1` -> `closure#2`
    // without changing the nested named function's fingerprint.
    fs::copy(
        fixture.join("insert-closure/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("insert-closure/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, shifted) = check(root, &["--config", config_path]);
    assert_eq!(status, 0, "{shifted}");
    assert_eq!(counts(&shifted)["baselined"], 1, "{shifted}");
    assert_eq!(counts(&shifted)["new"], 0, "{shifted}");
    assert_eq!(counts(&shifted)["stale"], 0, "{shifted}");

    // Swapping coverage to the identical statement in `second` inside the sibling closure fails.
    fs::copy(
        fixture.join("initial/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("swap-closure/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, swapped) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{swapped}");
    assert_eq!(counts(&swapped)["new"], 1, "{swapped}");
    assert_eq!(counts(&swapped)["stale"], 1, "{swapped}");
    assert_eq!(counts(&swapped)["baselined"], 0, "{swapped}");
}

#[test]
fn coverage_patch_reports_same_named_functions_in_sibling_rust_closures_incomplete() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-sibling-closure-same-name",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    fs::copy(
        fixture.join("initial/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("initial/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, written) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");
    assert_eq!(counts(&written)["baselined"], 1, "{written}");
    let baseline_before = fs::read(root.join("baseline.json")).unwrap();

    fs::copy(
        fixture.join("swap/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("swap/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, swapped) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{swapped}");
    assert!(
        swapped["baselineRatchet"]["new"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{swapped}"
    );
    assert!(
        swapped["baselineRatchet"]["stale"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{swapped}"
    );
    assert!(
        swapped["baselineRatchet"]["baselined"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{swapped}"
    );
    let incomplete: Vec<&Value> = swapped["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["consumer"] == "coverage-patch")
        .collect();
    assert_eq!(incomplete.len(), 1, "{swapped}");
    assert_eq!(incomplete[0]["file"], "src/service.rs");
    assert_eq!(incomplete[0]["property"], "declaration-scopes");
    assert_eq!(
        incomplete[0]["message"],
        "cannot distinguish same-named Rust declaration scopes"
    );
    assert!(
        swapped["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("src/service.rs")),
        "{swapped}"
    );

    let refresh = super::invoke(root, "json", &["--config", config_path, "--write-baseline"]);
    assert!(!refresh.status.success());
    assert_eq!(
        fs::read(root.join("baseline.json")).unwrap(),
        baseline_before
    );
}

#[test]
fn coverage_patch_reports_cfg_gated_same_named_rust_functions_incomplete() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-cfg-same-name",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    fs::copy(
        fixture.join("initial/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("initial/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, written) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");
    assert_eq!(counts(&written)["baselined"], 1, "{written}");
    let baseline_before = fs::read(root.join("baseline.json")).unwrap();

    fs::copy(
        fixture.join("swap/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("swap/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, swapped) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{swapped}");
    assert!(swapped["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(swapped["baselineRatchet"]["stale"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(swapped["baselineRatchet"]["baselined"]
        .as_array()
        .unwrap()
        .is_empty());
    let incomplete: Vec<&Value> = swapped["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["consumer"] == "coverage-patch")
        .collect();
    assert_eq!(incomplete.len(), 1, "{swapped}");
    assert_eq!(incomplete[0]["file"], "src/service.rs");
    assert_eq!(incomplete[0]["property"], "declaration-scopes");
    assert_eq!(
        incomplete[0]["message"],
        "cannot distinguish same-named Rust declaration scopes"
    );

    let refresh = super::invoke(root, "json", &["--config", config_path, "--write-baseline"]);
    assert!(!refresh.status.success());
    assert_eq!(
        fs::read(root.join("baseline.json")).unwrap(),
        baseline_before
    );
}

#[test]
fn coverage_patch_reports_incomplete_declaration_scopes_for_opaque_rust_macro_items() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-macro-items",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    fs::copy(
        fixture.join("initial/src/good.rs"),
        root.join("src/good.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("good-only/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, written) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");
    assert_eq!(counts(&written)["baselined"], 1, "{written}");
    let baseline_before = fs::read(root.join("baseline.json")).unwrap();

    // Uncovered line inside opaque macro input reports incomplete declaration analysis.
    fs::copy(
        fixture.join("initial/src/macro_items.rs"),
        root.join("src/macro_items.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("initial/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, initial) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{initial}");
    let incomplete_files: BTreeSet<&str> = initial["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["consumer"] == "coverage-patch")
        .map(|item| item["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        incomplete_files,
        BTreeSet::from(["src/macro_items.rs"]),
        "{initial}"
    );
    assert!(
        initial["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("src/macro_items.rs")),
        "{initial}"
    );
    assert_eq!(counts(&initial)["baselined"], 1, "{initial}");
    assert_eq!(counts(&initial)["new"], 0, "{initial}");
    assert_eq!(counts(&initial)["stale"], 0, "{initial}");
    assert_eq!(
        files_in(&initial["baselineRatchet"]["baselined"]),
        BTreeSet::from(["src/good.rs".to_owned()])
    );

    // Baseline refresh must refuse while declaration scopes inside opaque macros are unknown.
    let refresh = super::invoke(root, "json", &["--config", config_path, "--write-baseline"]);
    assert!(!refresh.status.success());
    assert!(String::from_utf8_lossy(&refresh.stderr)
        .contains("cannot write the check baseline without enabled checks and a complete report"));
    assert_eq!(
        fs::read(root.join("baseline.json")).unwrap(),
        baseline_before
    );

    // Swapping coverage to the second macro-supplied function also reports incomplete instead of passing.
    fs::copy(
        fixture.join("swap/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, swapped) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{swapped}");
    let swapped_incomplete: BTreeSet<&str> = swapped["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["consumer"] == "coverage-patch")
        .map(|item| item["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        swapped_incomplete,
        BTreeSet::from(["src/macro_items.rs"]),
        "{swapped}"
    );
}

#[test]
fn coverage_patch_advisory_declarations_rust_check_json_snapshot() {
    let closure_fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-closure",
    );
    let insert_repo =
        super::super::cli_snapshot_coverage_patch::committed_base(&closure_fixture.join("base"));
    fs::copy(
        closure_fixture.join("initial/src/service.rs"),
        insert_repo.path().join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        closure_fixture.join("initial/coverage.lcov"),
        insert_repo.path().join("coverage.lcov"),
    )
    .unwrap();
    let insert_cfg = insert_repo.path().join("advisory.yml");
    assert_eq!(
        check(
            insert_repo.path(),
            &["--config", insert_cfg.to_str().unwrap(), "--write-baseline"],
        )
        .0,
        0
    );
    fs::copy(
        closure_fixture.join("insert-closure/src/service.rs"),
        insert_repo.path().join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        closure_fixture.join("insert-closure/coverage.lcov"),
        insert_repo.path().join("coverage.lcov"),
    )
    .unwrap();

    let swap_repo =
        super::super::cli_snapshot_coverage_patch::committed_base(&closure_fixture.join("base"));
    fs::copy(
        closure_fixture.join("initial/src/service.rs"),
        swap_repo.path().join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        closure_fixture.join("initial/coverage.lcov"),
        swap_repo.path().join("coverage.lcov"),
    )
    .unwrap();
    let swap_cfg = swap_repo.path().join("advisory.yml");
    assert_eq!(
        check(
            swap_repo.path(),
            &["--config", swap_cfg.to_str().unwrap(), "--write-baseline"],
        )
        .0,
        0
    );
    fs::copy(
        closure_fixture.join("swap-closure/coverage.lcov"),
        swap_repo.path().join("coverage.lcov"),
    )
    .unwrap();

    let macro_fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-macro-items",
    );
    let macro_repo =
        super::super::cli_snapshot_coverage_patch::committed_base(&macro_fixture.join("base"));
    fs::copy(
        macro_fixture.join("initial/src/good.rs"),
        macro_repo.path().join("src/good.rs"),
    )
    .unwrap();
    fs::copy(
        macro_fixture.join("good-only/coverage.lcov"),
        macro_repo.path().join("coverage.lcov"),
    )
    .unwrap();
    let macro_cfg = macro_repo.path().join("advisory.yml");
    assert_eq!(
        check(
            macro_repo.path(),
            &["--config", macro_cfg.to_str().unwrap(), "--write-baseline"],
        )
        .0,
        0
    );
    fs::copy(
        macro_fixture.join("initial/src/macro_items.rs"),
        macro_repo.path().join("src/macro_items.rs"),
    )
    .unwrap();
    fs::copy(
        macro_fixture.join("swap/coverage.lcov"),
        macro_repo.path().join("coverage.lcov"),
    )
    .unwrap();

    let cases = [
        (
            "closure_insert",
            insert_repo.path().to_path_buf(),
            insert_cfg,
        ),
        ("closure_swap", swap_repo.path().to_path_buf(), swap_cfg),
        (
            "macro_items_swap_incomplete",
            macro_repo.path().to_path_buf(),
            macro_cfg,
        ),
    ];
    super::super::check_json_snapshot::assert_saved_fixture_report(
        "coverage_patch_advisory_declarations_rust",
        &cases,
        &[],
        &[],
    );
}
