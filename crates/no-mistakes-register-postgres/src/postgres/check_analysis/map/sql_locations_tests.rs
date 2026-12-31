use super::{resolve_verdict_path, CheckFactMap};
use crate::postgres::check_analysis::file::PostgresFileFacts;
use crate::postgres::sql_identifier_syntax::{Input, SqlCall};
use crate::postgres::verdict::{SqlRuleApplication, SqlVerdictStatus};
use crate::postgres::{EmbeddedSqlOptions, SqlObligationVerdict};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use std::path::PathBuf;
use std::sync::Arc;

fn file_with_low_call(
    profile: &EmbeddedSqlOptions,
    rule: &str,
    calls: Vec<((u32, u32), u32)>,
) -> Arc<CheckFileFacts> {
    let mut pg = PostgresFileFacts::default();
    pg.sql_identifier_syntax
        .low_applications
        .push((profile.clone(), rule.to_string(), 0));
    pg.sql_identifier_syntax.profiles.push((
        profile.clone(),
        calls
            .into_iter()
            .map(|(span, line)| SqlCall {
                span,
                line,
                input: Input::Unknown,
            })
            .collect(),
    ));
    Arc::new({
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
        __s.postgres_file = pg.into_payload();
        __s
    })
}

#[test]
fn low_sql_display_line_prefers_native_backslash_identity_before_portable_fallback() {
    let root = PathBuf::from("/repo");
    let profile = EmbeddedSqlOptions::configured("@example/db", &[]);
    let rule = "postgres-no-offset";
    let mut facts = CheckFactMap::default();
    let only_nested =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join("src/only.mts"));
    facts.ts.insert(
        only_nested.clone(),
        file_with_low_call(&profile, rule, vec![((10, 20), 19)]),
    );

    let mut verdict = SqlObligationVerdict {
        profile: profile.clone(),
        rule: rule.to_string(),
        application: Some(SqlRuleApplication {
            index: 0,
            name: None,
        }),
        subcheck: "offset".to_string(),
        file: r"src\only.mts".to_string(),
        span: (10, 20),
        status: SqlVerdictStatus::Violation,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: Vec::new(),
    };
    assert_eq!(resolve_verdict_path(&facts, &root, &verdict), only_nested);
    assert_eq!(
        facts.prepared_low_sql_display_line(&root, &verdict),
        Some(19)
    );

    let literal_backslash =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join(r"src/query\daily.mts"));
    let nested_slash =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join("src/query/daily.mts"));
    if literal_backslash != nested_slash {
        facts.ts.insert(
            literal_backslash,
            file_with_low_call(&profile, rule, vec![((10, 20), 7)]),
        );
        facts.ts.insert(
            nested_slash,
            file_with_low_call(&profile, rule, vec![((10, 20), 11), ((30, 40), 15)]),
        );
        verdict.file = r"src/query\daily.mts".to_string();
        assert_eq!(
            facts.prepared_low_sql_display_line(&root, &verdict),
            Some(7)
        );
        // Once the literal-backslash file is selected by identity, an unmatched
        // span must not switch over to `src/query/daily.mts`.
        verdict.span = (30, 40);
        assert_eq!(facts.prepared_low_sql_display_line(&root, &verdict), None);
    }
}
