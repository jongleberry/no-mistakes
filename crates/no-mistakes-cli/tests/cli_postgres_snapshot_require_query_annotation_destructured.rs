use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "postgres-require-query-annotation";

#[test]
fn file_backed_sql_checks_query_annotations_at_low_effort() {
    let root = rules_path(RULE, "fixture", "file-backed");
    let cases = [("file-backed", root, Default::default())];
    let document = assert_saved_fixture_report("postgres_annotation_file_backed", &cases, &[], &[]);
    let findings = document["file-backed"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0]["sourceLine"]
        .as_str()
        .unwrap()
        .contains("unnamed"));
    assert!(findings[0]["message"]
        .as_str()
        .unwrap()
        .contains("must start with a /* name */"));
}

#[test]
fn postgres_destructured_option_member_check_json_snapshot() {
    let cases = [(
        "destructured-option-member",
        rules_path(RULE, "fixture", "destructured-option-member"),
        rules_path(RULE, "configs", "destructured-option-member.yml"),
    )];
    let document =
        assert_saved_fixture_report("postgres_destructured_option_member", &cases, &[], &[]);
    let reported: Vec<_> = document["destructured-option-member"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            let message = finding["message"].as_str().unwrap();
            assert!(
                message.contains("must start with a /* name */"),
                "{message}"
            );
            finding["sourceLine"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        reported,
        [
            "const { rows = [] } = await run(sql`SELECT 5`)",
            "const { rows } = await run(sql`SELECT 2`)",
            "const [first] = await run('SELECT 3')",
            "const result = await run(sql`SELECT 4`)",
            "const { rows } = await run(sql`${x} SELECT 1`)",
        ]
    );
}

#[test]
fn postgres_destructured_call_parity_check_json_snapshot() {
    let cases = [(
        "destructured-call-parity",
        rules_path(RULE, "fixture", "destructured-call-parity"),
        rules_path(RULE, "configs", "destructured-call-parity.yml"),
    )];
    let document =
        assert_saved_fixture_report("postgres_destructured_call_parity", &cases, &[], &[]);
    let lines: Vec<_> = document["destructured-call-parity"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [27, 32, 75, 80]);
}

#[test]
fn postgres_named_member_tags_snapshot() {
    let cases = ["check", "root"].map(|name| {
        let root = rules_path(RULE, "member-tags", "");
        (name, root.clone(), root.join(format!("{name}.yml")))
    });
    super::check_json_snapshot::assert_saved_fixture("postgres_named_member_tags", &cases);
}

#[test]
fn postgres_computed_string_write_snapshot() {
    let root = rules_path(RULE, "computed-string-write", "");
    let cases = [("computed", root.clone(), root.join("check.yml"))];
    super::check_json_snapshot::assert_saved_fixture("postgres_computed_string_write", &cases);
}
