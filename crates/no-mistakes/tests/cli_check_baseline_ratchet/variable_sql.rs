use super::{check, fixture};
use serde_json::Value;
use std::{fs, path::Path};

/// Copies `case`, with a baseline of the saved `initial` sources.
fn with_baseline(case: &str, effort: &str, refreshed: bool) -> tempfile::TempDir {
    with_baseline_of("initial", case, effort, refreshed)
}

fn with_baseline_of(from: &str, case: &str, effort: &str, refreshed: bool) -> tempfile::TempDir {
    let initial = crate::saved_fixture::materialize_path(&fixture("variable-sql").join(from));
    let config = format!("{effort}.yml");
    if refreshed {
        let (status, report) = check(initial.path(), &["--config", &config, "--write-baseline"]);
        assert_eq!(status, 0, "{report}");
    }
    let root = crate::saved_fixture::materialize_path(&fixture("variable-sql").join(case));
    let name = format!("baseline-{effort}.json");
    fs::copy(initial.path().join(&name), root.path().join(&name)).unwrap();
    root
}

/// The exported functions of `queries.ts` whose query is not in the baseline.
fn new_queries(root: &Path, effort: &str) -> Vec<String> {
    let (status, report) = check(root, &["--config", &format!("{effort}.yml")]);
    let source = fs::read_to_string(root.join("src/queries.ts")).unwrap();
    let new: Vec<_> = report["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| owner(&source, entry))
        .collect();
    assert_eq!(status, i32::from(!new.is_empty()), "{report}");
    // An unmatched `unproven-query` row stays, because its file still has an unread query.
    let counts = &report["baselineRatchet"]["counts"]["unanalyzable"];
    assert_eq!(counts["stale"], counts["new"], "{report}");
    new
}

fn owner(source: &str, entry: &Value) -> String {
    let line = usize::try_from(entry["line"].as_u64().unwrap()).unwrap();
    let declaration = source
        .lines()
        .take(line)
        .filter_map(|text| text.split_once("function "))
        .last()
        .unwrap();
    declaration.1.split('(').next().unwrap().to_owned()
}

const NOTICED: [&str; 15] = [
    "inlineText",
    "constText",
    "constTemplate",
    "constHole",
    "moduleConst",
    "letText",
    "assignedLater",
    "appended",
    "conditional",
    "alias",
    "builderCall",
    "awaited",
    "cast",
    "objectText",
    "objectVariable",
];

#[test]
fn changed_sql_behind_a_variable_is_not_covered_by_the_old_row() {
    for effort in ["max", "low"] {
        let root = with_baseline("changed", effort, true);
        assert_eq!(new_queries(root.path(), effort), NOTICED, "{effort}");
    }
}

/// Low effort follows constants. The old row must also hold what lies behind the last of them.
#[test]
fn changed_sql_behind_a_constant_alias_is_not_covered_by_the_old_row() {
    let root = with_baseline_of("let-alias", "let-alias-replaced", "low", true);
    let noticed = [
        "letText",
        "assignedLater",
        "appended",
        "conditional",
        "objectVariable",
        "parameterAlias",
        "importAlias",
        "memberChoice",
    ];
    assert_eq!(new_queries(root.path(), "low"), noticed);
    let root = with_baseline_of("let-alias", "let-alias", "low", true);
    assert!(new_queries(root.path(), "low").is_empty());
}

/// The saved baselines were written by 0.116.0.
#[test]
fn a_baseline_from_an_older_version_still_covers_a_constant_alias() {
    for effort in ["max", "low"] {
        let root = with_baseline_of("let-alias", "let-alias", effort, false);
        assert!(new_queries(root.path(), effort).is_empty(), "{effort}");
    }
}

#[test]
fn reformatted_sql_behind_a_variable_stays_covered() {
    for effort in ["max", "low"] {
        for case in ["initial", "formatted"] {
            let root = with_baseline(case, effort, true);
            assert!(
                new_queries(root.path(), effort).is_empty(),
                "{effort} {case}"
            );
        }
    }
}

/// Both calls read `query(sql)`, but the old row was for SQL that a caller supplied.
#[test]
fn the_row_of_a_parameter_does_not_cover_a_new_local_statement() {
    for effort in ["max", "low"] {
        let root = with_baseline_of("parameter", "parameter-replaced", effort, true);
        assert_eq!(
            new_queries(root.path(), effort),
            ["parameter", "parameterObject", "importedText"],
            "{effort}"
        );
        let root = with_baseline_of("parameter", "parameter", effort, true);
        assert!(new_queries(root.path(), effort).is_empty(), "{effort}");
    }
}

/// The saved baselines were written by 0.117.0. They keep passing until a refresh.
#[test]
fn a_baseline_from_an_older_version_still_covers_variable_sql() {
    for effort in ["max", "low"] {
        for case in ["initial", "formatted"] {
            let root = with_baseline(case, effort, false);
            assert!(
                new_queries(root.path(), effort).is_empty(),
                "{effort} {case}"
            );
        }
    }
}
