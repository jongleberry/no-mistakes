use super::{check, fixture};
use serde_json::Value;
use std::{collections::BTreeSet, fs};

const BASELINE: &str = ".no-mistakes-baseline.json";

fn check_against_initial(case: &str) -> (i32, Value) {
    let initial = crate::saved_fixture::materialize_path(&fixture("whole-file/initial"));
    let (status, report) = check(initial.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let root = crate::saved_fixture::materialize_path(&fixture("whole-file").join(case));
    fs::copy(initial.path().join(BASELINE), root.path().join(BASELINE)).unwrap();
    check(root.path(), &[])
}

#[test]
fn an_edit_of_the_first_line_keeps_whole_file_findings_covered() {
    let (status, report) = check_against_initial("line-one");
    assert_eq!(status, 0, "{report}");
}

#[test]
fn a_whole_file_finding_about_another_subject_is_new() {
    let (status, report) = check_against_initial("other-subject");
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
