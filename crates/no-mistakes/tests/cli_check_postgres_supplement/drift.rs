use super::fixture;
use std::process::Command;

#[test]
fn postgres_supplement_index_predicate_literal_casts_are_not_conflicts() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_index_predicate_literal_casts",
        &[
            (
                "literal_cast",
                root.clone(),
                root.join("predicate-cast.yml"),
            ),
            (
                "control",
                root.clone(),
                root.join("predicate-cast-control.yml"),
            ),
        ],
        &[],
        &[],
    );
    let report = &reports["literal_cast"]["report"];
    assert_eq!(report["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(report["rules"].as_array().unwrap().len(), 0);
    let control = &reports["control"]["report"];
    assert!(control["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning
            .as_str()
            .unwrap()
            .contains("catalog conflict index:public.invoices.open_invoices_idx")));
}

#[test]
fn postgres_supplement_index_predicate_cast_type_drift_is_a_conflict() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_index_predicate_cast_type_drift",
        &[(
            "type_drift",
            root.clone(),
            root.join("predicate-cast-type-drift.yml"),
        )],
        &[],
        &["--catalog-conflicts", "error"],
    );
    let result = &reports["type_drift"];
    assert_eq!(result["exitCode"], 1);
    let conflicts = result["report"]["incomplete"][0]["message"]
        .as_str()
        .unwrap();
    assert!(conflicts.contains(
        "Error: PostgreSQL catalog conflict index:public.measurements.explicit_cast_idx"
    ));
    assert!(conflicts.contains(
        "Error: PostgreSQL catalog conflict index:public.measurements.untyped_literal_idx"
    ));
    assert!(!conflicts.contains("matching_casts_idx"));
}

#[test]
fn postgres_supplement_index_predicate_reprint_evidence_check_json_snapshot() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_index_predicate_reprint_evidence",
        &[
            (
                "matching",
                root.clone(),
                root.join("predicate-cast-reprints.yml"),
            ),
            (
                "enum_schema_drift",
                root.clone(),
                root.join("predicate-cast-reprints-enum-drift.yml"),
            ),
        ],
        &[],
        &["--catalog-conflicts", "error"],
    );
    assert_eq!(reports["matching"]["exitCode"], 0);
    assert_eq!(
        reports["matching"]["report"]["warnings"],
        serde_json::json!([])
    );
    assert_eq!(reports["enum_schema_drift"]["exitCode"], 1);
    let conflicts = reports["enum_schema_drift"]["report"]["incomplete"][0]["message"]
        .as_str()
        .unwrap();
    assert!(conflicts.contains("column:public.predicate_events.state (dataType)"));
    assert!(conflicts.contains("index:public.predicate_events.open_events_idx (structure)"));
    assert!(!conflicts.contains("recent_events_idx"));
    assert!(!conflicts.contains("recent_materialized_events_idx"));
}

