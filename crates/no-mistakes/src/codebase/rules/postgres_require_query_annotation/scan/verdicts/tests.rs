use crate::codebase::postgres::SqlVerdictStatus;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn truncated_variant_ledger_uses_prepared_prefix_and_unknown_policy() {
    use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    use crate::codebase::postgres::{EmbeddedSqlKind, EmbeddedSqlOptions};
    use crate::codebase::rules::postgres_require_query_annotation::{Options, UnanalyzableSql};
    use crate::codebase::ts_resolver::normalize_path;

    let path = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres-facts/embedded/variants-truncated-verdict.ts"),
    );
    let root = path.parent().unwrap();
    let profile = EmbeddedSqlOptions::configured("@bench/db", &["read".into()]);
    for policy in [
        UnanalyzableSql::Report,
        UnanalyzableSql::Advise,
        UnanalyzableSql::Ignore,
    ] {
        let mut facts = collect_check_facts(
            root,
            vec![path.clone()],
            CheckFactPlan {
                embedded_sql: true,
                embedded_sql_options: vec![profile.clone()],
                query_annotation: true,
                query_annotation_options: Some(vec![profile.clone()]),
                ..Default::default()
            },
        );
        let file = Arc::get_mut(facts.ts.get_mut(&path).unwrap())
            .expect("fixture facts have one request owner");
        let embedded = file.postgres().embedded_sql[0].1.clone();
        assert_eq!(embedded.calls.len(), 3);
        assert!(embedded.calls.iter().all(|call| call.variants_truncated()));
        let prefixes = [None, Some("/* fixed */ SELECT 2".to_string()), None];
        for ((call, span), prefix) in embedded
            .calls
            .iter()
            .zip(&embedded.call_spans)
            .zip(prefixes)
        {
            // Truncated alternatives retain their source classification; the
            // composition diagnostic owns their unconditional advisory.
            assert_eq!(call.kind, EmbeddedSqlKind::Dynamic);
            file.postgres_mut().query_annotation[0]
                .1
                .calls
                .insert(*span, prefix);
        }
        facts.enable_sql_verdicts();
        let options =
            crate::codebase::rules::postgres_require_query_annotation::compile_options(&Options {
                import_specifier: "@bench/db".into(),
                executor_names: vec!["read".into()],
                unanalyzable_sql: policy,
                ..Default::default()
            })
            .unwrap();
        super::record(
            "variants-truncated-verdict.ts",
            &embedded,
            &options,
            &facts,
            &Default::default(),
            &facts,
            &path,
        );
        let rows = facts.sql_verdicts();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].status, SqlVerdictStatus::Abstain);
        // Per-call ledger rows do not duplicate composition diagnostics.
        assert!(!rows[0].advisory);
        assert_eq!(rows[0].evidence, None);
        assert!(rows[0]
            .residual_reasons
            .contains(&"sql-variants-truncated".into()));
        assert_eq!(rows[1].status, SqlVerdictStatus::ProvenClear);
        assert_eq!(
            rows[1].evidence,
            Some(crate::codebase::postgres::SqlEvidenceKind::VerifiedPrefix)
        );
        assert!(!rows[1].advisory);
        assert_eq!(rows[2].status, SqlVerdictStatus::Violation);
        assert_eq!(
            rows[2].evidence,
            Some(crate::codebase::postgres::SqlEvidenceKind::VerifiedPrefix)
        );
        assert!(!rows[2].advisory);
    }
}
