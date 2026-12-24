//! A Dart directive that leads nowhere gives no link. Every query names it, and a
//! test plan selects the tests behind it.
use crate::common::{fixture, run, stdout};
use serde_json::Value;

/// The packages where nothing proves that `core` is not used, and the file with
/// the directive.
const OPEN: [(&str, &str); 8] = [
    ("broken_export", "barrel"),
    ("lost_part", "lost_part"),
    ("missing_file", "missing_file"),
    ("no_name", "no_name"),
    ("no_pubspec", "no_pubspec"),
    ("same_name", "same_name"),
    ("unlisted", "unlisted"),
    ("unreadable", "unreadable"),
];
const STORE: &str = "core/lib/store.dart";

fn query(args: &[&str]) -> Value {
    let root = fixture("open-directives-dart");
    let mut full = args.to_vec();
    full.extend(["--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).expect("a JSON report")
}

fn strings(report: &Value, list: &str, key: &str) -> Vec<String> {
    let entries = report[list].as_array().expect("a list").iter();
    let mut values: Vec<_> = entries
        .map(|entry| entry[key].as_str().unwrap().replace('\\', "/"))
        .collect();
    values.sort();
    values
}

fn open_files() -> Vec<String> {
    OPEN.map(|(package, file)| format!("{package}/lib/{file}.dart"))
        .to_vec()
}

fn open_tests() -> Vec<String> {
    OPEN.map(|(package, _)| format!("{package}/test/{package}_test.dart"))
        .to_vec()
}

fn plan(args: &[&str]) -> Value {
    query(&[&["tests", "plan", "dart", "--format", "json"], args].concat())
}

#[test]
fn a_directive_that_leads_nowhere_gives_no_link_and_is_named() {
    let dependents = query(&["dependents", STORE, "--format", "json"]);
    let proven = [
        "core/test/store_test.dart",
        "direct/lib/direct.dart",
        "direct/test/direct_test.dart",
        "legacy/lib/legacy.dart",
        "nameless/lib/nameless.dart",
        "twin_a/lib/twin.dart",
        "twin_b/lib/twin.dart",
    ];
    assert_eq!(strings(&dependents, "files", "path"), proven);
    assert_eq!(strings(&dependents, "diagnostics", "file"), open_files());
    let kinds = strings(&dependents, "diagnostics", "kind");
    assert!(kinds.iter().all(|kind| kind == "unanalyzable-dart-source"));

    // Only the files that this one reaches, and a missing part too.
    let file = "generated/lib/generated.dart";
    let dependencies = query(&["dependencies", file, "--format", "json"]);
    assert_eq!(
        strings(&dependencies, "files", "path"),
        ["core/lib/clock.dart"]
    );
    assert_eq!(strings(&dependencies, "diagnostics", "file"), [file]);
    let file = "platform/lib/platform.dart";
    let dependencies = query(&["dependencies", file, "--format", "json"]);
    let both = ["platform/lib/io.dart", "platform/lib/stub.dart"];
    assert_eq!(strings(&dependencies, "files", "path"), both);
    assert!(strings(&dependencies, "diagnostics", "file").is_empty());
    let other = query(&[
        "dependents",
        STORE,
        "--relationship",
        "import",
        "--format",
        "json",
    ]);
    assert!(strings(&other, "diagnostics", "file").is_empty());
}

#[test]
fn the_traversal_warning_names_the_file_and_the_directive() {
    let root = fixture("open-directives-dart");
    let args = ["dependents", STORE, "--root", root.to_str().unwrap()];
    let errors = String::from_utf8_lossy(&run(&args).stderr).replace('\\', "/");
    let expected = "warning: missing_file/lib/missing_file.dart: line 1: `gone.dart` names a file that was not read";
    assert!(errors.contains(expected), "{errors}");
    assert!(
        errors.contains("Dart dependencies may be incomplete."),
        "{errors}"
    );
}

#[test]
fn name_queries_list_the_files_that_they_cannot_judge() {
    // `generated.dart` is not here: its missing part has no way to `core`.
    let expected: Vec<_> = OPEN
        .map(|(package, _)| format!("{package}/lib/{package}.dart"))
        .to_vec();
    for command in [
        vec!["dead-exports", STORE],
        vec!["call-sites", STORE, "Store"],
    ] {
        let report = query(&command);
        assert_eq!(report["partial"], true);
        assert_eq!(strings(&report, "incompleteFiles", "file"), expected);
    }
    // A missing part can use what its library imports.
    let clock = query(&["call-sites", "core/lib/clock.dart", "Clock"]);
    let generated = ["generated/lib/generated.dart"];
    assert_eq!(strings(&clock, "incompleteFiles", "file"), generated);
    // No file with such a directive uses this name.
    let io = query(&["call-sites", "platform/lib/io.dart", "Io"]);
    assert_eq!(io["partial"], false);
}

#[test]
fn a_plan_selects_the_tests_that_it_cannot_prove_unrelated() {
    let report = plan(&["--changed-file", STORE]);
    let mut expected = open_tests();
    expected.extend([
        "core/test/store_test.dart".into(),
        "direct/test/direct_test.dart".into(),
    ]);
    expected.sort();
    assert_eq!(strings(&report, "selected_tests", "test_file"), expected);
    assert_eq!(strings(&report, "warnings", "file"), open_files());
    assert_eq!(report["fallback_triggered"], true);
    let reason = &report["selected_tests"][0]["reasons"][0];
    assert_eq!(reason["changed_file"], STORE);
    let path = [
        STORE,
        "broken_export/lib/barrel.dart",
        "broken_export/test/broken_export_test.dart",
    ];
    assert_eq!(reason["path"], serde_json::json!(path));

    let limited = plan(&["--changed-file", STORE, "--limit-files", "3"]);
    assert_eq!(strings(&limited, "selected_tests", "test_file").len(), 3);
}

#[test]
fn a_plan_stays_narrow_when_no_directive_can_lead_to_the_change() {
    let report = plan(&["--changed-file", "README.md"]);
    assert!(strings(&report, "selected_tests", "test_file").is_empty());
    assert_eq!(report["fallback_triggered"], false);
}

#[test]
fn a_plan_selects_the_tests_of_a_library_whose_part_is_deleted() {
    let diff = fixture("open-directives-dart").join("../deleted-part.diff");
    let report = plan(&["--diff", diff.to_str().unwrap()]);
    let mut expected = open_tests();
    expected.push("generated/test/generated_test.dart".into());
    expected.sort();
    assert_eq!(strings(&report, "selected_tests", "test_file"), expected);
}

#[test]
fn an_impact_report_keeps_proven_tests_and_names_the_rest() {
    let report = query(&["tests", "impact", STORE]);
    let proven = ["core/test/store_test.dart", "direct/test/direct_test.dart"];
    assert_eq!(strings(&report, "selected_tests", "test_file"), proven);
    assert_eq!(strings(&report, "warnings", "file"), open_files());
}
