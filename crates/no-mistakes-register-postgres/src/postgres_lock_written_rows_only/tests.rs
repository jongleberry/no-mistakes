use super::*;

mod binding_control_flow;
mod catalog_errors;
mod catalog_reconciliation;
mod ddl;
mod executor_selection;
mod flow_coverage;
mod four_joined_aliases;
mod helper_completion;
mod helper_projection;
mod helper_shapes;
mod helper_sql_proof;
mod helper_summary_boundaries;
mod helpers;
mod nested_query;
mod phase_two_sql;
mod placeholder_provenance;
mod proof;
mod returning_commit;
mod sql_forms;
mod trigger_composite;
mod trigger_replication_role;
mod trigger_writes;

fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    check_with_files(root, config, &[root.join("src/query.ts")])
}
fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-lock-written-rows-only/fixture")
            .join(name),
    )
}
fn config() -> NoMistakesConfig {
    serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-written-rows-only/configs/checks-fail.yml"
    )))
    .unwrap()
}
#[test]
fn reports_each_phase_one_lock_policy() {
    for (case, target) in [
        ("row-unwritten", CHECKS[0]),
        ("row-key-mismatch", CHECKS[0]),
        ("table-lock", CHECKS[1]),
        ("constant-advisory", CHECKS[2]),
        ("outside-transaction", CHECKS[3]),
    ] {
        let findings = check(&fixture(case), &config()).unwrap();
        assert!(
            findings
                .iter()
                .any(|finding| finding.target.as_deref() == Some(target)),
            "{case}: {findings:?}"
        );
    }
}
#[test]
fn accepts_written_rows_and_keyed_advisory_locks() {
    for case in ["row-written", "keyed-advisory"] {
        assert!(
            check(&fixture(case), &config()).unwrap().is_empty(),
            "{case}"
        );
    }
}
#[test]
fn validates_accounting_options() {
    for yaml in [
        "allow: [{relation: items}]",
        "allow: [{reason: empty}]",
        "writeSets: [{file: src.ts}]",
        "checks: {unknown: fail}",
        "executorOptions: [{name: ' '}]",
    ] {
        let options: Options = serde_yaml::from_str(yaml).unwrap();
        assert!(compile(&options).is_err(), "{yaml}");
    }
}
#[test]
fn lock_reason_markers_keep_the_default_and_add_configured_markers() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"version: 2
rules:
  - rule: postgres-lock-reason
    scope: repository
    options:
      importSpecifier: "@example/db"
      marker: because-lock
      helpers: [documentedLock, write.documentedLock]
"#,
    )
    .unwrap();
    assert_eq!(
        configured_lock_reason_markers(&config),
        ["because-lock", "lock-reason"]
    );
    assert_eq!(
        configured_lock_reason_helpers(&config),
        BTreeSet::from([
            "documentedLock".to_string(),
            "write.documentedLock".to_string()
        ])
    );
}

#[test]
fn lock_reason_markers_survive_the_rule_being_marked_handled() {
    let mut config: NoMistakesConfig = serde_yaml::from_str(
        r#"version: 2
rules:
  - rule: postgres-lock-reason
    scope: repository
    options:
      importSpecifier: "@example/db"
      marker: because-lock
      helpers: [documentedLock]
"#,
    )
    .unwrap();
    for rule in &mut config.rules {
        rule.enabled = false;
    }
    assert_eq!(
        configured_lock_reason_markers(&config),
        ["because-lock", "lock-reason"]
    );
    assert_eq!(
        configured_lock_reason_helpers(&config),
        BTreeSet::from(["documentedLock".to_string()])
    );
}

#[test]
fn annotation_claims_lock_runs_via_standalone_check_with_files() {
    let root = fixture("annotation-claims-lock");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let findings = check_with_files(
        &root,
        &config,
        &[root.join("src/query.ts"), root.join("src/helper.ts")],
    )
    .unwrap();
    let mut lines: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    lines.sort_unstable();
    assert!(lines.contains(&("src/query.ts", 16, Some("annotation-claims-lock"))));
    assert!(lines.contains(&("src/helper.ts", 5, Some("annotation-claims-lock"))));
    assert!(lines.contains(&("src/query.ts", 79, Some("annotation-claims-lock"))));
}

#[test]
fn lock_catalog_predicates_match() {
    use no_mistakes_core::codebase::rules::postgres_hooks::CORE_RULES;

    let root = fixture("row-unwritten");
    let files = [root.join("src/query.ts")];
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-written-rows-only/configs/disabled.yml"
    )))
    .unwrap();
    let mut rule = config.rules[0].clone();
    rule.options["schemaCatalogPath"] = "schema.json".into();
    let verify = |rule: &no_mistakes_core::config::v2::schema::RuleDef, expected, case: &str| {
        for (name, hooks) in [("registered", &crate::RULES), ("core", &CORE_RULES)] {
            let schema =
                (hooks.lock_written_rows_only_requires_catalog)(&root, &config, rule, &files)
                    .unwrap();
            let migrations = (hooks.lock_written_rows_only_uses_migration_evidence)(
                &root, &config, rule, &files,
            )
            .unwrap();
            assert_eq!((schema, migrations), (expected, expected), "{name}: {case}");
        }
    };
    verify(&rule, false, "defaults ignored, opt-ins absent");
    for check in CHECKS {
        rule.options["checks"][check] = "ignore".into();
    }
    verify(&rule, false, "all ignored");
    for check in CHECKS {
        rule.options["checks"][check] = "advise".into();
        verify(&rule, check != TRIGGER_LOCK, check);
        rule.options["checks"][check] = "ignore".into();
    }
}
