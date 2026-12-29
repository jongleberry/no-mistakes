use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

use git2::{Repository, Signature};

#[test]
fn lcov_providers_preserve_independent_misses() {
    let saved = rules_path("coverage-patch", "fixture", "providers");
    let repo = super::super::saved_fixture::materialize_path(&saved);
    let root = repo.path();
    let git = Repository::init(root).unwrap();
    let tree = git
        .find_tree(git.treebuilder(None).unwrap().write().unwrap())
        .unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "empty", &tree, &[])
        .unwrap();
    let cases = [
        "missing",
        "missing-plain",
        "crap-missing",
        "crap-missing-plain",
        "empty",
        "empty-plain",
        "empty-glob",
        "empty-recursive",
        "empty-shaped",
        "empty-absolute",
        "absolute-evaluate",
        "absolute-records",
        "absolute-skipped",
        "empty-unmatched",
        "v8",
        "mixed",
        "providers",
        "patch-only",
        "unmapped",
        "conflict",
        "guards",
        "invalid",
        "unmatched",
        "crap-unmatched",
    ]
    .map(|case| (case, root.to_owned(), root.join(format!("{case}.yml"))));
    let results = assert_saved_fixture_report("lcov_providers", &cases, &[], &[]);
    assert_eq!(results["providers"]["exitCode"], 0);
    assert_eq!(results["providers"], results["v8"]);
    assert_eq!(results["patch-only"], results["v8"]);
    assert_eq!(misses(&results["unmapped"]), serde_json::json!([6, 12]));
    assert_eq!(
        misses(&results["mixed"]),
        serde_json::json!([1, 5, 6, 7, 11])
    );
    assert_eq!(
        misses(&results["guards"]),
        serde_json::json!([1, 2, 4, 5, 7, 9, 14, 16, 21])
    );
    // CRAP anchors the diagnostic to the options line, which differs by fixture.
    let message = &results["crap-missing"]["report"]["rules"][0]["message"];
    assert!(message.as_str().unwrap().contains("no usable LCOV"));
    assert_eq!(
        message,
        &results["crap-missing-plain"]["report"]["rules"][0]["message"]
    );
    for case in ["missing", "empty"] {
        assert_eq!(results[case], results[format!("{case}-plain")]);
    }
    assert_eq!(results["empty"]["exitCode"], 0);
    assert_eq!(results["absolute-evaluate"], results["patch-only"]);
    assert_eq!(results["absolute-records"], results["empty"]);
    assert_eq!(results["absolute-skipped"], results["empty"]);
    assert_eq!(results["empty-glob"], results["empty"]);
    for case in ["empty-recursive", "empty-shaped", "empty-absolute"] {
        assert_eq!(results[case], results["empty"]);
    }
    assert_ne!(results["empty-unmatched"]["exitCode"], 0);
    for case in ["conflict", "invalid", "unmatched", "crap-unmatched"] {
        assert_ne!(results[case]["exitCode"], 0);
    }
    for (from, to) in [
        ("card.ts", "src/card.ts"),
        ("vitest.info", "vitest.info"),
        ("bun.info", "bun.info"),
    ] {
        std::fs::copy(saved.join("miss").join(from), root.join(to)).unwrap();
    }
    let miss = assert_saved_fixture_report(
        "lcov_provider_miss",
        &[("miss", root.to_owned(), root.join("providers.yml"))],
        &[],
        &[],
    );
    assert_eq!(misses(&miss["miss"]), serde_json::json!([11]));
}

// Snapshot normalization sorts arrays by serialized value, including line numbers.
fn misses(case: &serde_json::Value) -> serde_json::Value {
    let mut lines = case["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["rule"] == "coverage-patch")
        .unwrap()["uncoveredLines"]
        .clone();
    lines
        .as_array_mut()
        .unwrap()
        .sort_by_key(serde_json::Value::as_u64);
    lines
}
