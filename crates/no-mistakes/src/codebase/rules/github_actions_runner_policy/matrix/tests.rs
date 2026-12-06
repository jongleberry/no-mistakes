use super::{resolve_runs_on, RunsOn};
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;
use serde_yaml::Value;
use std::collections::BTreeSet;

fn resolve_case(case: &str) -> RunsOn {
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix")
        .join("comparisons.yml");
    let source = std::fs::read_to_string(path).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = cases[case].as_mapping().unwrap();
    resolve_runs_on(job, &job["runs-on"])
}
#[test]
fn compared_yaml_merges_make_matrix_resolution_unanalyzable() {
    assert!(matches!(
        resolve_case("exclude-base-merge"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-small".to_owned()])
                && reason.contains("exclude") && reason.contains("YAML merge key")
    ));
    for case in ["include-nested-base-merge", "include-tagged-merge"] {
        assert!(
            matches!(resolve_case(case), RunsOn::Partial { labels, reason }
                if labels == BTreeSet::from(["fleet-small".to_owned()])
                    && reason.contains("include") && reason.contains("YAML merge key")),
            "{case}"
        );
    }
    assert!(matches!(
        resolve_case("exclude-compared-merge"),
        RunsOn::Unanalyzable(reason) if reason.contains("exclude") && reason.contains("YAML merge key")
    ));
}
#[test]
fn a_static_mismatch_overrides_an_unrelated_comparison_uncertainty() {
    for case in ["merge-mismatch", "dynamic-mismatch", "missing-exclude-key"] {
        assert!(
            matches!(resolve_case(case), RunsOn::Labels(labels)
                if labels == BTreeSet::from(["fleet-small".to_owned()])),
            "{case}"
        );
    }
    assert!(matches!(resolve_case("unrelated-include-array"), RunsOn::Array));
}

#[test]
fn static_matrix_comparisons_preserve_nested_shapes_and_original_rows() {
    for (case, expected) in [
        ("nested-missing-properties", vec!["fleet--fixed"]),
        ("nested-scalar-property-keys", vec!["fleet-bool-number"]),
        ("scalar-rendering-with-suffix", vec!["fleet-999999999999999", "fleet-999999999999998", "fleet-false"]),
        ("exclude-static-nested-match", vec!["fleet-small"]),
        ("exclude-static-nested-subset", vec!["fleet-small"]),
        ("exclude-static-nested-mismatch", vec!["fleet-large", "fleet-small"]),
        ("include-follows-original", vec!["fleet-small-later"]),
        ("include-nested-subset-preserves-original-axis", vec!["fleet-x64-ok"]),
        ("include-excluded-combination", vec!["fleet-large-extra", "fleet-small"]),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Labels(labels)
                if labels == expected.iter().map(|value| (*value).to_owned()).collect()),
            "{case}"
        );
    }
}

#[test]
fn malformed_matrix_axes_and_entries_preserve_the_reason() {
    for (case, fragment) in [
        ("missing-strategy", "`strategy.matrix` is missing or not a static mapping"),
        ("scalar-strategy", "`strategy.matrix` is missing or not a static mapping"),
        ("scalar-matrix", "`strategy.matrix` is missing or not a static mapping"),
        ("strategy-merge", "`strategy` uses a YAML merge key"),
        ("matrix-merge", "`strategy.matrix` uses a YAML merge key"),
        ("non-string-axis", "has a non-string key"),
        ("scalar-axis", "`strategy.matrix.runner` is not a static sequence"),
        ("dynamic-axis-name", "`strategy.matrix` uses a dynamic axis name"),
        ("scalar-include", "`strategy.matrix.include` is not a static sequence"),
        ("non-string-include-key", "`strategy.matrix.include` has a non-string key"),
        ("scalar-exclude-item", "contains a non-mapping entry"),
        ("scalar-exclude", "`strategy.matrix.exclude` is not a static sequence"),
        ("empty-axis", "produces no combinations"),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Unanalyzable(reason) if reason.contains(fragment)),
            "{case}"
        );
    }
}

