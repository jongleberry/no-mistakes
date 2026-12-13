use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::path::PathBuf;
use std::process::Command;

fn coverage_scoping_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/coverage-scoping")
}

#[test]
fn postgres_routine_drop_scope_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope");
    let cases = [
        ("conditional-cascade", "conditional-cascade", "check.yml"),
        ("later-schema", "later-schema", "check.yml"),
        ("owned-empty", "owned-empty", "check.yml"),
        ("adjacent-quoted", "adjacent-quoted", "check.yml"),
        ("quoted-control", "quoted-control", "check.yml"),
        ("argument-modes", "argument-modes", "check.yml"),
        ("database-fresh", "database", "fresh.yml"),
        ("database-fresh-other", "database", "fresh-other.yml"),
        ("database-import", "database", "import.yml"),
        ("database-import-match", "database", "import-match.yml"),
        ("database-cascade", "database", "cascade.yml"),
        ("database-arrays", "database", "arrays.yml"),
        ("database-match", "database", "check.yml"),
        ("database-move", "database", "move.yml"),
        ("database-owner", "database", "owner.yml"),
        ("database-other", "database", "other.yml"),
        ("database-unknown", "database", "unknown.yml"),
        ("rollback-array", "rollback-array", "check.yml"),
        ("commit-array", "rollback-array", "commit.yml"),
        ("rollback-relation", "rollback-relation", "check.yml"),
        ("bounded-join", "bounded-join", "check.yml"),
        ("indexed-schemas", "indexed-schemas", "check.yml"),
        ("caught-schema", "caught-schema", "check.yml"),
        ("escaped-handler", "escaped-handler", "check.yml"),
        ("case-handler", "case-handler", "check.yml"),
        ("labeled-exit", "labeled-exit", "check.yml"),
        ("plain-do", "plain-do", "check.yml"),
        ("sibling-handler", "sibling-handler", "check.yml"),
        ("long-schema", "long-schema", "check.yml"),
        ("invalid-length", "invalid-length", "check.yml"),
        ("exit-skips-rollback", "exit-skips-rollback", "check.yml"),
        ("if-equality-exit", "if-equality-exit", "check.yml"),
        ("if-select-exit", "if-select-exit", "check.yml"),
        ("if-commit", "if-commit", "check.yml"),
        ("if-definite-rollback", "if-definite-rollback", "check.yml"),
        ("workflow-marker", "workflow-marker", "check.yml"),
        ("stale-allowances", "stale-allowances", "check.yml"),
        ("indexed-schemas-owner", "indexed-schemas", "archive.yml"),
        ("argument-modes-owner", "argument-modes", "archive.yml"),
        ("moved-schema", "moved-schema", "check.yml"),
        ("shadowed-move", "shadowed-move", "check.yml"),
        ("destination-only", "destination-only", "check.yml"),
        ("implicit-catalog", "implicit-catalog", "check.yml"),
        ("role-source", "role-source", "check.yml"),
        ("unknown-path", "unknown-path", "check.yml"),
        ("source-only", "source-only", "check.yml"),
        ("savepoint", "savepoint", "check.yml"),
        ("rolled-back-routine", "rolled-back-routine", "check.yml"),
        ("committed-routine", "rolled-back-routine", "archive.yml"),
        ("rollback-policy", "rolled-back-routine", "policy.yml"),
        ("empty-statements", "empty-statements", "check.yml"),
        ("rolled-back-execute", "rolled-back-execute", "check.yml"),
        ("committed-execute", "committed-execute", "check.yml"),
        ("existing-schema", "existing-schema", "check.yml"),
        ("relation-only", "existing-schema", "relation-only.yml"),
        ("recreated-schema", "recreated-schema", "check.yml"),
        ("unrelated-schema", "unrelated-schema", "check.yml"),
    ]
    .map(|(name, case, config)| {
        let fixture = root.join(case);
        (name, fixture.clone(), fixture.join(config))
    });
    assert_saved_fixture("postgres_routine_drop_scope", &cases);
}

