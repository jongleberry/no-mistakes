use std::path::PathBuf;
use std::process::Command;

#[test]
fn opaque_placeholder_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_with_env_and_args, rules_path};

    let root = rules_path("postgres-sql-verdicts", "fixture", "opaque-placeholder");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture_with_env_and_args(
        "postgres_opaque_placeholder",
        &[("advise", root, config)],
        &[],
        &["--include-sql-verdicts"],
    );
}

fn fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/postgres-require-query-annotation/fixture/provenance-advice",
        ),
    )
}

fn report(include_verdicts: bool) -> serde_json::Value {
    fixture_report(&fixture(), ".no-mistakes.yml", include_verdicts, 0)
}

fn fixture_report(
    root: &std::path::Path,
    config: &str,
    include_verdicts: bool,
    expected_exit: i32,
) -> serde_json::Value {
    // Isolate the CLI invocation lock while keeping the saved SQL fixture intact.
    let runtime = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.env("XDG_RUNTIME_DIR", runtime.path());
    command
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(root.join(config))
        .args(["--format", "json", "--include-suppressed"]);
    if include_verdicts {
        command.arg("--include-sql-verdicts");
    }
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected_exit),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn sql_verdict_flag_only_adds_confirmed_call_evidence() {
    let plain = report(false);
    let mut detailed = report(true);
    assert!(plain.get("sqlVerdicts").is_none(), "{plain}");
    let rows = detailed["sqlVerdicts"].as_array().unwrap();
    assert_eq!(rows.len(), 5, "{detailed}");
    let source = std::fs::read_to_string(fixture().join("src/query.ts")).unwrap();
    let prefix_call = source
        .find("query(`/* known */ SELECT ${opaque}`)")
        .unwrap();
    assert!(
        rows.iter().any(|row| {
            row["file"] == "src/query.ts"
                && row["span"][0].as_u64() == Some(prefix_call as u64)
                && row["status"] == "proven-clear"
                && row["evidence"] == "verified-prefix"
                && row["knownPrefix"]
                    .as_str()
                    .is_some_and(|prefix| prefix.starts_with("/* known */ SELECT "))
        }),
        "{detailed}"
    );
    detailed.as_object_mut().unwrap().remove("sqlVerdicts");
    assert_eq!(detailed, plain);
}

