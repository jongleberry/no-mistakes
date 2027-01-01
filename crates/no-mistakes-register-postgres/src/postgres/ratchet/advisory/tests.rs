use super::*;
use crate::postgres::prepared::PreparedPostgresFacts;
use crate::postgres::verdict::SqlVerdictStatus;
use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use std::path::PathBuf;
use std::sync::Arc;

fn ts_facts_with_calls(
    calls: &[((u32, u32), &str)],
) -> Arc<no_mistakes_core::codebase::check_facts::CheckFileFacts> {
    let mut pg = crate::postgres::check_analysis::file::PostgresFileFacts::default();
    for &(span, digest) in calls {
        pg.ratchet_calls.calls.insert(span, digest.to_string());
    }
    Arc::new({
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
        __s.postgres_file = pg.into_payload();
        __s
    })
}

fn verdict(profile: &EmbeddedSqlOptions, file: &str, span: (u32, u32)) -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: profile.clone(),
        rule: "postgres-no-offset".to_string(),
        application: None,
        subcheck: "offset".to_string(),
        file: file.to_string(),
        span,
        status: SqlVerdictStatus::Violation,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: Vec::new(),
    }
}

#[test]
fn advisory_digest_prefers_native_backslash_identity_before_portable_fallback() {
    let root = PathBuf::from("/repo");
    let ts_path = root.join("src/query.ts");
    let py_path = root.join("src/query.py");
    let profile = EmbeddedSqlOptions {
        import_specifier: "psycopg".to_string(),
        executor_names: vec!["execute".to_string()],
        ..Default::default()
    };

    let mut prepared = PreparedPostgresFacts::default();
    prepared.non_ts_embedded.insert(
        (py_path.clone(), profile.clone()),
        Arc::new(EmbeddedSqlFileFacts {
            path: py_path,
            call_spans: vec![(10, 40)],
            calls: vec![EmbeddedSqlCall {
                callee: "execute".to_string(),
                line: 2,
                execution_range: (10, 40),
                sql_text: Some("SELECT id FROM items OFFSET 5".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        }),
    );

    let mut facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.postgres_payload = crate::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload();
        __s
    };
    facts.ts.insert(
        ts_path,
        ts_facts_with_calls(&[((10, 40), "ts-call-digest")]),
    );

    let ts_expected = advisory_digest(&root, &facts, &verdict(&profile, "src/query.ts", (10, 40)));
    assert!(ts_expected.is_some());
    assert_eq!(
        advisory_digest(&root, &facts, &verdict(&profile, r"src\query.ts", (10, 40))),
        ts_expected
    );

    let py_expected = advisory_digest(&root, &facts, &verdict(&profile, "src/query.py", (10, 40)));
    assert!(py_expected.is_some());
    assert_eq!(
        advisory_digest(&root, &facts, &verdict(&profile, r"src\query.py", (10, 40))),
        py_expected
    );

    let literal_backslash =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join(r"src/query\daily.ts"));
    let nested_slash =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join("src/query/daily.ts"));
    if literal_backslash != nested_slash {
        facts.ts.insert(
            literal_backslash,
            ts_facts_with_calls(&[((10, 40), "literal-backslash-digest")]),
        );
        facts.ts.insert(
            nested_slash,
            ts_facts_with_calls(&[
                ((10, 40), "nested-slash-digest"),
                ((50, 70), "nested-only-span-digest"),
            ]),
        );
        let lit_digest = advisory_digest(
            &root,
            &facts,
            &verdict(&profile, r"src/query\daily.ts", (10, 40)),
        );
        let nested_digest = advisory_digest(
            &root,
            &facts,
            &verdict(&profile, "src/query/daily.ts", (10, 40)),
        );
        assert!(lit_digest.is_some());
        assert!(nested_digest.is_some());
        assert_ne!(lit_digest, nested_digest);
        // Selecting the file by identity before span matching keeps an unmatched
        // span on the literal-backslash file from switching to `src/query/daily.ts`.
        assert!(advisory_digest(
            &root,
            &facts,
            &verdict(&profile, r"src/query\daily.ts", (50, 70)),
        )
        .is_none());
    }
}
