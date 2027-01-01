use super::*;
use crate::postgres::check_analysis;
use no_mistakes_core::codebase::{check_facts::CheckFactPlan, rules::source_store_for_files};
use std::path::PathBuf;

#[test]
fn baseline_ratchet_keeps_selected_sql_read_failures_incomplete() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline/current");
    let unavailable = root.join("db/unavailable.sql");
    let mut facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.files = vec![root.join("db/broken.sql"), unavailable.clone()];
        __s
    };
    let sources = source_store_for_files(&facts.files);
    let rule = serde_yaml::from_str("rule: postgres-lock-reason\nscope: repository\n").unwrap();
    let includes = vec!["db/*.sql".to_string()];
    let scope = no_mistakes_core::codebase::postgres_analysis::scans::NativeSqlRatchetScope::new(
        "postgres-lock-reason",
        &includes,
        &root,
        &Default::default(),
        &rule,
    )
    .unwrap();
    let plan = CheckFactPlan {
        baseline_ratchet: true,
        postgres_schema: true,
        postgres_dml: true,
        postgres_sql_include: includes,
        postgres_native_ratchet_scopes: std::sync::Arc::new(vec![scope]),
        ..Default::default()
    };
    facts.postgres_payload = check_analysis::prepare(&root, &sources, &plan, &facts);
    let failures = input_failures(&facts);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].file.as_ref(), Some(&unavailable));
    assert!(failures[0]
        .message
        .contains("failed to collect PostgreSQL facts"));
}

#[test]
fn prepare_handles_empty_tokens_and_sql_comment_exemptions() {
    let empty_fail = prepare("", &[], true);
    assert!(empty_fail.statements.is_empty());

    let source = "-- no-mistakes-unanalyzable: migration syntax\nSELECT FROM ; SELECT FROM ;\nSELECT 1; SELECT FROM ; -- no-mistakes-unanalyzable: inline\n/* -- no-mistakes-unanalyzable: block */\n-- plain comment\n";
    let tokens = no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(source);
    let prepared = prepare(source, &tokens, true);
    let resolved =
        copied_columns::resolve_reasons(&prepared, [(2, 1), (2, 15), (3, 11)].into_iter());
    assert_eq!(
        resolved.get(&(2, 1)).map(String::as_str),
        Some("migration syntax")
    );
    assert_eq!(resolved.get(&(2, 15)), None);
    assert_eq!(resolved.get(&(3, 1)), None);
    assert_eq!(resolved.get(&(3, 11)).map(String::as_str), Some("inline"));
    assert!(!resolved.keys().any(|(line, _)| *line >= 4));
}

#[test]
fn collect_ignores_unscoped_files_and_err_entries() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline/current");
    let skipped = root.join("db/skipped.sql");
    let failed = root.join("db/missing.sql");
    let err = std::sync::Arc::new(crate::postgres::prepared::PreparationError {
        message: "read err".into(),
        source_kind: Some(std::io::ErrorKind::NotFound),
    });
    let mut prepared = crate::postgres::prepared::PreparedPostgresFacts::default();
    prepared.schema.insert(skipped.clone(), Err(err.clone()));
    prepared.schema.insert(failed.clone(), Err(err.clone()));
    prepared.statements.insert(skipped, Err(err.clone()));
    prepared.statements.insert(failed.clone(), Err(err));
    prepared
        .ratchet_native_files
        .insert(failed, prepare("", &[], false));
    let facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.postgres_payload = crate::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload();
        __s
    };
    assert!(collect(&root, &facts).is_empty());
}

#[test]
fn collect_reports_copied_column_like_gaps_with_and_without_allowance() {
    let copied = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-generated-column-predicates/fixture/copied-generated/sql/schema.sql");
    let allowed = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-generated-column-predicates/fixture/copied-generated-allowed/sql/schema.sql");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = vec![copied.clone(), allowed.clone()];
    let sources = source_store_for_files(&files);
    let rule =
        serde_yaml::from_str("rule: postgres-generated-column-predicates\nscope: repository\n")
            .unwrap();
    let includes = vec!["**/*.sql".to_string()];
    let scope = no_mistakes_core::codebase::postgres_analysis::scans::NativeSqlRatchetScope::new(
        "postgres-generated-column-predicates",
        &includes,
        &root,
        &Default::default(),
        &rule,
    )
    .unwrap();
    let plan = CheckFactPlan {
        baseline_ratchet: true,
        postgres_schema: true,
        postgres_sql_include: includes,
        postgres_native_ratchet_scopes: std::sync::Arc::new(vec![scope]),
        ..Default::default()
    };
    let mut facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.files = files;
        __s
    };
    facts.postgres_payload = check_analysis::prepare(&root, &sources, &plan, &facts);
    let sites = collect(&root, &facts);
    let unallowed = sites
        .iter()
        .find(|site| site.file.ends_with("copied-generated/sql/schema.sql"))
        .expect("copied-column LIKE statement should be collected");
    assert_eq!(unallowed.line, 5);
    assert_eq!(unallowed.exemption, None);
    let exempted = sites
        .iter()
        .find(|site| {
            site.file
                .ends_with("copied-generated-allowed/sql/schema.sql")
        })
        .expect("exempted copied-column LIKE statement should be collected");
    assert_eq!(exempted.line, 5);
    assert_eq!(
        exempted.exemption.as_deref(),
        Some("copied columns checked manually")
    );

    let same_line = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-generated-column-predicates/fixture/same-line-like.sql",
    );
    let same_files = vec![same_line];
    let mut same_facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.files = same_files.clone();
        __s
    };
    let same_sources = source_store_for_files(&same_files);
    same_facts.postgres_payload = check_analysis::prepare(&root, &same_sources, &plan, &same_facts);
    let same_sites = collect(&root, &same_facts);
    let line2: Vec<_> = same_sites.iter().filter(|s| s.line == 2).collect();
    assert_eq!(same_sites.iter().filter(|s| s.line == 1).count(), 1);
    assert_eq!(line2.len(), 2);
    assert_ne!(line2[0].fingerprint, line2[1].fingerprint);
}

#[test]
fn collect_skips_copied_column_like_gaps_without_generated_column_rule() {
    let copied = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-generated-column-predicates/fixture/copied-generated/sql/schema.sql");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = vec![copied.clone()];
    let sources = source_store_for_files(&files);
    let rule = serde_yaml::from_str("rule: postgres-lock-reason\nscope: repository\n").unwrap();
    let includes = vec!["**/*.sql".to_string()];
    let scope = no_mistakes_core::codebase::postgres_analysis::scans::NativeSqlRatchetScope::new(
        "postgres-lock-reason",
        &includes,
        &root,
        &Default::default(),
        &rule,
    )
    .unwrap();
    let plan = CheckFactPlan {
        baseline_ratchet: true,
        postgres_schema: true,
        postgres_dml: true,
        postgres_sql_include: includes,
        postgres_native_ratchet_scopes: std::sync::Arc::new(vec![scope]),
        ..Default::default()
    };
    let mut facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.files = files;
        __s
    };
    facts.postgres_payload = check_analysis::prepare(&root, &sources, &plan, &facts);
    let prepared = facts
        .postgres()
        .ratchet_native_files
        .get(&copied)
        .expect("non-ddl-only rule should prepare native ratchet entry");
    assert!(!prepared.ddl_only);
    assert!(!prepared.check_copied_columns);
    assert!(collect(&root, &facts).is_empty());
}