#[test]
fn residuals_aggregate_per_call_and_application_with_call_line_attribution() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-verdicts/fixture/advisory-aggregation");
    let plain = fixture_report(&root, ".no-mistakes.yml", false, 1);
    let mut detailed = fixture_report(&root, ".no-mistakes.yml", true, 1);
    let rows = detailed["sqlVerdicts"].as_array().unwrap();
    assert_eq!(rows.len(), 84, "{detailed}");
    let advice = detailed["advisories"].as_array().unwrap();
    assert_eq!(advice.len(), 12, "{detailed}");
    for line in [4, 5, 7, 14] {
        assert_eq!(advice.iter().filter(|row| row["line"] == line).count(), 2);
    }
    assert_eq!(advice.iter().filter(|row| row["line"] == 13).count(), 4);
    for row in advice {
        let message = row["message"].as_str().unwrap();
        let target = row["target"].as_str().unwrap();
        assert!(target.contains("statement:ALTER TABLE"), "{row}");
        assert!(target.contains("statement:DROP VIEW"), "{row}");
        assert!(message.contains("application"), "{row}");
        assert!(!message.contains("application #0"), "{row}");
    }
    assert!(advice.iter().any(|row| row["line"] == 5
        && row["message"]
            .as_str()
            .unwrap()
            .contains("could not be parsed for statement policy")));
    assert!(advice.iter().any(|row| row["line"] == 14
        && row["message"]
            .as_str()
            .unwrap()
            .contains("known SQL prefix")));
    // Finite alternatives keep their own violation origin; advice stays at the call.
    assert!(detailed["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["line"] == 9 && row["target"] == "CREATE TABLE"));
    detailed.as_object_mut().unwrap().remove("sqlVerdicts");
    assert_eq!(detailed, plain);
}

#[test]
fn fail_mode_keeps_finite_branch_origins_with_either_ledger_flag() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-verdicts/fixture/advisory-aggregation");
    let plain = fixture_report(&root, "fail.yml", false, 1);
    let mut detailed = fixture_report(&root, "fail.yml", true, 1);
    assert!(plain["advisories"].as_array().unwrap().is_empty());
    let advice = fixture_report(&root, ".no-mistakes.yml", false, 1);
    let proven = |report: &serde_json::Value| {
        report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["target"] == "CREATE TABLE")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(proven(&plain), proven(&advice));
    assert!(proven(&plain).iter().any(|row| row["line"] == 9));
    // Fail-mode parse errors retain the invalid finite branch's origin line.
    assert!(plain["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["line"] == 10 && row["target"] == "unanalyzable-sql"));
    assert_eq!(detailed["sqlVerdicts"].as_array().unwrap().len(), 84);
    detailed.as_object_mut().unwrap().remove("sqlVerdicts");
    assert_eq!(detailed, plain);
}

#[test]
fn coincident_applications_preserve_identity_and_every_other_report_field() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-verdicts/fixture/borrowed-applications");
    let plain = fixture_report(&root, ".no-mistakes.yml", false, 1);
    let mut detailed = fixture_report(&root, ".no-mistakes.yml", true, 1);
    assert_eq!(detailed, fixture_report(&root, ".no-mistakes.yml", true, 1));
    assert_eq!(plain["rules"].as_array().unwrap().len(), 1, "{plain}");
    assert!(
        !plain["advisories"].as_array().unwrap().is_empty(),
        "{plain}"
    );
    assert_eq!(plain["suppressed"].as_array().unwrap().len(), 1, "{plain}");
    let source = std::fs::read_to_string(root.join("src/query.ts")).unwrap();
    let span = source.find("query(\"SELECT * FROM orders\")").unwrap() as u64;
    let rows = detailed["sqlVerdicts"].as_array().unwrap();
    let applications = rows
        .iter()
        .filter(|row| row["subcheck"] == "select-star" && row["span"][0] == span)
        .map(|row| (row["application"].clone(), row["status"].clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        applications,
        vec![
            (
                serde_json::json!({"index": 0, "name": "coincident"}),
                serde_json::json!("violation")
            ),
            (
                serde_json::json!({"index": 1, "name": "coincident"}),
                serde_json::json!("violation")
            ),
            (
                serde_json::json!({"index": 2}),
                serde_json::json!("proven-clear")
            ),
        ]
    );
    assert!(rows
        .iter()
        .any(|row| row["status"] == "abstain" && row["advisory"] == true));
    let report = detailed.as_object_mut().unwrap();
    report.remove("sqlVerdicts");
    assert_eq!(
        report.remove("sqlSkippedStatements"),
        Some(serde_json::json!({"postgres-explicit-columns": 1}))
    );
    assert_eq!(detailed, plain);
}

#[test]
fn workspace_copy_prefix_low_is_proven_clear() {
    assert_workspace_copy_prefix_clear("low");
}

#[test]
fn workspace_copy_prefix_max_is_proven_clear() {
    assert_workspace_copy_prefix_clear("max");
}

fn assert_workspace_copy_prefix_clear(effort: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-require-query-annotation/fixture/copy-streams-workspace-prefix",
    );
    let source = std::fs::read_to_string(root.join("packages/app/src/query.ts")).unwrap();
    for policy in ["report", "advise", "ignore"] {
        let report = fixture_report(&root, &format!("{effort}-{policy}.yml"), true, 0);
        for category in ["rules", "advisories", "warnings"] {
            assert!(report[category].as_array().unwrap().is_empty(), "{report}");
        }
        let rows = report["sqlVerdicts"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{effort}/{policy}: {report}");
        for (line, name) in [(5, "syncDomains"), (14, "copyMembership")] {
            assert!(
                rows.iter()
                    .any(|row| row["file"] == "packages/app/src/query.ts"
                        && no_mistakes::codebase::ts_source::byte_offset_to_line(
                            &source,
                            row["span"][0].as_u64().unwrap() as usize
                        ) == line
                        && row["status"] == "proven-clear"
                        && row["evidence"] == "verified-prefix"
                        && row["knownPrefix"]
                            .as_str()
                            .is_some_and(|prefix| prefix.starts_with(&format!("/* {name} */")))),
                "{effort}/{policy}, line {line}: {report}"
            );
        }
    }
}

#[test]
fn sql_skipped_statements_check_json_snapshot() {
    let root = super::check_json_snapshot::rules_path(
        "postgres-sql-verdicts",
        "fixture",
        "skipped-statements",
    );
    let snapshot = super::check_json_snapshot::assert_saved_fixture_checked(
        "postgres_sql_skipped_statements",
        &[(
            "advisory_and_skip",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        false,
        &["--include-sql-verdicts"],
        &mut |document| {
            let report = document["advisory_and_skip"]["report"]
                .as_object_mut()
                .unwrap();
            let verdicts = report.remove("sqlVerdicts").unwrap();
            assert!(verdicts.as_array().unwrap().iter().any(|verdict| {
                verdict["advisory"] == true
                    && verdict["residualReasons"] == serde_json::json!(["unknown-relation"])
            }));
        },
    );
    let report = &snapshot["advisory_and_skip"]["report"];
    assert_eq!(
        report["sqlSkippedStatements"],
        serde_json::json!({"postgres-explicit-columns": 1})
    );
    assert!(report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .any(|advisory| {
            advisory["sourceLine"] == r#"query("SELECT * FROM missing_relation");"#
        }));
}

#[test]
fn opaque_tail_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_with_env_and_args, rules_path};

    let root = rules_path("postgres-sql-verdicts", "fixture", "opaque-tail");
    assert_saved_fixture_with_env_and_args(
        "postgres_opaque_tail",
        &[("advise", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn readable_advisories_keep_json_verdict_codes_and_format_human_prose() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-verdicts/fixture/readable-advisories");
    let runtime = tempfile::tempdir().unwrap();
    let human = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("XDG_RUNTIME_DIR", runtime.path())
        .args(["check", "--root"])
        .arg(&root)
        .args(["--format", "human"])
        .output()
        .unwrap();
    assert_eq!(human.status.code(), Some(0));
    let stdout = String::from_utf8(human.stdout).unwrap();
    for forbidden in [
        "application #0",
        "opaque-sql-tail",
        "invalid-sql",
        "sql_placeholder_",
        "has unresolved SQL for",
    ] {
        assert!(
            !stdout.contains(forbidden),
            "{forbidden} leaked in:\n{stdout}"
        );
    }
    let mut queries = stdout.lines().filter(|line| line.starts_with("advisory "));
    let dynamic = queries.next().unwrap();
    let invalid = queries.next().unwrap();
    assert!(queries.next().is_none(), "{stdout}");
    assert!(
        dynamic.starts_with("advisory src/queries.ts:4 The executor SQL could not be resolved."),
        "{stdout}"
    );
    assert_eq!(dynamic.matches("known SQL prefix").count(), 1, "{stdout}");
    assert!(
        dynamic.contains("SELECT id FROM posts WHERE status = ${\u{2026}}"),
        "{stdout}"
    );
    assert!(
        invalid.starts_with("advisory src/queries.ts:8 The SQL could not be parsed."),
        "{stdout}"
    );
    for line in [dynamic, invalid] {
        let (_, rules) = line.split_once("Affected rules: ").unwrap();
        assert_eq!(
            rules.split(", ").collect::<Vec<_>>(),
            [
                "application \"audit\" (#2): postgres-sql-statement-policy",
                "application #1: postgres-sql-statement-policy",
                "postgres-idempotent-insert",
                "postgres-no-offset",
            ],
            "{stdout}"
        );
    }

    let json = fixture_report(&root, ".no-mistakes.yml", true, 0);
    let verdicts = json["sqlVerdicts"].as_array().unwrap();
    assert!(verdicts.iter().any(|row| {
        row["rule"] == "postgres-no-offset"
            && row["application"]["index"] == 0
            && row["residualReasons"] == serde_json::json!(["opaque-sql-tail"])
            && row["knownPrefix"]
                .as_str()
                .is_some_and(|p| p.contains("sql_placeholder_1"))
    }));
    assert!(verdicts.iter().any(|row| {
        row["rule"] == "postgres-sql-statement-policy"
            && row["application"]["index"] == 1
            && row["application"]["name"] == "audit"
            && row["residualReasons"] == serde_json::json!(["invalid-sql"])
    }));
}

#[test]
fn builder_result_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_with_env_and_args, rules_path};

    let root = rules_path(
        "postgres-require-query-annotation",
        "fixture",
        "builder-result",
    );
    let config = root.join(".no-mistakes-builder-result.yml");
    assert_saved_fixture_with_env_and_args(
        "postgres_builder_result",
        &[("low", root, config)],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn lookup_branch_keys_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_with_env_and_args, rules_path};
    let root = rules_path("postgres-no-duplicate-keyed-lookups", "fixture", "branch-keys");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture_with_env_and_args(
        "postgres_lookup_branch_keys",
        &[
            ("filters", root.clone(), config),
            ("report", root.clone(), root.join("report.yml")),
            ("gaps", root.clone(), root.join("gaps.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_fragment_inputs_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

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
    assert_eq!(positive["advisories"].as_array().unwrap().len(), 2);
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
                    row["rule"] == rule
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
fn postgres_local_handoffs_check_json_snapshot() {
    use super::check_json_batch::assert_saved_fixture_batched_report;
    use super::check_json_snapshot::rules_path;

    let cases = ["local-handoffs", "local-handoffs-controls"].map(|label| {
        let root = rules_path("postgres-sql-verdicts", "fixture", label);
        let config = root.join(".no-mistakes.yml");
        (label, root, config)
    });
    let reports = assert_saved_fixture_batched_report("postgres_local_handoffs", &cases);
    let positive = &reports["local-handoffs"]["report"];
    let controls = &reports["local-handoffs-controls"]["report"];
    let mut lines: Vec<_> = positive["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            assert_eq!(row["rule"], "postgres-no-offset");
            row["line"].as_u64().unwrap()
        })
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [4, 10, 15, 22, 28]);
    assert!(positive["advisories"].as_array().unwrap().is_empty());
    let lines_for = |rows: &str, rule: &str| {
        let mut lines: Vec<_> = controls[rows]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["rule"] == rule)
            .map(|row| row["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(controls["rules"].as_array().unwrap().len(), 4);
    assert_eq!(lines_for("rules", "postgres-lock-reason"), [3]);
    assert_eq!(controls["unprovenMemberQuerySites"][0]["line"], 10);
    assert_eq!(lines_for("rules", "postgres-no-offset"), [104, 137, 139]);
    assert_eq!(
        lines_for("advisories", "postgres-lock-reason"),
        [
            13, 40, 41, 42, 43, 44, 45, 46, 47, 49, 50, 53, 59, 62, 64, 67, 70, 73, 76, 81, 88, 93,
            99, 108, 114, 124, 134
        ]
    );
}