#[test]
fn postgres_supplement_lagging_catalog_preserves_catalogued_findings() {
    let root = fixture();
    let cases = [
        ("baseline", root.clone(), root.join("lagging-baseline.yml")),
        (
            "lagging_sql",
            root.clone(),
            root.join("lagging-catalog.yml"),
        ),
        (
            "lagging_opaque",
            root.clone(),
            root.join("lagging-catalog-opaque.yml"),
        ),
    ];
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_lagging_catalog",
        &cases,
        &[],
        &[],
    );
    for name in ["baseline", "lagging_sql", "lagging_opaque"] {
        let report = &reports[name];
        assert_eq!(report["exitCode"], 1, "{name}: {report}");
        let rules = report["report"]["rules"].as_array().unwrap();
        assert!(
            rules.iter().any(|finding| {
                finding["rule"] == "postgres-table-shape" && finding["target"] == "table:accounts"
            }),
            "{name}: {rules:?}"
        );
        assert!(
            rules.iter().any(|finding| {
                finding["rule"] == "postgres-required-comments"
                    && finding["target"] == "table:accounts"
            }),
            "{name}: {rules:?}"
        );
    }

    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("lagging-catalog.yml"))
        .args(["--catalog-conflict-treatment", "skip", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let skip_report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = skip_report["rules"].as_array().unwrap();
    assert!(rules.iter().any(|f| f["rule"] == "postgres-table-shape"));
    assert!(rules
        .iter()
        .any(|f| f["rule"] == "postgres-required-comments"));
}

#[test]
fn postgres_supplement_default_only_drift_keeps_migration_evidence() {
    let root = fixture();
    let config = root.join("default-only-drift.yml");
    for treatment in [None, Some("database"), Some("skip")] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        cmd.args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config);
        if let Some(treatment) = treatment {
            cmd.args(["--catalog-conflict-treatment", treatment]);
        }
        let output = cmd.args(["--format", "json"]).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let rules = report["rules"].as_array().unwrap();
        assert!(rules.is_empty(), "{report}");
        assert!(
            report["warnings"].as_array().unwrap().iter().any(|w| {
                let msg = w.as_str().unwrap_or("");
                msg.contains("table:public.events") && msg.contains("defaultOnly")
            }),
            "{report}"
        );
    }
}

#[test]
fn postgres_supplement_index_predicate_aliases_check_json_snapshot() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_index_predicate_aliases",
        &[
            (
                "membership",
                root.clone(),
                root.join("predicate-membership.yml"),
            ),
            (
                "late-operator",
                root.clone(),
                root.join("predicate-late-operator.yml"),
            ),
            ("fresh", root.clone(), root.join("predicate-fresh.yml")),
            ("aliases", root.clone(), root.join("predicate-alias.yml")),
            ("shadow", root.clone(), root.join("predicate-shadow.yml")),
            (
                "overload",
                root.clone(),
                root.join("predicate-overload.yml"),
            ),
        ],
        &[],
        &["--catalog-conflicts", "error"],
    );
    assert!(!reports["aliases"].to_string().contains("catalog conflict"));
    assert!(reports["overload"].to_string().contains("contact_status"));
}

#[test]
fn postgres_supplement_quoted_operators_check_json_snapshot() {
    let root = fixture();
    let cases = [
        "quoted-ops",
        "quoted-public",
        "quoted-escaped",
        "quoted-adjacent",
        "quoted-lookalike",
        "quoted-shadow",
        "quoted-case",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_quoted_operators",
        &cases,
        &[],
        &["--catalog-conflicts", "error"],
    );
    for name in [
        "quoted-ops",
        "quoted-public",
        "quoted-escaped",
        "quoted-adjacent",
    ] {
        assert_eq!(reports[name]["exitCode"], 0, "{name}");
    }
    for name in ["quoted-shadow", "quoted-case", "quoted-lookalike"] {
        let report = reports[name].to_string();
        assert!(report.contains("constraint:public.orders.paid "), "{name}");
        assert!(report.contains("index:public.orders.paid_idx "), "{name}");
    }
}

#[test]
fn postgres_supplement_operator_history_check_json_snapshot() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_operator_history",
        &[
            ("history", root.clone(), root.join("operator-history.yml")),
            ("unknown", root.clone(), root.join("operator-unknown.yml")),
        ],
        &[],
        &["--catalog-conflicts", "error"],
    );
    let report = reports["history"].to_string();
    let unknown = reports["unknown"].to_string();
    for name in ["early", "late", "paid_idx"] {
        assert!(
            unknown.contains(&format!("public.orders.{name} (")),
            "{name}"
        );
        assert!(
            !report.contains(&format!("public.orders.{name} (")),
            "{name}"
        );
    }
    for name in [
        "missing_owner",
        "missing_idx",
        "shadowed",
        "shadowed_idx",
        "different",
        "different_idx",
        "stale",
    ] {
        assert!(
            report.contains(&format!("public.orders.{name} (")),
            "{name}"
        );
    }
}

