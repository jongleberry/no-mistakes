use no_mistakes_core::benchmark_support::{check_json, check_json_observed};
use std::path::PathBuf;

#[test]
fn legacy_bindings_share_arm_publications_without_changing_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-shared-record-dag/observer-batching");
    let plain = check_json(&root).unwrap();
    let (off, disabled) = check_json_observed(&root, false).unwrap();
    let (on, enabled) = check_json_observed(&root, true).unwrap();
    assert_eq!(plain, off);
    assert_eq!(plain, on);
    assert!(disabled.work.is_empty());
    let report: serde_json::Value = serde_json::from_str(&on).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["rules"][0]["rule"],
        "postgres-require-query-annotation"
    );
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/performance/annotation-shared-record-dag/observer-batching/root.mts"
    ));
    let unsafe_line = source
        .lines()
        .position(|line| line.ends_with("// unsafe-query"))
        .unwrap()
        + 1;
    assert_eq!(report["rules"][0]["line"], unsafe_line);
    let work = enabled.work;
    assert_eq!(
        work["postgres.annotation.prefix_unchanged_binding_skips"],
        64
    );
    assert!(work["postgres.annotation.prefix_compare"] > 0);
    assert_eq!(
        work["postgres.annotation.prefix_walks"],
        work["postgres.annotation.prefix_compare"]
    );
    assert_eq!(
        work["postgres.annotation.prefix_walks_completed"],
        work["postgres.annotation.prefix_walks"]
    );
    assert_eq!(work["postgres.annotation.prefix_compare_arm"], 2);
    assert_eq!(work["postgres.annotation.prefix_observer_batches"], 2);
}

#[test]
fn saved_fixture_has_opt_in_phase_timings_and_identical_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/annotation-timings");
    let (off, disabled) = check_json_observed(&root, false).unwrap();
    let (on, enabled) = check_json_observed(&root, true).unwrap();
    assert_eq!(off, on);
    let report: serde_json::Value = serde_json::from_str(&on).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["rules"][0]["rule"],
        "postgres-require-query-annotation"
    );
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/performance/annotation-timings/root.mts"
    ));
    let unsafe_line = source
        .lines()
        .position(|line| line.ends_with("// unsafe-query"))
        .unwrap()
        + 1;
    assert_eq!(report["rules"][0]["line"], unsafe_line);
    let docs = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/diagnostics.md"
    ));
    let (_, phase_docs) = docs
        .split_once("<!-- postgres-annotation-phase-timings:start -->")
        .expect("annotation timing docs start marker");
    let (phase_docs, _) = phase_docs
        .split_once("<!-- postgres-annotation-phase-timings:end -->")
        .expect("annotation timing docs end marker");
    let labels = phase_docs
        .lines()
        .filter(|line| line.starts_with("- "))
        .map(|line| {
            line.strip_prefix("- `")
                .expect("annotation timing bullet must start with a label")
                .split_once('`')
                .expect("annotation timing label must close its backtick")
                .0
        })
        .collect::<Vec<_>>();
    assert!(
        !labels.is_empty(),
        "annotation timing docs must list labels"
    );
    assert_eq!(
        labels
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        labels.len(),
        "annotation timing docs must not repeat labels"
    );
    for label in labels {
        assert!(
            !disabled.timings.iter().any(|timing| timing.label == label),
            "{label}"
        );
        let timing = enabled
            .timings
            .iter()
            .find(|timing| timing.label == label)
            .unwrap_or_else(|| panic!("missing timing: {label}"));
        assert_eq!(
            timing.kind,
            no_mistakes_core::diagnostics::TimingKind::Parallel,
            "{label}"
        );
    }
    assert!(enabled
        .timings
        .iter()
        .all(|timing| !timing.label.contains("root.mts")));
}

#[test]
fn dense_branch_fixture_keeps_query_findings_and_tracks_copied_slots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/postgres-branch-copies")
        .canonicalize()
        .expect("saved branch fixture should exist");
    let (output, diagnostics) = check_json_observed(&root, true).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    let entry = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/performance/postgres-branch-copies/src/entry-00.mts"
    ));
    let unsafe_line = entry
        .lines()
        .position(|line| line.ends_with("// unsafe-query"))
        .unwrap() as u64
        + 1;
    assert_eq!(report["warnings"], serde_json::json!([]));
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 12);
    assert!(findings.iter().all(|finding| {
        finding["rule"] == "postgres-require-query-annotation"
            && finding["line"].as_u64() == Some(unsafe_line)
            && finding["message"].as_str().is_some_and(|message| {
                message.ends_with("query execution must start with a /* name */ annotation")
            })
    }));
    assert_eq!(diagnostics.work["parse.files"], 14);
    assert_eq!(diagnostics.work["postgres.annotation.roots"], 12);
    assert_eq!(
        diagnostics.work["postgres.annotation.incoming_dense_slots_copied"],
        24,
        "twelve executor roots share unchanged dense slots and copy two differing incoming candidates each"
    );
}