#[test]
fn malformed_paths_and_unverified_scalar_values_are_not_runner_labels() {
    for (case, fragment) in [
        ("unclosed-template", "contains an unclosed"),
        ("missing-template-path", "cannot be resolved statically"),
        ("empty-template-property", "cannot be resolved statically"),
        ("unsupported-template-property", "cannot be resolved statically"),
        ("unsigned-overflow", "is not a static scalar"),
        ("nonfinite-number", "is not a static scalar"),
        ("uncertain-large-number", "is not a static scalar"),
        ("uncertain-small-fraction", "is not a static scalar"),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Unanalyzable(reason) if reason.contains(fragment)),
            "{case}"
        );
    }
}

#[test]
fn partial_matrix_resolution_keeps_known_labels_and_first_unresolved_reason() {
    assert!(matches!(
        resolve_case("partial-unresolved-after-label"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-large".to_owned(), "fleet-small".to_owned()])
                && reason.contains("not a static scalar")
    ));
    assert!(matches!(
        resolve_case("partial-all-unresolved"),
        RunsOn::Unanalyzable(reason) if reason.contains("not a static scalar")
    ));
}


#[test]
fn upstream_matrix_uncertainty_keeps_definite_policy_violations_under_advise() {
    use crate::codebase::rules::github_actions_runner_policy::diagnostics_with_files_and_sources;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix")
        .canonicalize()
        .unwrap();
    let files = [
        root.join(".github/workflows/uncertain-exclude.yml"),
        root.join(".github/workflows/uncertain-include.yml"),
    ];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options: { allowedLabels: [fleet-small], unanalyzable: advise }\n",
    ).unwrap();
    let diagnostics = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("fleet-large")));
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("fleet-medium")));
    assert_eq!(diagnostics.advisories.len(), 2, "{:?}", diagnostics.advisories);
    assert!(diagnostics.advisories.iter().any(|item| item.message.contains("`strategy.matrix.exclude`")));
    assert!(diagnostics.advisories.iter().any(|item| item.message.contains("`strategy.matrix.include`")));
}

#[test]
fn label_byte_budget_depends_on_payload_size_not_rows_or_nodes() {
    use crate::codebase::rules::github_actions_runner_policy::matrix_expand::expand_matrix;
    use serde_yaml::Mapping;

    let base = "runs-on: ${{ matrix.runner }}\nstrategy:\n  matrix:\n    size: [1, 2]\n    include: [{runner: placeholder}]\n";
    let base: Mapping = serde_yaml::from_str(base).unwrap();
    for (bytes, fits) in [(32, true), (1024 * 1024 + 1, false)] {
        let mut job = base.clone();
        let include = &mut job["strategy"]["matrix"]["include"][0]["runner"];
        *include = Value::String("a".repeat(bytes));
        let value = &job["strategy"]["matrix"]["include"][0]["runner"];
        let expanded = expand_matrix(&job).unwrap();
        assert_eq!(expanded.rows.len(), 2);
        assert!(expanded.rows.iter().all(|row| std::ptr::eq(row["runner"], value)));
        match resolve_runs_on(&job, &job["runs-on"]) {
            RunsOn::Labels(labels) if fits => {
                assert_eq!(labels.len(), 1);
                assert_eq!(labels.first().unwrap().len(), bytes);
            }
            RunsOn::Unanalyzable(reason) if !fits => assert!(reason.contains("label byte budget")),
            _ => panic!("unexpected resolution for {bytes} bytes"),
        }
    }
}

#[test]
fn uncertain_matches_preserve_only_definite_include_runner_results() {
    for (case, expected, entry) in [
        ("definitely-standalone-include", &["fleet-extra", "fleet-small"][..], "exclude"),
        ("possibly-matching-include", &["fleet-large-maybe", "fleet-small"][..], "exclude"),
        ("certain-include-overwrites-uncertainty", &["fleet-final"][..], "include"),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Partial { labels, reason }
                if labels == expected.iter().map(|value| (*value).to_owned()).collect()
                    && reason.contains(entry)),
            "{case}"
        );
    }
}

#[test]
fn nested_expression_keys_do_not_render_as_missing_runner_properties() {
    for case in [
        "nested-dynamic-runner-key",
        "nested-dynamic-key-before-literal",
        "nested-dynamic-key-after-literal",
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Unanalyzable(reason)
                if reason.contains("matrix.target.runner")),
            "{case}"
        );
    }
    assert!(matches!(
        resolve_case("nested-mixed-runner-keys"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet".to_owned()])
                && reason.contains("matrix.target.runner")
    ));
}

