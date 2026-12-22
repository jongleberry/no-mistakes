use super::super::{
    body, locations::Locations, procedural, PostgresSqlBodyEncoding, PostgresSqlProceduralBlock,
    PostgresSqlProceduralOccurrenceKind, PostgresSqlStatement, PostgresSqlStatementKind,
};
use super::{facts, fixture};
use sqlparser::tokenizer::Token;

#[test]
fn decoded_body_boundaries_reject_foreign_source_tokens() {
    for name in ["conditional.sql", "conditional-single-quoted.sql"] {
        let sql = fixture(name);
        let prepared = crate::parse::prepare_postgres_tokens(&sql);
        let token = prepared
            .tokens
            .iter()
            .find(|token| {
                matches!(
                    token.token,
                    Token::SingleQuotedString(_) | Token::DollarQuotedString(_)
                )
            })
            .unwrap();
        let locations = Locations::new(&sql);
        let span = locations.span(token.span).unwrap();
        let program = body::decode(&token.token, &span, &sql).unwrap();
        assert_eq!(program.offset(0), Some(program.start));
        assert_eq!(program.offset(program.sql.len()), Some(program.end));
        assert_eq!(program.offset(program.sql.len() + 1), None);
        let empty = fixture("empty.sql");
        assert!(body::decode(&token.token, &Locations::new(&empty).range(0, 0), &sql).is_err());
        assert!(body::decode(&token.token, &span, &empty).is_err());
        assert!(body::decode(&prepared.tokens[0].token, &span, &sql).is_err());
        assert!(body::decode(
            &Token::EscapedStringLiteral("BEGIN END".into()),
            &span,
            &sql
        )
        .is_err());
        if name == "conditional-single-quoted.sql" {
            // Parent-program tokens must not masquerade as tokens of its decoded child.
            let mut foreign = token.clone();
            assert!(procedural::relocate(&mut foreign, &locations, &locations, &program).is_err());
            let mut delimiter = prepared
                .tokens
                .iter()
                .rfind(|token| token.token == Token::SemiColon)
                .unwrap()
                .clone();
            assert!(
                procedural::relocate(&mut delimiter, &locations, &locations, &program).is_err()
            );
        }
    }
}
fn do_block(statement: &PostgresSqlStatement) -> &PostgresSqlProceduralBlock {
    let PostgresSqlStatementKind::DoBlock { block } = &statement.facts else {
        panic!("expected doBlock, got {:?}", statement.facts);
    };
    block
}

