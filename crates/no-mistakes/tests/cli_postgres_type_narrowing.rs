use super::check_json_snapshot;

#[test]
fn narrowing_exits_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/narrowing-exits");
    check_json_snapshot::assert_saved_fixture(
        "narrowing_exits",
        &[("members", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn narrowing_runtime_union_check_json_snapshot() {
    let root = check_json_snapshot::rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "runtime-union",
    );
    check_json_snapshot::assert_saved_fixture(
        "narrowing_runtime_union",
        &[("guards", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn exported_paired_find_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/exported-paired-find");
    let demo = root.with_file_name("exported-paired-find-demo");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "exported_paired_find",
        &[
            ("demo", demo.clone(), demo.join(".no-mistakes.yml")),
            ("importers", root.clone(), root.join(".no-mistakes.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn imported_element_type_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/imported-element-type");
    let demo = root.with_file_name("imported-element-type-demo");
    check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "imported_element_type",
        &[
            ("demo", demo.clone(), demo.join(".no-mistakes.yml")),
            ("imports", root.clone(), root.join(".no-mistakes.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn imported_element_type_followups_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/imported-element-type-followups");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "imported_element_type_followups",
        &[
            ("unscoped", root.clone(), root.join("unscoped.yml")),
            (
                "unscoped_no_offset",
                root.clone(),
                root.join("unscoped-no-offset.yml"),
            ),
            (
                "scoped_no_offset",
                root.clone(),
                root.join("scoped-no-offset.yml"),
            ),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
    let scoped = &reports["scoped_no_offset"]["report"];
    let unscoped = &reports["unscoped_no_offset"]["report"];
    assert_eq!(scoped["rules"], unscoped["rules"]);
    assert_eq!(scoped["sqlVerdicts"], unscoped["sqlVerdicts"]);
}
