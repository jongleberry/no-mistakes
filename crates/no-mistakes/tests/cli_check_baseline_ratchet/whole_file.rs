use super::{check, fixture};
use serde_json::Value;
use std::{collections::BTreeSet, fs};

const BASELINE: &str = ".no-mistakes-baseline.json";

fn check_against_initial(project: &str, case: &str) -> (i32, Value) {
    let project = fixture(project);
    let initial = crate::saved_fixture::materialize_path(&project.join("initial"));
    let (status, report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let root = crate::saved_fixture::materialize_path(&project.join(case));
    fs::copy(initial.path().join(BASELINE), root.path().join(BASELINE)).unwrap();
    check(root.path(), &[])
}

#[test]
fn an_edit_of_the_first_line_keeps_whole_file_findings_covered() {
    let (status, report) = check_against_initial("whole-file", "line-one");
    assert_eq!(status, 0, "{report}");
}

/// One finding for each rule about reachability, coverage or a missing link.
#[test]
fn an_edit_of_the_first_line_keeps_graph_findings_covered() {
    let (status, report) = check_against_initial("whole-file-graph", "line-one");
    assert_eq!(status, 0, "{report}");
    let advisories = report["advisories"].as_array().unwrap();
    let rules: BTreeSet<_> = advisories
        .iter()
        .map(|finding| finding["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules.len(), 10, "{rules:?}");
}

#[test]
fn a_whole_file_finding_about_another_subject_is_new() {
    let (status, report) = check_against_initial("whole-file", "other-subject");
    assert_eq!(status, 1, "{report}");
    let new = report["baselineRatchet"]["new"].as_array().unwrap();
    let kinds: BTreeSet<_> = new
        .iter()
        .map(|entry| entry["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        BTreeSet::from([
            "advisory:agents-md-max-size",
            "advisory:doc-consistency",
            "advisory:package-json-registry-only",
            "advisory:require-files-in-subdirs",
        ]),
        "{report}"
    );
}

/// The reported line reads the same before and after, so only the target tells them apart.
/// `admin` has no `workspaces` field, so its finding is on line 1.
#[test]
fn a_swapped_dependency_or_job_edge_is_new() {
    let (status, report) = check_against_initial("named-subjects", "other-subject");
    assert_eq!(status, 1, "{report}");
    for list in ["new", "stale"] {
        let kinds: Vec<_> = report["baselineRatchet"][list]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "advisory:forbidden-workspace-closure",
                "advisory:package-json-nested-workspace-coverage",
                "advisory:package-json-nested-workspace-coverage",
                "advisory:workflow-topology-policy",
            ],
            "{list}: {report}"
        );
    }
}

/// The saved baseline was written by 0.117.0, which stored these findings without a target.
#[test]
fn rows_without_a_subject_from_an_older_version_stay_valid() {
    let project = fixture("named-subjects");
    let root = crate::saved_fixture::materialize_path(&project.join("initial"));
    fs::copy(
        project.join("upgrade").join(BASELINE),
        root.path().join(BASELINE),
    )
    .unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 0, "{report}");
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 0, "{report}");
}

/// Findings that read the same stay one finding and one baseline row (option-level `message`).
/// Distinct rule-level findings keep their generated text after the shared prefix, so distinct
/// missing edges stay separate instead of hiding behind one baseline row.
#[test]
fn findings_with_the_same_message_stay_one_finding() {
    let root = fixture("named-subjects-message");
    let (status, report) = check(&root, &[]);
    assert_eq!(status, 1, "{report}");
    let advisories = report["advisories"].as_array().unwrap();
    let targets: Vec<_> = advisories
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    let edge = |from: &str| {
        let file = ".github/workflows/ci.yml";
        format!("required direct edge missing: {file}#{from} -> {file}#deploy")
    };
    assert_eq!(
        targets,
        [
            "^middleware[.]; middleware".to_string(),
            edge("build"),
            edge("lint"),
            edge("test"),
        ]
    );
    let prefix = "Ask the build team before you change the deploy job. ";
    for finding in &advisories[1..] {
        let message = finding["message"].as_str().unwrap();
        let target = finding["target"].as_str().unwrap();
        assert_eq!(message, format!("{prefix}{target}"));
    }
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:banned-renamed-files"]["baselined"],
        1
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:workflow-topology-policy"]["new"],
        2
    );
}

#[test]
fn a_whole_file_baseline_from_an_older_version_passes_and_can_be_refreshed() {
    let root = crate::saved_fixture::materialize_path(&fixture("whole-file/upgrade"));
    let saved = fs::read(root.path().join(BASELINE)).unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 0, "{report}");
    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_ne!(fs::read(root.path().join(BASELINE)).unwrap(), saved);
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 0, "{report}");
}
