use super::check;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const LANGUAGES: [&str; 5] = [
    "src/service.cs",
    "src/service.py",
    "src/service.rs",
    "src/service.swift",
    "src/service.ts",
];

fn copy_sources(from: &Path, to: &Path) {
    for file in LANGUAGES {
        fs::copy(from.join(file), to.join(file)).unwrap();
    }
    fs::copy(from.join("coverage.lcov"), to.join("coverage.lcov")).unwrap();
}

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
fn coverage_patch_distinguishes_identical_misses_across_declarations_and_preserves_line_moves() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    copy_sources(&fixture.join("initial"), root);
    let (status, written) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");
    assert_eq!(counts(&written)["baselined"], 5, "{written}");

    // Inserting covered lines (including covered inline callbacks) above each miss preserves identity.
    copy_sources(&fixture.join("insert-above"), root);
    let (status, moved) = check(root, &["--config", config_path]);
    assert_eq!(status, 0, "{moved}");
    assert_eq!(counts(&moved)["baselined"], 5, "{moved}");
    assert_eq!(counts(&moved)["new"], 0, "{moved}");
    assert_eq!(counts(&moved)["stale"], 0, "{moved}");

    // Swapping coverage to an identical statement in another declaration fails with new + stale.
    copy_sources(&fixture.join("initial"), root);
    fs::copy(
        fixture.join("swap/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, swapped) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{swapped}");
    assert_eq!(counts(&swapped)["new"], 5, "{swapped}");
    assert_eq!(counts(&swapped)["stale"], 5, "{swapped}");
    assert_eq!(counts(&swapped)["baselined"], 0, "{swapped}");
    let expected: BTreeSet<String> = LANGUAGES.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(files_in(&swapped["baselineRatchet"]["new"]), expected);
    assert_eq!(files_in(&swapped["baselineRatchet"]["stale"]), expected);

    // Introducing a second identical miss in the other declaration fails with new: 1, baselined: 1 per file.
    fs::copy(
        fixture.join("second-miss/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, doubled) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{doubled}");
    assert_eq!(counts(&doubled)["new"], 5, "{doubled}");
    assert_eq!(counts(&doubled)["baselined"], 5, "{doubled}");
    assert_eq!(counts(&doubled)["stale"], 0, "{doubled}");
}

#[test]
fn coverage_patch_migrates_legacy_count_allowances_across_languages() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    copy_sources(&fixture.join("initial"), root);
    fs::copy(
        fixture.join("initial/legacy-baseline.json"),
        root.join("baseline.json"),
    )
    .unwrap();
    let legacy_doc: Value =
        serde_json::from_str(&fs::read_to_string(root.join("baseline.json")).unwrap()).unwrap();

    // Existing count-based allowances remain readable without sudden failures.
    let (status, compat) = check(root, &["--config", config_path]);
    assert_eq!(status, 0, "{compat}");
    assert_eq!(counts(&compat)["baselined"], 5, "{compat}");
    assert_eq!(counts(&compat)["new"], 0, "{compat}");
    assert_eq!(counts(&compat)["stale"], 0, "{compat}");

    // Refreshing upgrades active legacy entries to declaration-scoped fingerprints.
    let (status, upgraded) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{upgraded}");
    assert_eq!(upgraded["baselineRatchet"]["baselineUpdated"], true);
    let refreshed_doc: Value =
        serde_json::from_str(&fs::read_to_string(root.join("baseline.json")).unwrap()).unwrap();
    let legacy_fps: BTreeSet<&str> = legacy_doc["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["fingerprint"].as_str().unwrap())
        .collect();
    let refreshed_fps: BTreeSet<&str> = refreshed_doc["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["fingerprint"].as_str().unwrap())
        .collect();
    assert_eq!(refreshed_doc["entries"].as_array().unwrap().len(), 5);
    assert!(
        legacy_fps.is_disjoint(&refreshed_fps),
        "refresh must replace legacy fingerprints: {refreshed_doc}"
    );

    // After migration, swapping coverage to the second declaration fails across every language.
    fs::copy(
        fixture.join("swap/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, swapped) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{swapped}");
    assert_eq!(counts(&swapped)["new"], 5, "{swapped}");
    assert_eq!(counts(&swapped)["stale"], 5, "{swapped}");
    assert_eq!(counts(&swapped)["baselined"], 0, "{swapped}");
}

#[test]
fn coverage_patch_rejects_top_level_allowance_transfer_into_function() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/top-level",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    fs::copy(
        fixture.join("initial/src/audit.ts"),
        root.join("src/audit.ts"),
    )
    .unwrap();
    fs::copy(
        fixture.join("initial/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    fs::copy(
        fixture.join("initial/legacy-baseline.json"),
        root.join("baseline.json"),
    )
    .unwrap();

    // Pre-upgrade line-only baseline matches the top-level miss and upgrades on refresh.
    let (status, compat) = check(root, &["--config", config_path]);
    assert_eq!(status, 0, "{compat}");
    assert_eq!(counts(&compat)["baselined"], 1, "{compat}");
    let (status, refreshed) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{refreshed}");

    // Shifting coverage from top-level to an identical statement inside `save()` must fail.
    fs::copy(
        fixture.join("swap/coverage.lcov"),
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
fn coverage_patch_distinguishes_typescript_getter_and_setter_accessors() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/accessors",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    fs::copy(
        fixture.join("initial/src/store.ts"),
        root.join("src/store.ts"),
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

    // Inserting a covered line inside the getter preserves identity.
    fs::copy(
        fixture.join("insert-above/src/store.ts"),
        root.join("src/store.ts"),
    )
    .unwrap();
    fs::copy(
        fixture.join("insert-above/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, moved) = check(root, &["--config", config_path]);
    assert_eq!(status, 0, "{moved}");
    assert_eq!(counts(&moved)["baselined"], 1, "{moved}");

    // Covering the getter while missing the identical statement in the setter must fail.
    fs::copy(
        fixture.join("initial/src/store.ts"),
        root.join("src/store.ts"),
    )
    .unwrap();
    fs::copy(
        fixture.join("swap/coverage.lcov"),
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
fn coverage_patch_preserves_rust_declarations_with_opaque_macros() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/rust-macro",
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

    // Adding a covered opaque macro invocation (e.g. tracing::info!(value = %value))
    // inside `first` must preserve its declaration-scoped fingerprint.
    fs::copy(
        fixture.join("insert-macro/src/service.rs"),
        root.join("src/service.rs"),
    )
    .unwrap();
    fs::copy(
        fixture.join("insert-macro/coverage.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    let (status, inserted) = check(root, &["--config", config_path]);
    assert_eq!(status, 0, "{inserted}");
    assert_eq!(counts(&inserted)["baselined"], 1, "{inserted}");
    assert_eq!(counts(&inserted)["new"], 0, "{inserted}");
    assert_eq!(counts(&inserted)["stale"], 0, "{inserted}");

    // Swapping coverage to the identical miss inside `second` (also containing an opaque macro) must fail.
    fs::copy(
        fixture.join("swap-macro/coverage.lcov"),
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
fn coverage_patch_reports_declaration_extraction_failures_without_false_debt() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations/partial-parse",
    );
    let repository =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    let config = root.join("advisory.yml");
    let config_path = config.to_str().unwrap();

    for file in [
        "src/good.ts",
        "src/broken.ts",
        "src/broken.rs",
        "coverage.lcov",
    ] {
        fs::copy(fixture.join("initial").join(file), root.join(file)).unwrap();
    }
    let (status, written) = check(root, &["--config", config_path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");
    assert_eq!(counts(&written)["baselined"], 3, "{written}");
    let baseline_before = fs::read(root.join("baseline.json")).unwrap();

    // Introduce syntax errors in broken.ts and broken.rs while good.ts remains valid.
    for file in ["src/broken.ts", "src/broken.rs"] {
        fs::copy(fixture.join("broken").join(file), root.join(file)).unwrap();
    }
    let (status, partial) = check(root, &["--config", config_path]);
    assert_eq!(status, 1, "{partial}");
    let incomplete_files: BTreeSet<&str> = partial["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["consumer"] == "coverage-patch")
        .map(|item| item["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        incomplete_files,
        BTreeSet::from(["src/broken.rs", "src/broken.ts"]),
        "{partial}"
    );
    let warnings = partial["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w.as_str().unwrap().contains("src/broken.ts"))
            && warnings
                .iter()
                .any(|w| w.as_str().unwrap().contains("src/broken.rs")),
        "{partial}"
    );
    // Healthy files still evaluate against the baseline; broken files produce no false new/stale debt.
    assert_eq!(counts(&partial)["baselined"], 1, "{partial}");
    assert_eq!(counts(&partial)["new"], 0, "{partial}");
    assert_eq!(counts(&partial)["stale"], 0, "{partial}");
    assert_eq!(
        files_in(&partial["baselineRatchet"]["baselined"]),
        BTreeSet::from(["src/good.ts".to_owned()])
    );

    // Refreshing the baseline during an extraction failure must be rejected and leave baseline.json intact.
    let refresh = super::invoke(root, "json", &["--config", config_path, "--write-baseline"]);
    assert!(!refresh.status.success());
    assert!(String::from_utf8_lossy(&refresh.stderr)
        .contains("cannot write the check baseline without enabled checks and a complete report"));
    assert_eq!(
        fs::read(root.join("baseline.json")).unwrap(),
        baseline_before
    );
}

#[test]
fn coverage_patch_advisory_declarations_check_json_snapshot() {
    let fixture = super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations",
    );

    let swap_repo =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    copy_sources(&fixture.join("initial"), swap_repo.path());
    let swap_cfg = swap_repo.path().join("advisory.yml");
    let (status, _) = check(
        swap_repo.path(),
        &["--config", swap_cfg.to_str().unwrap(), "--write-baseline"],
    );
    assert_eq!(status, 0);
    fs::copy(
        fixture.join("swap/coverage.lcov"),
        swap_repo.path().join("coverage.lcov"),
    )
    .unwrap();

    let insert_repo =
        super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    copy_sources(&fixture.join("initial"), insert_repo.path());
    let insert_cfg = insert_repo.path().join("advisory.yml");
    let (status, _) = check(
        insert_repo.path(),
        &["--config", insert_cfg.to_str().unwrap(), "--write-baseline"],
    );
    assert_eq!(status, 0);
    copy_sources(&fixture.join("insert-above"), insert_repo.path());

    let partial_fixture = fixture.join("partial-parse");
    let partial_repo =
        super::super::cli_snapshot_coverage_patch::committed_base(&partial_fixture.join("base"));
    for file in [
        "src/good.ts",
        "src/broken.ts",
        "src/broken.rs",
        "coverage.lcov",
    ] {
        fs::copy(
            partial_fixture.join("initial").join(file),
            partial_repo.path().join(file),
        )
        .unwrap();
    }
    let partial_cfg = partial_repo.path().join("advisory.yml");
    let (status, _) = check(
        partial_repo.path(),
        &[
            "--config",
            partial_cfg.to_str().unwrap(),
            "--write-baseline",
        ],
    );
    assert_eq!(status, 0);
    for file in ["src/broken.ts", "src/broken.rs"] {
        fs::copy(
            partial_fixture.join("broken").join(file),
            partial_repo.path().join(file),
        )
        .unwrap();
    }

    let cases = [
        ("swap", swap_repo.path().to_path_buf(), swap_cfg),
        ("insert_above", insert_repo.path().to_path_buf(), insert_cfg),
        (
            "partial_parse",
            partial_repo.path().to_path_buf(),
            partial_cfg,
        ),
    ];
    super::super::check_json_snapshot::assert_saved_fixture_report(
        "coverage_patch_advisory_declarations",
        &cases,
        &[],
        &[],
    );
}

#[path = "coverage_siblings.rs"]
mod siblings;
