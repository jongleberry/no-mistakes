use crate::parse::prepare_postgres_tokens;
use sqlparser::tokenizer::Token;

#[test]
fn same_inventory_preserves_postgres_operators_and_non_unicode_u_operands() {
    let sql = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres-facts/source/unicode-token-controls.sql"),
    )
    .unwrap();
    let prepared = prepare_postgres_tokens(&sql);
    assert!(prepared.lexical_error.is_none());
    let tokens = &prepared.tokens;
    assert!(tokens.iter().any(|t| t.token == Token::Question));
    assert!(tokens.iter().any(|t| t.token == Token::TwoWayArrow));
    assert_eq!(
        tokens.iter().filter(|t| matches!(&t.token, Token::Word(word) if word.quote_style.is_none() && word.value == "u")).count(),
        2
    );
    assert!(tokens.iter().any(|t| matches!(&t.token, Token::Word(word) if word.quote_style == Some('"') && word.value == "U")));
    let unicode: Vec<_> = tokens
        .iter()
        .filter_map(|t| match &t.token {
            Token::UnicodeStringLiteral(value) => Some(value.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(unicode, ["data"]);
    let report = crate::source::parse_postgres_source(&crate::source::PostgresSqlSource {
        sql,
        file_name: Some("unicode-token-controls.sql".into()),
    });
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(report.statements.len(), 1);
}

#[test]
fn shared_inventory_combines_unicode_fragments_before_decoding() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/regress-utilities/unicode-recovery-edges.sql"
    );
    let prepared = prepare_postgres_tokens(sql);
    let unicode = prepared
        .tokens
        .iter()
        .find(|token| matches!(token.token, Token::UnicodeStringLiteral(_)))
        .unwrap();
    assert_eq!(unicode.token, Token::UnicodeStringLiteral("AB".into()));
    assert_eq!(unicode.span.end.line, 2);
    assert_eq!(unicode.span.end.column, 18);

    let report = crate::source::parse_postgres_source(&crate::source::PostgresSqlSource {
        sql: sql.into(),
        file_name: Some("unicode-recovery-edges.sql".into()),
    });
    assert!(
        matches!(
            report.statements.first().map(|stmt| &stmt.facts),
            Some(crate::source::PostgresSqlStatementKind::Select { .. })
        ),
        "{report:#?}"
    );
    assert_eq!(report.statements[0].span.start.line, 1);
    assert_eq!(report.statements[0].span.end.line, 2);

    let trailing = crate::source::parse_postgres_source(&crate::source::PostgresSqlSource {
        sql: "SELECT U&'!0041' UESCAPE '!'".into(),
        file_name: None,
    });
    assert!(trailing.diagnostics.is_empty(), "{trailing:#?}");
    assert_eq!(trailing.statements[0].sql, "SELECT U&'!0041' UESCAPE '!'");
}

#[test]
fn malformed_uescape_clause_keeps_diagnostics_and_spans() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/regress-utilities/unicode-malformed-uescape.sql"
    );
    for (idx, line) in sql.lines().enumerate() {
        let report = crate::source::parse_postgres_source(&crate::source::PostgresSqlSource {
            sql: line.into(),
            file_name: Some("unicode-malformed-uescape.sql".into()),
        });
        assert!(
            !report.diagnostics.is_empty(),
            "line {}: {report:#?}",
            idx + 1
        );
        assert_eq!(
            report.diagnostics[0].span.as_ref().unwrap().start.line,
            1,
            "line {}",
            idx + 1
        );
        assert!(
            report.statements.is_empty(),
            "line {}: {report:#?}",
            idx + 1
        );
    }
}