#[test]
fn postgres_routine_drop_never_prints_control_character_names() {
    // Strict and report findings carry no statement text at all (a raw excerpt
    // can hold connection credentials), so the quoted control characters in
    // this routine name must reach neither stdout nor stderr in any form:
    // neither raw nor escaped.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/quoted-control",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", "check.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    for text in ["retired\nname", r"retired\nname", "retired"] {
        assert!(
            !stdout.contains(text) && !stderr.contains(text),
            "output leaked {text:?}:\n{stdout}\n{stderr}"
        );
    }
}

#[test]
fn postgres_routine_drop_never_prints_workflow_marker_names() {
    // As above: the workflow markers embedded in this routine name must never
    // reach the output, since statement text no longer appears in findings.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/postgres-catalog-supplement/routine-drop-scope/workflow-marker",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--config", "check.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    for text in [
        "##[review-fixture]",
        r"legacy\u{23}#[review-fixture]",
        "legacy",
    ] {
        assert!(
            !stdout.contains(text) && !stderr.contains(text),
            "output leaked {text:?}:\n{stdout}\n{stderr}"
        );
    }
}

#[test]
fn postgres_supplement_preserves_multischema_tables_when_catalog_schema_is_narrower() {
    let root = coverage_scoping_root();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args(["--config", "coverage-scoping.yml", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-table-shape"
                && finding["target"]
                    .as_str()
                    .is_some_and(|t| t.contains("items"))
        }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_lagging_catalog_database_treatment_keeps_catalogued_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args([
            "--config",
            "lagging-catalog-opaque.yml",
            "--catalog-conflict-treatment",
            "database",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|finding| {
            finding["rule"] == "postgres-table-shape" && finding["target"] == "table:accounts"
        }),
        "{report}"
    );
}

#[test]
fn postgres_supplement_cross_schema_partition_leaf_issue_6213() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/issue-6213/fixture");
    assert_saved_fixture(
        "postgres_catalog_supplement_issue_6213",
        &[("issue-6213", root, PathBuf::new())],
    );
}

