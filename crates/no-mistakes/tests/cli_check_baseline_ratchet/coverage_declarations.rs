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
