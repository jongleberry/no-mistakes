#[test]
fn postgres_fragment_inputs_check_json_snapshot() {
    use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let cases = ["fragment-inputs", "fragment-inputs-controls"].map(|label| {
        let root = rules_path("postgres-sql-verdicts", "fixture", label);
        let config = root.join(".no-mistakes.yml");
        (label, root, config)
    });
    let reports = assert_saved_fixture_report(
        "postgres_fragment_inputs",
        &cases,
        &[],
        &["--timeout", "0", "--lock-timeout", "0"],
    );
    let positive = &reports["fragment-inputs"]["report"];
    let controls = &reports["fragment-inputs-controls"]["report"];
    assert_eq!(positive["rules"][0]["rule"], "postgres-no-offset");
    assert_eq!(positive["rules"][0]["line"], 5);
    assert_eq!(positive["advisories"].as_array().unwrap().len(), 1);
    assert_eq!(
        positive["advisories"][0]["affectedRules"],
        serde_json::json!(["postgres-lock-reason", "postgres-no-offset"])
    );
    // An entire builder inside a branch runs all its adjacent appends.
    // The separately guarded append on line 19 still has an unknown outcome.
    assert_eq!(controls["rules"].as_array().unwrap().len(), 1);
    assert_eq!(controls["rules"][0]["rule"], "postgres-no-offset");
    assert_eq!(controls["rules"][0]["line"], 77);
    let gaps = controls["advisories"].as_array().unwrap();
    for (line, input) in [
        (20, "choice"),
        (43, "unavailable"),
        (44, "makeFilter"),
        (49, "makeFilter"),
        (69, "makeFilter"),
    ] {
        for rule in [
            "postgres-lock-reason",
            "postgres-no-duplicate-keyed-lookups",
        ] {
            assert!(
                gaps.iter().any(|row| {
                    let affects = row["affectedRules"].as_array().map_or_else(
                        || row["rule"] == rule,
                        |ids| ids.iter().any(|id| id == rule),
                    );
                    affects
                        && row["line"] == line
                        && row["message"]
                            .as_str()
                            .unwrap()
                            .contains(&format!("`{input}`. Replace it with a literal"))
                }),
                "{rule} missed {input} on line {line}"
            );
        }
    }
}

#[test]
fn postgres_builder_pieces_check_json_snapshot() {
    use super::super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let cases = ["builder-pieces", "builder-pieces-controls"].map(|label| {
        let root = rules_path("postgres-sql-verdicts", "fixture", label);
        let config = root.join(".no-mistakes.yml");
        (label, root, config)
    });
    let reports = assert_saved_fixture_report(
        "postgres_builder_pieces",
        &cases,
        &[],
        &["--timeout", "0", "--lock-timeout", "0"],
    );
    let positive = &reports["builder-pieces"]["report"];
    assert_eq!(positive["advisories"], serde_json::json!([]));
    let findings = positive["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 4);
    assert!(findings
        .iter()
        .all(|row| row["rule"] == "postgres-no-offset"));
    let controls = &reports["builder-pieces-controls"]["report"];
    assert_eq!(controls["rules"], serde_json::json!([]));
    let gaps = controls["advisories"].as_array().unwrap();
    for line in [
        9, 10, 11, 12, 13, 14, 15, 16, 19, 23, 27, 47, 50, 53, 61, 71, 78, 83, 86, 93, 102, 110,
    ] {
        let rows: Vec<_> = gaps.iter().filter(|row| row["line"] == line).collect();
        assert_eq!(rows.len(), 1, "expected one grouped advisory on {line}");
        assert_eq!(
            rows[0]["affectedRules"],
            serde_json::json!(["postgres-lock-reason", "postgres-no-offset"]),
            "expected both rules on {line}"
        );
    }
}
