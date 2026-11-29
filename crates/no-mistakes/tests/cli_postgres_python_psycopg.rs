use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_python_psycopg_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "python-psycopg");
    let report = assert_saved_fixture_report(
        "postgres_python_psycopg",
        &[("psycopg", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["psycopg"]["report"];
    let mut findings = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    findings.sort_unstable_by_key(|(_, _, line)| *line);
    assert_eq!(
        findings,
        [
            ("postgres-explicit-columns", "src/queries.py", 7),
            ("postgres-bounded-statements", "src/queries.py", 8),
            ("postgres-no-offset", "src/queries.py", 9),
            (
                "postgres-no-transformed-uuid-predicates",
                "src/queries.py",
                13
            ),
            ("postgres-no-offset", "src/queries.py", 22),
        ]
    );
    let advice = report["advisories"].as_array().unwrap();
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0]["rule"], "postgres-no-offset");
    assert_eq!(advice[0]["line"], 12);
}
