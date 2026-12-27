use super::rules_path;

fn check(config: &str, args: &[&str], expected: i32) -> String {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(rules_path("postgres-ddl-unanalyzable", "consumers", ""))
        .args(["--config", config, "--lock-timeout", "0"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(expected), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn standalone_sql_consumers_share_parse_suppressions_and_groups() {
    for config in ["report.yml", "advise.yml"] {
        // Lock inventory remains blocking with the global advisory setting.
        let text = check(config, &[], 1);
        assert_eq!(text.matches("consumers.sql").count(), 1, "{text}");
        for rule in [
            "postgres-no-offset",
            "postgres-no-duplicate-keyed-lookups",
            "postgres-conflict-ordering",
            "postgres-lock-inventory",
            "postgres-lock-reason",
        ] {
            assert!(text.contains(rule), "{text}");
        }
        let json = check(config, &["--format", "json", "--include-suppressed"], 1);
        let report: serde_json::Value = serde_json::from_str(&json).unwrap();
        let suppressed = report["suppressed"].as_array().unwrap();
        assert_eq!(suppressed.len(), 5, "{json}");
        assert!(
            suppressed
                .iter()
                .all(|row| row["line"] == 2 && row["rule"] == "postgres-unparseable-sql"),
            "{json}"
        );
        let findings = report["rules"].as_array().unwrap();
        let advisories = report["advisories"].as_array().unwrap();
        assert_eq!(findings.len() + advisories.len(), 5, "{json}");
        assert!(
            findings
                .iter()
                .chain(advisories)
                .all(|row| row["line"] == 3),
            "{json}"
        );
    }
}

#[test]
fn partial_runs_defer_unused_shared_directives() {
    for args in [
        ["--skip", "postgres-redundant-index"],
        ["--only", "postgres-required-predicates"],
    ] {
        let text = check("partial.yml", &args, 0);
        assert!(!text.contains("unused-disable-directive"), "{text}");
    }
}
