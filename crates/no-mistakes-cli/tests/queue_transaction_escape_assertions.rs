pub(super) fn assert_handle_escapes(findings: &[serde_json::Value]) {
    for (file, lines) in [
        ("src/local-helper-members.ts", &[30, 31, 33][..]),
        ("src/publisher-escape-argument.ts", &[21, 22, 23]),
        ("src/publisher-escape-callback.ts", &[15]),
        ("src/publisher-escape-data-assign.ts", &[]),
        ("src/publisher-escape-generator.ts", &[13]),
        ("src/publisher-escape-mutable-alias.ts", &[18]),
        ("src/publisher-escape-return.ts", &[8, 13, 22]),
        ("src/publisher-escape-storage.ts", &[10, 18, 24]),
    ] {
        assert_escape_rows(findings, file, lines);
    }
}

fn assert_escape_rows(findings: &[serde_json::Value], file: &str, expected: &[u64]) {
    let mut lines: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] == file)
        .map(|finding| {
            assert_eq!(finding["target"], "unanalyzable");
            finding["line"].as_u64().unwrap()
        })
        .collect();
    lines.sort_unstable();
    lines.dedup();
    assert_eq!(lines, expected, "{file}");
}

#[test]
fn queue_transaction_dynamic_member_callbacks_are_unanalyzable() {
    use super::{assert_saved_fixture_report, rules_path, RULE};

    let root = rules_path(RULE, "fixture", "dynamic-members");
    let reports = assert_saved_fixture_report(
        "queue_no_enqueue_in_transaction_dynamic_members",
        &[(
            "dynamic_members",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let findings = reports["dynamic_members"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_escape_rows(
        findings,
        "src/index.ts",
        &[8, 9, 11, 12, 13, 14, 25, 36, 60, 70, 71, 72],
    );
    assert_escape_rows(findings, "src/builtin-helpers.ts", &[9, 18, 19, 20]);
    assert_escape_rows(findings, "src/helper-paths.ts", &[12, 21, 22]);
    assert_escape_rows(findings, "src/unresolved-helpers.ts", &[10, 33, 35, 36]);
}

#[test]
fn queue_transaction_escape_refinements_json_matches_snapshot() {
    use super::{assert_saved_fixture_report, rules_path, RULE};

    let root = rules_path(RULE, "fixture", "escape-refinements");
    let reports = assert_saved_fixture_report(
        "queue_no_enqueue_in_transaction_escape_refinements",
        &[(
            "escape_refinements",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let report = &reports["escape_refinements"];
    assert_eq!(report["exitCode"], 1);
    let findings = report["report"]["rules"].as_array().unwrap();
    let mut definite_members: Vec<_> = findings
        .iter()
        .filter(|finding| {
            finding["file"] == "src/members-and-conditionals.ts"
                && finding["target"] == "@sample/jobs#enqueue"
        })
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    definite_members.sort_unstable();
    assert_eq!(definite_members, [204, 210, 212]);
    let same_line_count = findings
        .iter()
        .filter(|finding| {
            finding["file"] == "src/comparisons-and-assignments.ts" && finding["line"] == 38
        })
        .count();
    assert_eq!(same_line_count, 2);
}

#[test]
fn queue_transaction_local_star_exports_check_json_snapshot() {
    use super::{assert_saved_fixture_report, rules_path, RULE};

    let root = rules_path(RULE, "fixture", "local-stars");
    let reports = assert_saved_fixture_report(
        "queue_no_enqueue_in_transaction_local_stars",
        &[("stars", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = reports["stars"]["report"]["rules"].as_array().unwrap();
    assert_escape_rows(findings, "use.ts", &[]);
    assert_escape_rows(findings, "unknown.ts", &[7]);
    assert_escape_rows(findings, "forms.ts", &[23, 24, 25, 26]);
    assert_escape_rows(findings, "configured-conflict.ts", &[2]);
    assert_escape_rows(findings, "member.ts", &[2]);
}

#[test]
fn queue_transaction_local_star_identity_check_json_snapshot() {
    use super::{assert_saved_fixture_report, rules_path, RULE};

    let root = rules_path(RULE, "fixture", "star-identity");
    let alias = rules_path(RULE, "fixture", "star-local-alias");
    let facade = rules_path(RULE, "fixture", "star-facade");
    let reports = assert_saved_fixture_report(
        "queue_no_enqueue_in_transaction_star_identity",
        &[
            ("facade", facade.clone(), facade.join(".no-mistakes.yml")),
            ("begin", facade.clone(), facade.join("begin.yml")),
            ("missing", facade.clone(), facade.join("missing.yml")),
            ("local-alias", alias.clone(), alias.join(".no-mistakes.yml")),
            ("identity", root.clone(), root.join(".no-mistakes.yml")),
            ("unresolved", root.clone(), root.join("unresolved.yml")),
        ],
        &[],
        &[],
    );
    let findings = reports["identity"]["report"]["rules"].as_array().unwrap();
    assert_escape_rows(findings, "use.ts", &[7, 8, 9]);
    assert_escape_rows(findings, "wrapped.ts", &[]);

    for case in ["facade", "begin"] {
        let rows = reports[case]["report"]["rules"].as_array().unwrap();
        assert_escape_rows(rows, "use.ts", &[4]);
    }
    let missing = reports["missing"]["report"]["rules"].as_array().unwrap();
    assert_escape_rows(missing, "use.ts", &[4, 5]);

    let local = reports["local-alias"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_escape_rows(local, "use.ts", &[3]);

    let unresolved = reports["unresolved"]["report"]["rules"].as_array().unwrap();
    assert_escape_rows(unresolved, "use.ts", &[7, 8, 9, 10]);
    assert_escape_rows(unresolved, "wrapped.ts", &[2]);
}

#[test]
fn queue_transaction_escape_order_json_matches_snapshot() {
    use super::{assert_saved_fixture_report, rules_path, RULE};

    let early = rules_path(RULE, "fixture", "early-publish");
    let later = rules_path(RULE, "fixture", "later-callback");
    let order = rules_path(RULE, "fixture", "escape-order");
    let reports = assert_saved_fixture_report(
        "queue_transaction_escape_order",
        &[
            ("early", early.clone(), early.join(".no-mistakes.yml")),
            ("later", later.clone(), later.join(".no-mistakes.yml")),
            ("order", order.clone(), order.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["later"]["exitCode"], 1);
    assert_eq!(reports["later"]["report"]["rules"][0]["line"], 6);
    let findings = reports["order"]["report"]["rules"].as_array().unwrap();
    let lines: Vec<_> = findings
        .iter()
        .filter(|row| row["file"] == "src/captures.ts")
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [13, 23, 39, 49, 57, 72]);
    assert_eq!(reports["early"]["exitCode"], 1);
    assert_eq!(reports["early"]["report"]["rules"][0]["line"], 6);
    assert_eq!(reports["early"]["report"]["advisories"][0]["line"], 5);
}