#[test]
fn decoded_body_covers_encodings_branches_repeats_unicode_and_dynamic_execute() {
    let sql = fixture("procedural-decoded-body.sql");
    let result = facts("procedural-decoded-body.sql");
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.statements.len(), 11);

    // 0: Top-level statement has no decoded_body.
    assert!(result.statements[0].decoded_body.is_none());

    // 1: Issue #8471 single-quoted body.
    let single = do_block(&result.statements[1]);
    assert!(single.complete, "{:?}", single.diagnostics);
    assert_eq!(single.body_encoding, PostgresSqlBodyEncoding::SingleQuoted);
    let stmt = &single.statements[0];
    assert_eq!(stmt.sql, "EXECUTE ''SELECT 1'';");
    assert_eq!(&sql[stmt.span.start.offset..stmt.span.end.offset], stmt.sql);
    let decoded = stmt
        .decoded_body
        .as_ref()
        .expect("single-quoted decoded_body");
    assert_eq!(decoded.sql, "EXECUTE 'SELECT 1';");
    assert_eq!(decoded.span.start.offset, 6);
    assert_eq!(decoded.span.end.offset, 25);
    assert_eq!(decoded.span.start.line, 1);
    assert_eq!(decoded.span.start.column, 7);
    let PostgresSqlStatementKind::LiteralExecute { execute } = &stmt.facts else {
        panic!("expected literalExecute");
    };
    assert_eq!(execute.decoded_sql, "SELECT 1");
    assert_eq!(
        &sql[execute.literal_span.start.offset..execute.literal_span.end.offset],
        "''SELECT 1''"
    );
    assert_eq!(execute.statements[0].sql, "SELECT 1");
    assert_eq!(execute.statements[0].span.start.offset, 0);
    assert_eq!(execute.statements[0].span.end.offset, 8);
    assert!(execute.statements[0].decoded_body.is_none());

    // 2: E-string body with backslash and doubled-quote escapes.
    let escaped = do_block(&result.statements[2]);
    assert!(escaped.complete, "{:?}", escaped.diagnostics);
    assert_eq!(
        escaped.body_encoding,
        PostgresSqlBodyEncoding::EscapedString
    );
    assert_eq!(escaped.statements.len(), 2);
    assert_eq!(escaped.statements[0].sql, r"EXECUTE \'SELECT 1\';");
    assert_eq!(
        &sql[escaped.statements[0].span.start.offset..escaped.statements[0].span.end.offset],
        escaped.statements[0].sql
    );
    let d0 = escaped.statements[0].decoded_body.as_ref().unwrap();
    assert_eq!(d0.sql, "EXECUTE 'SELECT 1';");
    assert_eq!(d0.span.start.line, 2);
    assert_eq!(d0.span.start.column, 1);
    assert_eq!(escaped.statements[1].sql, "EXECUTE ''SELECT 2'';");
    let d1 = escaped.statements[1].decoded_body.as_ref().unwrap();
    assert_eq!(d1.sql, "EXECUTE 'SELECT 2';");
    assert_eq!(d1.span.start.line, 3);
    assert_eq!(d1.span.start.column, 1);

    // 3: Dollar-quoted body.
    let dollar = do_block(&result.statements[3]);
    assert!(dollar.complete, "{:?}", dollar.diagnostics);
    assert_eq!(dollar.body_encoding, PostgresSqlBodyEncoding::DollarQuoted);
    let stmt = &dollar.statements[0];
    assert_eq!(stmt.sql, "EXECUTE 'SELECT 1';");
    let decoded = stmt.decoded_body.as_ref().unwrap();
    assert_eq!(decoded.sql, "EXECUTE 'SELECT 1';");
    assert_eq!(decoded.span.start.offset, 7);
    assert_eq!(decoded.span.end.offset, 26);

    // 4: Nested IF branches.
    let nested_if = do_block(&result.statements[4]);
    assert!(nested_if.complete, "{:?}", nested_if.diagnostics);
    let cond = &nested_if.statements[0];
    assert_eq!(
        cond.decoded_body.as_ref().unwrap().sql,
        "IF flag THEN EXECUTE 'SELECT 1'; IF inner_flag THEN EXECUTE 'SELECT 2'; ELSE EXECUTE 'SELECT 3'; END IF; END IF;"
    );
    let PostgresSqlStatementKind::Conditional { branches } = &cond.facts else {
        panic!("expected outer conditional");
    };
    assert_eq!(
        branches[0].statements[0].decoded_body.as_ref().unwrap().sql,
        "EXECUTE 'SELECT 1';"
    );
    let PostgresSqlStatementKind::Conditional { branches: inner } =
        &branches[0].statements[1].facts
    else {
        panic!("expected inner conditional");
    };
    assert_eq!(
        inner[0].statements[0].decoded_body.as_ref().unwrap().sql,
        "EXECUTE 'SELECT 2';"
    );
    assert_eq!(
        inner[1].statements[0].decoded_body.as_ref().unwrap().sql,
        "EXECUTE 'SELECT 3';"
    );

    // 5: Repeated identical command keeps distinct decoded-body spans.
    let repeated = do_block(&result.statements[5]);
    assert!(repeated.complete, "{:?}", repeated.diagnostics);
    let first = repeated.statements[0].decoded_body.as_ref().unwrap();
    let second = repeated.statements[1].decoded_body.as_ref().unwrap();
    assert_eq!(first.sql, "EXECUTE 'SELECT 1';");
    assert_eq!(second.sql, "EXECUTE 'SELECT 1';");
    assert!(first.span.end.offset < second.span.start.offset);

    // 6: Unicode before DO and before the statement inside the body.
    let unicode = do_block(&result.statements[6]);
    assert!(unicode.complete, "{:?}", unicode.diagnostics);
    let stmt = &unicode.statements[0];
    assert_eq!(&sql[stmt.span.start.offset..stmt.span.end.offset], stmt.sql);
    let decoded = stmt.decoded_body.as_ref().unwrap();
    assert_eq!(decoded.sql, "EXECUTE 'SELECT 1';");
    // "BEGIN /* Café */ " is 18 UTF-8 bytes (é is 2 bytes) and 17 Unicode scalars.
    assert_eq!(decoded.span.start.offset, 18);
    assert_eq!(decoded.span.start.column, 18);

    // 7 & 8: Dynamic EXECUTE stays unresolved (kind: other, complete: false, dynamicExecute).
    for (index, expected_decoded, encoding) in [
        (
            7,
            "EXECUTE format('SELECT %s', 1);",
            PostgresSqlBodyEncoding::SingleQuoted,
        ),
        (8, "EXECUTE v_sql;", PostgresSqlBodyEncoding::EscapedString),
    ] {
        let dynamic = do_block(&result.statements[index]);
        assert!(!dynamic.complete);
        assert_eq!(dynamic.body_encoding, encoding);
        assert_eq!(
            dynamic.occurrences[0].kind,
            PostgresSqlProceduralOccurrenceKind::DynamicExecute
        );
        assert!(matches!(
            dynamic.statements[0].facts,
            PostgresSqlStatementKind::Other
        ));
        assert_eq!(
            dynamic.statements[0].decoded_body.as_ref().unwrap().sql,
            expected_decoded
        );
    }

    // 9: Wrapper inside DO attaches decoded_body to both wrapper and child.
    let wrapped = do_block(&result.statements[9]);
    let PostgresSqlStatementKind::Wrapper { wrapper } = &wrapped.statements[0].facts else {
        panic!("expected wrapper");
    };
    assert_eq!(
        wrapped.statements[0].decoded_body.as_ref().unwrap().sql,
        "EXPLAIN SELECT 'a';"
    );
    assert_eq!(
        wrapper.statements[0].decoded_body.as_ref().unwrap().sql,
        "SELECT 'a'"
    );

    // 10: Nested DO keeps outer and inner decoded bodies separate.
    let outer = do_block(&result.statements[10]);
    assert_eq!(
        outer.statements[0].decoded_body.as_ref().unwrap().sql,
        "DO 'BEGIN EXECUTE ''SELECT 1''; END';"
    );
    let inner = do_block(&outer.statements[0]);
    assert_eq!(
        inner.statements[0].decoded_body.as_ref().unwrap().sql,
        "EXECUTE 'SELECT 1';"
    );
}

#[test]
fn unsupported_do_body_forms_fail_closed_with_diagnostics() {
    let result = facts("procedural-decoded-body-unsupported.sql");
    // U&'...', newline-continued literal, and invalid \xFF escape produce top-level diagnostics.
    assert_eq!(result.diagnostics.len(), 4, "{:?}", result.diagnostics);
    // Remaining valid statements: non-plpgsql DO (with block diagnostic) and SELECT 2.
    assert_eq!(result.statements.len(), 2);
    let non_plpgsql = do_block(&result.statements[0]);
    assert!(!non_plpgsql.complete);
    assert!(non_plpgsql.statements.is_empty());
    assert_eq!(non_plpgsql.diagnostics.len(), 1);
    assert!(result.statements[1].decoded_body.is_none());
}