#[test]
fn postgres_runtime_table_shapes_check_json_snapshot() {
    let root = rules_path("postgres-explicit-columns", "fixture", "runtime-tables");
    let reports = assert_saved_fixture_report(
        "postgres_runtime_table_shapes",
        &[
            ("declared", root.clone(), root.join(".no-mistakes.yml")),
            ("control", root.clone(), root.join("control.yml")),
            ("ignore", root.clone(), root.join("ignore.yml")),
            ("invalid_pattern", root.clone(), root.join("invalid.yml")),
            ("placeholder", root.clone(), root.join("placeholders.yml")),
        ],
        &[],
        &[],
    );
    let declared = &reports["declared"]["report"];
    let findings = declared["rules"].as_array().unwrap();
    assert!(findings.iter().any(|finding| {
        finding["target"] == "public.events_202601"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("all 3 columns")
    }));
    let advisories = declared["advisories"].as_array().unwrap();
    assert!(advisories.iter().any(|finding| finding["line"] == 8));
    assert!(advisories
        .iter()
        .all(|finding| finding["line"] != 4 && finding["line"] != 20));
    assert_eq!(reports["control"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(
        reports["ignore"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(reports["invalid_pattern"]["exitCode"], 2);

    let placeholder = &reports["placeholder"]["report"];
    let findings = placeholder["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "public.events_202601");
    let advisories = placeholder["advisories"].as_array().unwrap();
    for line in [13, 17, 21] {
        assert!(
            advisories.iter().any(|finding| {
                finding["line"] == line
                    && finding["target"] == "select-star"
                    && finding["message"]
                        .as_str()
                        .unwrap()
                        .contains("unresolved interpolated relation")
            }),
            "missing interpolation advisory on line {line}"
        );
    }
}

#[path = "cli_check_postgres_supplement_scoping/comment_cascades.rs"]
mod comment_cascades;
#[path = "cli_check_postgres_supplement_scoping/finding_literals.rs"]
mod finding_literals;
#[path = "cli_check_postgres_supplement_scoping/schema_gap_policy.rs"]
mod schema_gap_policy;

#[test]
fn postgres_bounded_join_database_check_json_snapshot() {
    let root = coverage_scoping_root().join("supplement-relation");
    let reports = assert_saved_fixture_report(
        "postgres_bounded_join_database",
        &[("database", root.clone(), root.join("check.yml"))],
        &[],
        &["--catalog-conflict-treatment", "database"],
    );
    let report = &reports["database"]["report"];
    assert!(report["rules"].as_array().unwrap().is_empty());
    assert_eq!(report["warnings"].as_array().unwrap().len(), 1);
}

#[test]
fn conditional_column_comment_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/column-mutation");
    let config = root.join("schema-gap-column-mutation.yml");
    assert_saved_fixture(
        "conditional_column_comment",
        &[
            ("ordering", root.clone(), config),
            ("noop", root.clone(), root.join("noop.yml")),
        ],
    );
}

#[test]
fn postgres_empty_query_scope_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/query-include-scope");
    assert_saved_fixture(
        "postgres_empty_query_scope",
        &[
            "empty",
            "migration-only",
            "excluded",
            "bounded",
            "native-only",
            "json-excluded",
            "embedded",
            "partition",
            "fingerprint",
        ]
        .map(|case| (case, root.clone(), root.join(format!("{case}.yml")))),
    );
}

#[test]
fn postgres_column_audit_without_writes_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/ordering-generated-trigger");
    assert_saved_fixture(
        "postgres_column_audit_without_writes",
        &[("audit", root.clone(), root.join("audit.yml"))],
    );
}

#[test]
fn direct_temp_table_check_json_snapshot() {
    let fixture = no_mistakes_invocation::RepoPath::parse(
        "test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/direct-temp",
    )
    .unwrap()
    .to_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap(),
    );
    let cases = [
        "tenant",
        "public",
        "permanent-first",
        "explicit",
        "other-name",
        "both",
        "clear",
    ]
    .map(|schema| {
        (
            schema,
            fixture.clone(),
            fixture.join(format!("{schema}.yml")),
        )
    });
    assert_saved_fixture("direct_temp_table", &cases);
}

#[test]
fn strict_comment_evidence_check_json_snapshot() {
    let root = coverage_scoping_root().with_file_name("schema-gap-policy");
    let arrays = root.join("index-only-gap/schema-gap-index-only-gap.yml");
    let tables = root.join("conditional-comment/schema-gap-conditional-comment.yml");
    let output = assert_saved_fixture_report(
        "strict_comment_evidence",
        &[
            ("like", root.join("ordering-table-comments"), tables),
            ("table", root.join("conditional-comment"), arrays.clone()),
            ("column", root.join("column-mutation"), arrays),
            (
                "view",
                root.join("view-move-multi-candidate"),
                root.join("view-move-multi-candidate/views.yml"),
            ),
            (
                "table-supplied",
                root.join("conditional-comment"),
                root.join("conditional-comment/complete.yml"),
            ),
            (
                "column-supplied",
                root.join("column-mutation"),
                root.join("column-mutation/complete.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(output["view"]["exitCode"], 1);
    assert_eq!(
        output["view"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
    let supplied = output["column-supplied"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(supplied.len(), 2, "{supplied:?}");
    for target in ["column:items.stable", "column:items.restored"] {
        assert!(
            supplied.iter().any(|finding| finding["target"] == target),
            "{supplied:?}"
        );
    }
    for case in ["like", "table", "column", "table-supplied"] {
        assert_eq!(output[case]["exitCode"], 0, "{case}: {}", output[case]);
        assert_eq!(output[case]["report"]["warnings"], serde_json::json!([]));
    }
}

#[test]
fn resolved_and_ambiguous_comment_writes_check_json_snapshot() {
    let root = coverage_scoping_root().with_file_name("schema-gap-policy");
    let table = root.join("conditional-comment");
    let column = root.join("column-mutation");
    let output = assert_saved_fixture_report(
        "comment_write_resolution",
        &[
            ("removed", table.clone(), table.join("removed.yml")),
            ("replaced", table.clone(), table.join("replaced.yml")),
            ("stale", table.clone(), table.join("stale.yml")),
            ("path", column.clone(), column.join("path.yml")),
            ("table-path", column.clone(), column.join("table-path.yml")),
        ],
        &[],
        &["--catalog-conflict-treatment", "sql"],
    );
    for case in ["removed", "stale", "path"] {
        assert_eq!(output[case]["exitCode"], 1, "{case}: {}", output[case]);
    }
    assert_eq!(output["replaced"]["exitCode"], 0);
    let table_path = output["table-path"]["report"]["rules"].as_array().unwrap();
    assert_eq!(table_path.len(), 2, "{table_path:?}");
    assert!(table_path
        .iter()
        .any(|finding| finding["target"] == "table:public.labels"));
    let removed = output["removed"]["report"]["rules"].as_array().unwrap();
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0]["target"], "table:public.items");
    let path = output["path"]["report"]["rules"].as_array().unwrap();
    assert_eq!(path.len(), 4, "{path:?}");
    for target in [
        "unanalyzable",
        "column:public.items.stable",
        "column:archive.items.id",
        "column:public.labels.id",
    ] {
        assert!(
            path.iter().any(|finding| finding["target"] == target),
            "{path:?}"
        );
    }
}

#[test]
fn comment_bindings_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("comment-bindings");
    let cases = [
        "role",
        "qualified",
        "later",
        "truncated",
        "overwrite",
        "other",
        "temp",
        "temp-public",
        "temp-direct",
        "copies",
        "unseen",
        "separate",
        "temp-unseen",
        "temp-away",
        "cleanup-role",
        "cleanup-temp",
        "fresh",
        "fresh-temp",
        "guarded",
        "prior",
    ]
    .map(|name| {
        let dir = if name == "separate" {
            root.with_file_name("comment-suppression")
        } else {
            root.clone()
        };
        let config = dir.join(format!("{name}.yml"));
        (name, dir, config)
    });
    let output = assert_saved_fixture_report("comment_bindings", &cases, &[], &[]);
    for case in ["qualified", "later", "overwrite", "temp-away"] {
        assert_eq!(output[case]["exitCode"], 0, "{case}: {}", output[case]);
    }
    for case in ["cleanup-role", "cleanup-temp", "fresh", "fresh-temp"] {
        assert_eq!(output[case]["exitCode"], 0, "{case}: {}", output[case]);
    }
    // Direct procedural DDL has its own parse gap. Neither COMMENT adds another.
    let direct = output["temp-direct"]["report"]["rules"].as_array().unwrap();
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0]["line"], 5);
    assert_eq!(direct[0]["target"], "unanalyzable");
    let findings = output["temp"]["report"]["rules"].as_array().unwrap();
    for target in ["table:items", "column:items.id"] {
        assert!(
            findings.iter().any(|finding| finding["target"] == target),
            "{findings:?}"
        );
    }
    let copies = output["copies"]["report"]["rules"].as_array().unwrap();
    for target in ["column:inherited.id", "column:excluded.id"] {
        assert!(copies.iter().any(|finding| finding["target"] == target));
    }
    for line in [7, 8] {
        assert!(copies.iter().any(|finding| finding["line"] == line));
    }
    for (case, lines) in [
        ("separate", vec![5]),
        ("guarded", vec![2, 3]),
        ("prior", vec![2, 3]),
        ("unseen", vec![2, 3, 6, 7]),
        ("temp-unseen", vec![8, 9]),
    ] {
        let findings = output[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), lines.len(), "{case}: {findings:?}");
        for line in lines {
            assert!(findings.iter().any(|finding| finding["line"] == line));
        }
    }
    for case in ["role", "truncated", "other", "temp-public"] {
        let findings = output[case]["report"]["rules"].as_array().unwrap();
        assert!(!findings.is_empty(), "{case}");
        assert!(
            findings
                .iter()
                .all(|finding| finding["target"] == "unanalyzable"),
            "{case}: {findings:?}"
        );
    }
}