#[test]
fn postgres_supplement_operator_drift_check_json_snapshot() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_operator_drift",
        &[
            ("indexes", root.clone(), root.join("operator-indexes.yml")),
            ("mixed", root.clone(), root.join("operator-mixed.yml")),
            ("schema", root.clone(), root.join("operator-schema.yml")),
            ("opaque", root.clone(), root.join("operator-opaque.yml")),
            ("rename", root.clone(), root.join("operator-rename.yml")),
            ("stock", root.clone(), root.join("operator-stock.yml")),
            ("external", root.clone(), root.join("operator-external.yml")),
            (
                "unverified",
                root.clone(),
                root.join("operator-unverified.yml"),
            ),
            ("dropped", root.clone(), root.join("operator-dropped.yml")),
            (
                "unknown",
                root.clone(),
                root.join("operator-cast-unknown.yml"),
            ),
            ("custom", root.clone(), root.join("operator-custom.yml")),
            ("prior", root.clone(), root.join("operator-prior.yml")),
        ],
        &[],
        &["--catalog-conflicts", "error"],
    );
    let indexes = &reports["indexes"]["report"];
    assert!(indexes["rules"].as_array().unwrap().is_empty());
    let conflicts = indexes["incomplete"].to_string();
    assert!(conflicts.contains("public.cloned.cloned_tenant_id_order_id_idx"));
    assert!(!conflicts.contains("public.sales."));
    assert!(!conflicts.contains("public.saved."));
    let mixed = reports["mixed"]["report"]["incomplete"].to_string();
    assert!(mixed.contains("public.sales.early"));
    assert!(mixed.contains("public.sales.wide"));
    assert!(!mixed.contains("public.sales.unrelated"));
    assert!(!mixed.contains("public.sales.late"));
    assert!(!mixed.contains("public.sales.narrow"));
    let prior = reports["prior"]["report"]["incomplete"].to_string();
    assert!(prior.contains("public.sales.unrelated"));
    assert!(prior.contains("public.sales.wide"));
    assert!(!prior.contains("public.sales.late"));
}

#[test]
fn postgres_supplement_operator_bound_check_json_snapshot() {
    let root = fixture();
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_operator_bound",
        &[("bound", root.clone(), root.join("operator-bound.yml"))],
        &[],
        &["--catalog-conflicts", "error"],
    );
    let rows = reports["bound"]["report"]["rules"].as_array().unwrap();
    let lines: Vec<_> = rows
        .iter()
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [1, 2]);
}

#[test]
fn postgres_supplement_text_proof_check_json_snapshot() {
    let root = fixture();
    super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_text_proof",
        &[
            ("text", root.clone(), root.join("text-proof.yml")),
            ("keys", root.clone(), root.join("keys.yml")),
            ("hidden", root.clone(), root.join("hidden.yml")),
            ("join-path", root.clone(), root.join("join-path.yml")),
            ("ownership", root.clone(), root.join("ownership.yml")),
        ],
        &[],
        &["--catalog-conflicts", "error"],
    );
}

#[test]
fn postgres_supplement_ordered_overloads_check_json_snapshot() {
    let root = fixture().join("ordered-overloads");
    let reports = super::super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_ordered_overloads",
        &[
            ("ordered", root.clone(), root.join("saved.yml")),
            ("preexisting", root.clone(), root.join("preexisting.yml")),
        ],
        &[],
        &["--catalog-conflicts", "error"],
    );
    assert!(
        reports["ordered"]["report"].get("incomplete").is_none(),
        "{reports}"
    );
    let conflicts = reports["preexisting"]["report"]["incomplete"].to_string();
    assert!(conflicts.contains("public.sales.early"), "{reports}");
    assert!(conflicts.contains("public.sales.wide"), "{reports}");
}
