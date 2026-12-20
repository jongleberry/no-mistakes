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
    findings.sort_unstable_by_key(|(_, file, line)| (*file, *line));
    let mut expected = vec![
        ("postgres-no-offset", "src/python312.py", 5),
        ("postgres-no-offset", "src/python312.py", 6),
        ("postgres-explicit-columns", "src/queries.py", 7),
        ("postgres-bounded-statements", "src/queries.py", 8),
        ("postgres-no-offset", "src/queries.py", 9),
        (
            "postgres-no-transformed-uuid-predicates",
            "src/queries.py",
            13,
        ),
        ("postgres-no-offset", "src/queries.py", 22),
        ("postgres-no-offset", "src/queries.py", 30),
        ("postgres-no-offset", "src/queries.py", 32),
        ("postgres-no-offset", "src/queries.py", 33),
        ("postgres-no-offset", "src/queries.py", 42),
        ("postgres-no-offset", "src/queries.py", 43),
    ];
    expected.extend(
        (52..=58)
            .chain(61..=69)
            .chain([78, 89, 90, 100, 101, 104])
            .map(|line| ("postgres-no-offset", "src/queries.py", line)),
    );
    for (file, lines) in [
        ("src/expression_bindings.py", [4, 5].as_slice()),
        ("src/for_block.py", [5, 9, 17].as_slice()),
        ("src/if_block.py", [5, 9, 15].as_slice()),
        ("src/literal_bindings.py", [6, 9, 14].as_slice()),
        ("src/match_block.py", [7, 11].as_slice()),
        (
            "src/statement_headers.py",
            [5, 7, 15, 19, 27, 35, 43, 53, 61, 62, 73, 75, 76, 77, 80, 83].as_slice(),
        ),
        ("src/try_block.py", [5, 9, 13, 17, 26].as_slice()),
        ("src/while_block.py", [5, 9].as_slice()),
        ("src/with_block.py", [6, 13].as_slice()),
        ("src/write_contexts.py", [9, 15, 18].as_slice()),
    ] {
        expected.extend(lines.iter().map(|&line| ("postgres-no-offset", file, line)));
    }
    expected.sort_unstable_by_key(|(_, file, line)| (*file, *line));
    assert_eq!(findings, expected);
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 4);
    assert!(incomplete.iter().any(|entry| {
        entry["consumer"] == "postgres-no-offset" && entry["file"] == "src/invalid.py"
    }));
    let advice = report["advisories"].as_array().unwrap();
    assert_eq!(advice.len(), 2);
    for (file, line) in [("src/queries.py", 12), ("src/expression_bindings.py", 10)] {
        assert!(advice.iter().any(|entry| {
            entry["rule"] == "postgres-no-offset" && entry["file"] == file && entry["line"] == line
        }));
    }
}

#[test]
fn filesystem_rules_project_selected_psycopg_literals() {
    let root = rules_path("postgres-no-offset", "fixture", "python-psycopg");
    let findings = no_mistakes::codebase::rules::run_filesystem_rules_with_files(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        &[root.join("src/literal_bindings.py")],
    )
    .unwrap();
    let mut sites = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.file, "src/literal_bindings.py");
            (finding.line, finding.target.as_deref())
        })
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            (6, Some("offset")),
            (9, Some("offset#2")),
            (14, Some("offset#3"))
        ]
    );
}

#[test]
fn postgres_python_mutations_preserve_only_unchanged_executor_proof() {
    let root = rules_path("postgres-no-offset", "fixture", "python-psycopg-mutations");
    let report = assert_saved_fixture_report(
        "postgres_python_psycopg_mutations",
        &[("mutations", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let mut lines: Vec<_> = report["mutations"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [6, 9, 11, 13]);
}

#[test]
fn postgres_python_psycopg2_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "python-psycopg2");
    let report = assert_saved_fixture_report(
        "postgres_python_psycopg2",
        &[
            ("psycopg2", root.clone(), root.join(".no-mistakes.yml")),
            ("execute-only", root.clone(), root.join("execute-only.yml")),
            ("psycopg-only", root.clone(), root.join("psycopg-only.yml")),
        ],
        &[],
        &[],
    );
    let full = &report["psycopg2"]["report"];
    let mut findings: Vec<_> = full["rules"]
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
        .collect();
    findings.sort_unstable_by_key(|(rule, file, line)| (*file, *line, *rule));
    let mut expected = vec![
        ("postgres-explicit-columns", "src/queries.py", 7),
        ("postgres-bounded-statements", "src/queries.py", 8),
        ("postgres-no-offset", "src/queries.py", 9),
        (
            "postgres-no-transformed-uuid-predicates",
            "src/queries.py",
            11,
        ),
        ("postgres-no-offset", "src/queries.py", 13),
        ("postgres-no-offset", "src/queries.py", 14),
        ("postgres-no-offset", "src/queries.py", 15),
        ("postgres-no-offset", "src/queries.py", 16),
        ("postgres-no-offset", "src/queries.py", 29),
        ("postgres-no-offset", "src/queries.py", 31),
        ("postgres-no-offset", "src/queries.py", 38),
        ("postgres-no-offset", "src/queries.py", 39),
    ];
    expected.sort_unstable_by_key(|(rule, file, line)| (*file, *line, *rule));
    assert_eq!(findings, expected);
    let incomplete = full["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 4);
    assert!(incomplete.iter().any(|entry| {
        entry["consumer"] == "postgres-no-offset" && entry["file"] == "src/invalid.py"
    }));
    let mut advisory_lines: Vec<_> = full["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            assert_eq!(entry["rule"].as_str().unwrap(), "postgres-no-offset");
            assert_eq!(entry["file"].as_str().unwrap(), "src/queries.py");
            entry["line"].as_u64().unwrap()
        })
        .collect();
    advisory_lines.sort_unstable();
    assert_eq!(advisory_lines, [17, 18, 19, 20, 21]);

    let mut execute_only_lines: Vec<_> = report["execute-only"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            assert_eq!(finding["file"].as_str().unwrap(), "src/queries.py");
            finding["line"].as_u64().unwrap()
        })
        .collect();
    execute_only_lines.sort_unstable();
    assert_eq!(execute_only_lines, [9, 29, 31, 38, 39]);

    let psycopg_only: Vec<_> = report["psycopg-only"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(psycopg_only, [("src/controls.py", 51)]);
}