#[test]
fn nested_projection_preserves_known_results_after_uncertain_overlays() {
    assert!(matches!(
        resolve_case("nested-include-equivalent-scalars"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-7".to_owned()]) && reason.contains("include")
    ));
    assert!(matches!(
        resolve_case("nested-include-unchanged-label"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-large".to_owned()]) && reason.contains("include")
    ));
    assert!(matches!(resolve_case("nested-include-unchanged-array"), RunsOn::Array));
    assert!(matches!(
        resolve_case("nested-include-changed-label"),
        RunsOn::Labels(labels) if labels == BTreeSet::from(["fleet-large".to_owned(), "fleet-small".to_owned()])
    ));
    for case in ["nested-exclude-dynamic-original", "nested-exclude-dynamic-candidate"] {
        assert!(matches!(
            resolve_case(case),
            RunsOn::Labels(labels) if labels == BTreeSet::from(["fleet-large".to_owned()])
        ), "{case}");
    }
}

#[test]
fn exclusion_of_every_static_combination_yields_no_labels() {
    for case in ["fully-excluded", "fully-excluded-label-mapping"] {
        assert!(matches!(resolve_case(case), RunsOn::Labels(labels) if labels.is_empty()), "{case}");
    }
    assert!(matches!(
        resolve_case("fully-excluded-restored"),
        RunsOn::Labels(labels) if labels == BTreeSet::from(["fleet-small".to_owned()])
    ));
}

#[test]
fn final_include_with_complete_projection_is_definite_in_either_outcome() {
    for (case, label) in [
        ("possible-original-final-include", "fleet-large"),
        ("possible-original-later-unrelated-include", "fleet-large"),
        ("possible-original-earlier-include", "fleet-final"),
    ] {
        assert!(matches!(
            resolve_case(case),
            RunsOn::Partial { labels, reason }
                if labels == BTreeSet::from([label.to_owned()]) && reason.contains("exclude")
        ), "{case}");
    }
    assert!(matches!(resolve_case("possible-original-final-array"), RunsOn::Array));
    assert!(matches!(
        resolve_case("uncertain-final-include-without-exclusion"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-large".to_owned()]) && reason.contains("include")
    ));
    assert!(matches!(
        resolve_case("possible-original-incomplete-projection"),
        RunsOn::Unanalyzable(reason) if reason.contains("exclude")
    ));
}

#[test]
fn a_comparison_limit_preserves_definite_runners_from_unchanged_base_rows() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/comparisons.yml")).unwrap();
    let mut cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = &mut cases["comparison-budget-fallback"];
    let payload = Value::String("a".repeat(64 * 1024));
    job["strategy"]["matrix"]["gate"][0] = payload.clone();
    job["strategy"]["matrix"]["include"][0]["gate"] = payload;
    assert!(matches!(
        resolve_runs_on(job.as_mapping().unwrap(), &job["runs-on"]),
        RunsOn::Array
    ));
    let mixed_template = Value::from("fleet-${{ matrix.runner }}");
    assert!(matches!(
        resolve_runs_on(job.as_mapping().unwrap(), &mixed_template),
        RunsOn::Unanalyzable(reason) if reason.contains("comparison work limit")
    ));
    job["strategy"]["matrix"]["runner"][0] = Value::from("fleet-denied");
    assert!(matches!(
        resolve_runs_on(job.as_mapping().unwrap(), &job["runs-on"]),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-denied".to_owned()])
                && reason.contains("comparison work limit")
    ));
    job["strategy"]["matrix"]["include"][0]["runner"] = Value::from("fleet-allowed");
    assert!(matches!(
        resolve_runs_on(job.as_mapping().unwrap(), &job["runs-on"]),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-denied".to_owned()])
                && reason.contains("comparison work limit")
    ));
}

#[test]
fn a_later_invalid_include_cannot_hide_an_appended_array_runner() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/comparisons.yml")).unwrap();
    let mut cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = &mut cases["appended-array-before-later-include"];
    job["strategy"]["matrix"]["include"][1] = Value::from("invalid");
    assert!(matches!(
        resolve_runs_on(job.as_mapping().unwrap(), &job["runs-on"]),
        RunsOn::Array
    ));
}

#[test]
fn runner_policy_keeps_definite_labels_when_matrix_analysis_is_incomplete() {
    use crate::codebase::rules::github_actions_runner_policy::diagnostics_with_files_and_sources;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix-membership-review")
        .canonicalize()
        .unwrap();
    let exclusion_cases = ["exclude-limit.yml", "exclude-limit-static.yml"];
    let files = [exclusion_cases[0], exclusion_cases[1], "dynamic-membership.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      allowedLabels: [fleet-allowed]
      requiredJobs:
        dynamic-membership.yml:dynamic: fleet-allowed
      exactLabelJobs:
        fleet-dynamic: []
      restrictedLabels:
        fleet-dynamic: {{ disallowServices: true }}
"#)).unwrap();
        let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert_eq!(report.findings.len(), 8, "{mode}: {:?}", report.findings);
        for file in exclusion_cases {
            assert!(report.findings.iter().any(|item| {
                item.file.rsplit('/').next() == Some(file)
                    && item.message.contains("disallowed runner label `fleet-denied`")
            }), "{mode}: {file}");
        }
        assert!(report.findings.iter().any(|item| {
            item.target.as_deref() == Some("verify-object")
                && item.message.contains("disallowed runner label `fleet-denied`")
        }), "{mode}: {:?}", report.findings);
        assert!(report.findings.iter().any(|item| {
            item.target.as_deref() == Some("verify-incompatible-suffix")
                && item.message.contains("disallowed runner label `fleet-denied`")
        }), "{mode}: {:?}", report.findings);
        assert!(report.findings.iter().any(|item| item.message.contains("disallowed runner label `fleet-dynamic`")));
        assert!(report.findings.iter().any(|item| item.message.contains("must not declare `services`")));
        assert_eq!(report.advisories.len(), 5 * usize::from(mode == "advise"));
        if mode == "advise" {
            assert!(report.advisories.iter().any(|item| item.message.contains("static comparison work limit")));
            assert!(report.advisories.iter().any(|item| item.message.contains("missing or not a static mapping")));
        }
    }
}

#[test]
fn dynamic_include_keeps_runners_anchored_in_original_axes() {
    use crate::codebase::rules::github_actions_runner_policy::diagnostics_with_files_and_sources;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix-membership-review")
        .canonicalize()
        .unwrap();
    let files = [root.join(".github/workflows/dynamic-include.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [fleet-allowed]
").unwrap();
    let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert!(report.findings[0].message.contains("disallowed runner label `fleet-denied`"));
    assert_eq!(report.advisories.len(), 2);
    assert!(report.advisories.iter().all(|item| item.message.contains("include")));
}

#[test]
fn unknown_literal_membership_checks_wrong_assignments_without_counting_jobs() {
    use crate::codebase::rules::github_actions_runner_policy::diagnostics_with_files_and_sources;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix-membership-review")
        .canonicalize()
        .unwrap();
    let files = [root.join(".github/workflows/dynamic-assignment.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      requiredJobs:
        dynamic-assignment.yml:dynamic: fleet-allowed
        dynamic-assignment.yml:expected: fleet-dynamic
      exactLabelJobs:
        Fleet-Dynamic: [dynamic-assignment.yml:expected, dynamic-assignment.yml:mismatch]
")).unwrap();
        let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert_eq!(report.findings.len(), 3, "{mode}: {:?}", report.findings);
        assert!(report.findings.iter().any(|item| item.message.contains("must run on `fleet-allowed`")));
        assert!(report.findings.iter().any(|item| item.message.contains("restricted by exactLabelJobs")));
        assert!(report.findings.iter().any(|item| item.message.contains("exactLabelJobs expects `dynamic-assignment.yml:mismatch` to run on `Fleet-Dynamic`")));
        assert_eq!(report.advisories.len(), 3 * usize::from(mode == "advise"));
    }
}

#[test]
fn dynamic_matrix_entry_keys_leave_runner_labels_unresolved() {
    use crate::codebase::rules::github_actions_runner_policy::diagnostics_with_files_and_sources;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let files = [root.join(".github/workflows/dynamic-entry-keys.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [fleet-allowed]
").unwrap();
    let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(report.findings.is_empty());
    assert_eq!(report.advisories.len(), 2);
    for entry in ["include", "exclude"] {
        let expected = format!("`strategy.matrix.{entry}` uses a dynamic key");
        assert!(report.advisories.iter().any(|item| item.message.contains(&expected)));
    }
}
