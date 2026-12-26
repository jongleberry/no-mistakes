use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};

#[test]
fn postgres_explain_write_rollback_check_json_snapshot() {
    let rule = "postgres-explain-write-rollback";
    let example = rules_path(rule, "fixture", "example");
    let cases = rules_path(rule, "fixture", "cases");
    let utility = rules_path(rule, "fixture", "utility");
    let embedded = rules_path(rule, "fixture", "embedded");
    let embedded_executors = rules_path(rule, "fixture", "embedded-executors");
    let factory = rules_path(rule, "fixture", "factory");
    let below = rules_path(rule, "fixture", "factory-below");
    let reports = assert_saved_fixture_report(
        "postgres_explain_write_rollback",
        &[
            (
                "autocommit",
                example.clone(),
                example.join(".no-mistakes.yml"),
            ),
            (
                "transactions",
                cases.clone(),
                cases.join(".no-mistakes.yml"),
            ),
            ("utility", utility, cases.join(".no-mistakes.yml")),
            (
                "embedded",
                embedded.clone(),
                embedded.join(".no-mistakes.yml"),
            ),
            (
                "embedded_report",
                embedded.clone(),
                rules_path(rule, "configs", "embedded-unanalyzable-report.yml"),
            ),
            (
                "embedded_scoped",
                embedded,
                rules_path(rule, "configs", "embedded-include-exclude.yml"),
            ),
            (
                "embedded_executors",
                embedded_executors.clone(),
                embedded_executors.join(".no-mistakes.yml"),
            ),
            (
                "unanalyzable_report",
                cases.clone(),
                rules_path(rule, "configs", "unanalyzable-report.yml"),
            ),
            (
                "unanalyzable_ignore",
                cases.clone(),
                rules_path(rule, "configs", "unanalyzable-ignore.yml"),
            ),
            (
                "disabled",
                cases.clone(),
                rules_path(rule, "configs", "disabled.yml"),
            ),
            (
                "no_rule",
                cases,
                rules_path(rule, "configs", "no-rules.yml"),
            ),
            (
                "factory_handles",
                factory.clone(),
                factory.join(".no-mistakes.yml"),
            ),
            ("factory_queries", factory.clone(), factory.join("query.yml")),
            ("factory_both", factory.clone(), factory.join("both.yml")),
            ("factory_issue", factory.clone(), factory.join("issue.yml")),
            (
                "factory_issue_unconfigured",
                factory.clone(),
                factory.join("issue-unconfigured.yml"),
            ),
            ("factory_scoped", factory.clone(), factory.join("scoped.yml")),
            ("factory_held", factory.clone(), factory.join("held.yml")),
            (
                "factory_below",
                below.clone(),
                below.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );
    // Every finding under a transaction factory is in a `reported*` file.
    for name in ["factory_handles", "factory_queries", "factory_issue"] {
        let findings = reports[name]["report"]["rules"].as_array().unwrap();
        assert!(!findings.is_empty());
        for finding in findings {
            let file = finding["file"].as_str().unwrap();
            assert!(file.contains("/reported"), "{file}:{}", finding["line"]);
        }
    }
    // A factory declared below its caller is known: only the commit is reported.
    let lines: Vec<_> = reports["factory_below"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [16]);
    // No factory rolls back on dispose here, so scope exit proves nothing.
    let held = reports["factory_held"]["report"]["rules"].as_array();
    assert!(!held.unwrap().is_empty());
    // Sharing one call projection with the held-client rule changes nothing.
    let explain = |name: &str| {
        let rules = reports[name]["report"]["rules"].as_array().unwrap();
        let own = rules
            .iter()
            .filter(|finding| finding["rule"] == "postgres-explain-write-rollback");
        own.cloned().collect::<Vec<_>>()
    };
    assert_eq!(explain("factory_both"), explain("factory_queries"));
    // A second application without factories still reports its own file.
    let scoped = reports["factory_scoped"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(scoped
        .iter()
        .any(|finding| finding["file"] == "src/query/excluded.ts"));
    assert!(!scoped
        .iter()
        .any(|finding| finding["file"] == "src/query/clean.ts"));
    assert_eq!(reports["autocommit"]["exitCode"], 1);
    assert_eq!(reports["transactions"]["exitCode"], 1);
    let utility = &reports["utility"]["report"];
    let utility_findings = utility["rules"].as_array().unwrap();
    assert_eq!(utility_findings.len(), 1);
    assert_eq!(
        utility_findings[0]["file"],
        "benchmarks/maintenance-write.sql"
    );
    assert_eq!(utility_findings[0]["line"], 2);
    let utility_advisories = utility["advisories"].as_array().unwrap();
    let advisory_files: Vec<_> = utility_advisories
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        advisory_files,
        [
            "benchmarks/malformed.sql",
            "benchmarks/procedural-ddl.sql",
            "benchmarks/procedural.sql",
        ]
    );
    let findings = reports["transactions"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut transaction_lines: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] == "benchmarks/transactions.sql")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    transaction_lines.sort_unstable();
    assert_eq!(transaction_lines, [1, 2, 7, 11, 23, 36, 41, 74, 86, 88, 88]);
    let mut set_config_lines: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] == "benchmarks/set-config.sql")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    set_config_lines.sort_unstable();
    assert_eq!(set_config_lines, [2, 6, 13, 18, 28, 32]);
    let mut regression_lines: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] == "benchmarks/read-only-and-cte.sql")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    regression_lines.sort_unstable();
    assert_eq!(regression_lines, [2, 8, 14, 25, 33]);
    let advisories = reports["transactions"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(advisories.len(), 7);
    assert!(advisories
        .iter()
        .all(|item| item["target"] == "unanalyzable"));
    let mut regression_advisories: Vec<_> = advisories
        .iter()
        .filter(|item| item["file"] == "benchmarks/read-only-and-cte.sql")
        .map(|item| item["line"].as_u64().unwrap())
        .collect();
    regression_advisories.sort_unstable();
    assert_eq!(regression_advisories, [35, 36, 37]);
    assert!(advisories
        .iter()
        .any(|item| item["file"] == "benchmarks/unparsed.sql"));
    assert_eq!(findings.len(), 27);
    let report_findings = reports["unanalyzable_report"]["report"]["rules"]
        .as_array()
        .unwrap();
    for file in [
        "benchmarks/unparsed.sql",
        "benchmarks/unparsed-explain.sql",
        "benchmarks/explain-after-psql.sql",
        "benchmarks/explain-after-unterminated.sql",
    ] {
        assert!(
            report_findings
                .iter()
                .any(|finding| { finding["file"] == file && finding["target"] == "unanalyzable" }),
            "{file}"
        );
    }
    for file in [
        "benchmarks/no-explain-do.sql",
        "benchmarks/explain-in-trivia.sql",
        // Cannot be split into tokens, and never mentions the word.
        "benchmarks/unknown-keywords.sql",
    ] {
        assert!(
            !report_findings
                .iter()
                .any(|finding| finding["file"] == file),
            "{file}"
        );
        assert!(
            !advisories.iter().any(|finding| finding["file"] == file),
            "{file}"
        );
    }
    assert!(reports["unanalyzable_ignore"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(reports["disabled"]["exitCode"], 0);
    assert_eq!(reports["no_rule"]["exitCode"], 0);
    assert_eq!(reports["embedded"]["exitCode"], 1);
    let embedded_rules = reports["embedded"]["report"]["rules"].as_array().unwrap();
    let embedded_advisories = reports["embedded"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let embedded_files: Vec<_> = embedded_rules
        .iter()
        .map(|f| (f["file"].as_str().unwrap(), f["target"].as_str().unwrap()))
        .collect();
    assert!(!embedded_files.iter().any(|(file, _)| *file == "src/quiet.ts"));
    assert!(embedded_files.contains(&("src/literals.ts", "DELETE")));
    assert!(embedded_files.contains(&("src/literals.ts", "UPDATE")));
    assert!(embedded_files.contains(&("src/literals.ts", "INSERT")));
    assert!(embedded_files.contains(&("src/object-arg.ts", "MERGE")));
    assert!(embedded_files.contains(&("src/write-kinds.ts", "DELETE")));
    assert!(embedded_files.contains(&("src/write-kinds.ts", "SELECT INTO")));
    assert!(embedded_files.contains(&("src/write-kinds.ts", "CREATE TABLE AS")));
    assert!(embedded_files.contains(&("src/loops.ts", "DELETE")));
    assert!(embedded_files.contains(&("src/loops.ts", "UPDATE")));
    assert!(embedded_files.contains(&("src/loops.ts", "INSERT")));
    let loop_lines: Vec<_> = embedded_rules
        .iter()
        .filter(|f| f["file"] == "src/loops.ts")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    assert_eq!(
        loop_lines,
        [117, 126, 138, 147, 160, 176, 188, 201, 215, 228, 241, 254, 271, 283, 295, 326, 357]
    );
    let mut expr_lines: Vec<_> = embedded_rules
        .iter()
        .filter(|f| f["file"] == "src/expressions.ts")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    expr_lines.sort_unstable();
    assert_eq!(expr_lines, [24, 45, 62, 79, 96, 111, 126, 141, 156]);
    let mut fn_lines: Vec<_> = embedded_rules
        .iter()
        .filter(|f| f["file"] == "src/functions.ts")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    fn_lines.sort_unstable();
    assert_eq!(fn_lines, [16, 41, 51, 67, 84, 100, 123, 142]);
    let mut multi_lines: Vec<_> = embedded_rules
        .iter()
        .filter(|f| f["file"] == "src/multi-stmt.ts")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    multi_lines.sort_unstable();
    assert_eq!(multi_lines, [14, 33, 49]);
    let mut helper_lines: Vec<_> = embedded_rules
        .iter()
        .filter(|f| f["file"] == "src/helpers.ts")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    helper_lines.sort_unstable();
    assert_eq!(helper_lines, [13, 21, 35, 45]);
    let mut helper_import_lines: Vec<_> = embedded_rules
        .iter()
        .filter(|f| f["file"] == "src/helper-imports.ts")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    helper_import_lines.sort_unstable();
    assert_eq!(
        helper_import_lines,
        [16, 29, 48, 73, 82, 91, 99, 110, 116, 122, 128, 135, 143, 154, 166]
    );
    assert!(embedded_files.contains(&("src/variants.ts", "DELETE")));
    assert!(embedded_files.contains(&("src/nested/probe.ts", "DELETE")));
    assert!(embedded_files.contains(&("src/probe.js", "DELETE")));
    assert_eq!(embedded_advisories.len(), 4);
    assert!(embedded_advisories
        .iter()
        .all(|item| item["file"] == "src/dynamic.ts" && item["target"] == "unanalyzable"));
    let embedded_report_rules = reports["embedded_report"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(embedded_report_rules.len(), embedded_rules.len() + 4);
    let scoped_rules = reports["embedded_scoped"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(!scoped_rules
        .iter()
        .any(|f| f["file"] == "src/unsafe-forms.ts" || f["file"] == "src/probe.js"));
    assert_eq!(reports["embedded_executors"]["exitCode"], 1);
    let exec_rules = reports["embedded_executors"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut exec_sites: Vec<_> = exec_rules
        .iter()
        .map(|f| (f["file"].as_str().unwrap(), f["line"].as_u64().unwrap()))
        .collect();
    exec_sites.sort_unstable();
    assert_eq!(
        exec_sites,
        [
            ("src/default-executor.ts", 16),
            ("src/default-executor.ts", 24),
            ("src/namespace-executor.ts", 16),
            ("src/namespace-executor.ts", 24),
        ]
    );
}

#[test]
fn postgres_explain_write_rollback_unread_queries_check_json_snapshot() {
    let rule = "postgres-explain-write-rollback";
    let words = rules_path(rule, "fixture", "words");
    let unread = rules_path(rule, "fixture", "unread");
    let reports = assert_saved_fixture_report(
        "postgres_explain_write_rollback_unread",
        &[
            ("words", words.clone(), words.join(".no-mistakes.yml")),
            ("unread", unread.clone(), unread.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    let listed = |name: &str, list: &str| {
        let findings = reports[name]["report"][list].as_array().unwrap();
        let mut sites: Vec<_> = findings
            .iter()
            .map(|f| (f["file"].as_str().unwrap(), f["line"].as_u64().unwrap()))
            .collect();
        sites.sort_unstable();
        sites
    };
    let sites = |name: &str| listed(name, "advisories");
    // Only an `EXPLAIN` that can start a statement: nothing in `quiet.*`. A `DO`
    // block runs its body, so the first function of `blocks.mts` is reported.
    let mut expected = vec![
        ("plans/block.sql", 1),
        ("plans/psql.sql", 1),
        ("plans/reported.sql", 1),
    ];
    expected.extend((5..=18).map(|line| ("src/blocks.mts", line)));
    expected.extend((4..=9).map(|line| ("src/reported.mts", line)));
    assert_eq!(sites("words"), expected);
    // In `use.mts`, line 12 is a finding, and lines 18 to 22 start as another
    // statement. In `known-starts.mts`, object queries, `WITH` builders and
    // other statements are quiet unless an `EXPLAIN` may be in them. The sites
    // are compared in sorted order, so the choice and forwarding files come first.
    // One unread branch of a choice makes the query unread, however it is joined.
    // Every branch read completely, as in `readBranches`, stays quiet. In line 23
    // the unread statement follows a known one. Line 46 is the text a hoisted
    // rewrite can replace. Line 31 of `forwarded.mts` is the
    // write a same-named parameter in a sibling scope cannot discard.
    let mut expected: Vec<_> = [7, 8, 9, 23, 46]
        .map(|line| ("src/choices.mts", line))
        .into();
    expected.push(("src/forwarded.mts", 31));
    expected.extend([43, 44, 48, 78, 81, 90, 105].map(|line| ("src/known-starts.mts", line)));
    // The objects of `otherOrder` can change out of the order of the code.
    expected.extend([56, 60, 65, 68, 71].map(|line| ("src/object-texts.mts", line)));
    // A plan is quiet unless `ANALYZE` may be among its options (lines 36 to 40).
    expected.extend([6, 7, 8, 9, 10, 11, 13, 14, 36, 37, 38, 39, 40].map(|line| ("src/use.mts", line)));
    assert_eq!(sites("unread"), expected);
    // An object whose whole text is written is checked, and a `ROLLBACK` in one
    // counts, but not at line 96, where another name may have changed the object.
    let written = [42, 58, 59, 96].map(|line| ("src/known-starts.mts", line));
    let mut findings = listed("unread", "rules");
    findings.retain(|(file, _)| *file != "src/use.mts");
    // A text that is built, taken from a record or imported in part is read too.
    let built = [39, 40, 45, 49, 86, 93, 94, 96].map(|line| ("src/object-texts.mts", line));
    // The write of a named object is read through a forwarding helper whose SQL
    // argument is not the first one; the read object of `forwardedRead` is quiet.
    assert_eq!(
        findings,
        [
            &[("src/forwarded.mts", 11)][..],
            &written[..],
            &built
        ]
        .concat()
    );
}

/// A start that can be read is not an `EXPLAIN`: nothing in `quiet.mts`.
#[test]
fn postgres_explain_write_rollback_unread_starts_check_json_snapshot() {
    let root = rules_path("postgres-explain-write-rollback", "fixture", "unread-starts");
    assert_saved_fixture(
        "postgres_explain_write_rollback_unread_starts",
        &[("unread_starts", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_explain_write_rollback_requires_explicit_scope() {
    let rule = "postgres-explain-write-rollback";
    let root = rules_path(rule, "fixture", "cases");
    let config = rules_path(rule, "configs", "missing-scope.yml");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .args(["--jobs", "1", "--lock-timeout", "0"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("options.sqlInclude"));
}

/// A factory that the entry names by package is the same one by a relative path.
#[test]
fn postgres_explain_write_rollback_package_factory_json_matches_snapshot() {
    let rule = "postgres-explain-write-rollback";
    let root = rules_path(rule, "fixture", "package-factory");
    let reports = assert_saved_fixture_report(
        "postgres_explain_write_rollback_package_factory",
        &[(
            "package-factory",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let findings = reports["package-factory"]["report"]["rules"]
        .as_array()
        .unwrap();
    // Only the two committed writes stay.
    assert_eq!(findings.len(), 2, "{reports}");
    assert!(
        findings.iter().all(|finding| finding["sourceLine"]
            .as_str()
            .unwrap()
            .ends_with("// reported")),
        "{reports}"
    );
}

/// Configured rollback helpers match across aliases, barrels, package sources,
/// non-function exports, extensionless/folder entries, and absent relative files.
#[test]
fn postgres_explain_write_rollback_helper_imports_json_matches_snapshot() {
    let rule = "postgres-explain-write-rollback";
    let root = rules_path(rule, "fixture", "rollback-helper-imports");
    let forms = rules_path(rule, "fixture", "rollback-helper-forms");
    let reports = assert_saved_fixture_report(
        "postgres_explain_write_rollback_helper_imports",
        &[
            ("rollback-helper-imports", root.clone(), root.join(".no-mistakes.yml")),
            ("rollback-helper-forms", forms.clone(), forms.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    for (case, expected) in [("rollback-helper-imports", 6), ("rollback-helper-forms", 28)] {
        let findings = reports[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), expected, "{case}: {reports}");
        assert!(
            findings.iter().all(|f| f["sourceLine"].as_str().unwrap().ends_with("// reported")),
            "{case}: {reports}"
        );
    }
    let imports = reports["rollback-helper-imports"]["report"]["rules"].as_array().unwrap();
    assert!(imports.iter().all(|f| f["file"] != "src/by-name.ts"), "{reports}");
}
