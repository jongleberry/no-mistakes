use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn python_imported_cursor_profiles() {
    let root = rules_path("postgres-no-offset", "fixture", "python-imports");
    let report = assert_saved_fixture_report(
        "python_imported_cursors",
        &[("imports", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = report["imports"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 12, "{rows:?}");
    assert!(rows.iter().all(|row| row["file"] != "app/other.py"));
}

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
        ("src/expression_bindings.py", [4, 5, 10].as_slice()),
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
    assert_eq!(advice.len(), 1);
    assert_eq!(advice[0]["rule"], "postgres-no-offset");
    assert_eq!(advice[0]["file"], "src/queries.py");
    assert_eq!(advice[0]["line"], 12);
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
        ("postgres-no-offset", "src/queries.py", 18),
        ("postgres-bounded-statements", "src/queries.py", 19),
        ("postgres-no-offset", "src/queries.py", 19),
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
    assert_eq!(advisory_lines, [17, 20, 21]);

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
    assert_eq!(execute_only_lines, [9, 18, 29, 31, 38, 39]);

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

const BIND_RULES: [&str; 4] = [
    "postgres-bounded-statements",
    "postgres-explicit-columns",
    "postgres-no-offset",
    "postgres-no-transformed-uuid-predicates",
];

/// Snapshot a bind-argument fixture and require exactly these findings, all in
/// `src/reported.py`: its clean twin stays silent.
fn assert_bind_findings(
    snapshot: &str,
    fixture: &str,
    expected: &[(u64, &str)],
    unreadable: impl IntoIterator<Item = u64>,
) {
    let root = rules_path("postgres-no-offset", "fixture", fixture);
    let report = assert_saved_fixture_report(
        snapshot,
        &[("binds", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let mut findings: Vec<_> = report["binds"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|finding| {
            assert_eq!(finding["file"], "src/reported.py");
            let ids = finding["affectedRules"]
                .as_array()
                .map_or_else(|| std::slice::from_ref(&finding["rule"]), Vec::as_slice);
            ids.iter()
                .map(move |id| (finding["line"].as_u64().unwrap(), id.as_str().unwrap()))
        })
        .collect();
    findings.sort_unstable();
    let mut expected = expected.to_vec();
    expected.extend(
        unreadable
            .into_iter()
            .flat_map(|line| BIND_RULES.map(|rule| (line, rule))),
    );
    expected.sort_unstable();
    assert_eq!(findings, expected);
}

#[test]
fn postgres_python_psycopg_binds_check_json_snapshot() {
    let mut expected = vec![
        (7, "postgres-explicit-columns"),
        (8, "postgres-bounded-statements"),
        (9, "postgres-no-transformed-uuid-predicates"),
    ];
    // `IN $1` does not parse, so no rule may pass its `OFFSET`.
    expected.extend(BIND_RULES.map(|rule| (70, rule)));
    expected.extend([5, 6, 23, 30, 35, 43].map(|line| (line, "postgres-no-offset")));
    assert_bind_findings(
        "postgres_python_psycopg_binds",
        "python-psycopg-binds",
        &expected,
        52..=62,
    );
}

#[test]
fn postgres_python_psycopg2_binds_check_json_snapshot() {
    let mut expected = vec![
        (7, "postgres-explicit-columns"),
        (8, "postgres-bounded-statements"),
        (9, "postgres-no-transformed-uuid-predicates"),
        (11, "postgres-bounded-statements"),
    ];
    expected.extend([5, 6, 10, 12, 26, 33, 38, 46].map(|line| (line, "postgres-no-offset")));
    assert_bind_findings(
        "postgres_python_psycopg2_binds",
        "python-psycopg2-binds",
        &expected,
        (55..=66).chain(68..=71),
    );
}

/// Lookups by key with bind arguments are silent, and the OFFSET beside them is named.
#[test]
fn postgres_python_psycopg_binds_lookup_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-offset",
        "fixture",
        "python-psycopg-binds-lookup",
    );
    let report = assert_saved_fixture_report(
        "postgres_python_psycopg_binds_lookup",
        &[("lookup", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["lookup"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["line"], 7);
    assert_eq!(findings[0]["target"], "offset");
}

#[test]
fn python_sql_files_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "python-files");
    let cases = [
        ("default", ".no-mistakes.yml"),
        ("ignore", ".ignore.yml"),
        ("advise", ".advise.yml"),
    ];
    super::check_json_snapshot::assert_saved_fixture(
        "python_sql_files",
        &cases.map(|(label, file)| (label, root.clone(), root.join(file))),
    );
}

#[test]
fn django_module_cursors_respect_sql_policy_and_receiver_identity() {
    let root = rules_path("postgres-no-offset", "fixture", "python-django");
    let report = assert_saved_fixture_report(
        "python_django_modules",
        &[
            ("fail", root.clone(), root.join(".no-mistakes.yml")),
            ("ignore", root.clone(), root.join("ignore.yml")),
        ],
        &[],
        &[],
    );
    for (policy, expected) in [("fail", &[5, 6, 12, 18][..]), ("ignore", &[5, 12, 18][..])] {
        let rows = report[policy]["report"]["rules"].as_array().unwrap();
        let mut lines: Vec<_> = rows
            .iter()
            .filter(|row| row["file"] == "app/siblings.py")
            .map(|row| row["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, expected);
        assert!(rows.iter().all(|row| match row["file"].as_str().unwrap() {
            "app/views.py" => row["line"].as_u64().unwrap() < 17,
            "app/siblings.py" => true,
            _ => false,
        }));
    }
}

#[test]
fn django_guarded_module_recognizes_imported_and_literal_queries() {
    let root = rules_path("postgres-no-offset", "fixture", "python-guarded-django");
    let report = assert_saved_fixture_report(
        "python_guarded_django",
        &[("guard", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = report["guard"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["target"], "unanalyzable");
    assert_eq!(rows[1]["target"], "offset");
}

#[test]
fn django_loop_siblings_preserve_package_but_replacements_invalidate_it() {
    let root = rules_path("postgres-no-offset", "fixture", "python-django-loops");
    let report = assert_saved_fixture_report(
        "python_django_loops",
        &[("loops", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = report["loops"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 12);
    for file in ["app/each.py", "app/until.py"] {
        let mut lines: Vec<_> = rows
            .iter()
            .filter(|row| row["file"] == file)
            .map(|row| row["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, [5, 10, 14, 19, 23, 25]);
    }
}
