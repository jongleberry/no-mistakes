// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_sql_fragment_escape_import_resolution_snapshot() {
    let root = rules_path(
        "postgres-sql-fragment-escape",
        "fixtures",
        "import-resolution",
    );
    let reports = assert_saved_fixture_report(
        "postgres_sql_fragment_escape_import_resolution",
        &[("imports", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["imports"]["report"];
    let findings = report["rules"].as_array().expect("findings");
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(
        findings
            .iter()
            .filter(|finding| finding["file"] == "confirmed.ts")
            .count()
            == 2
    );
    assert!(findings.iter().any(|finding| {
        finding["file"] == "require-consumer.cjs"
            && finding["import"] == "packages/fragments/src/columns.cts"
            && finding["target"] == "requireColumns"
            && finding["line"] == 4
            && finding["sourceLine"] == "requireColumns.append(suffix);"
    }));
    let gaps = report["incomplete"].as_array().expect("incomplete");
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert_eq!(gaps[0]["file"], "relevant.ts");
    assert!(gaps[0]["message"]
        .as_str()
        .unwrap()
        .contains("`./missing-columns`"));
}
