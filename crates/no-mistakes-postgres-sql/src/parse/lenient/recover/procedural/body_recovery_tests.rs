use crate::{migration::extract_migration_facts, parse_postgres_sql};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres-facts/source/ddl-compat/body-recovery")
            .join(name),
    )
    .unwrap()
}

#[test]
fn body_recovery_retains_strict_targets_escaped_dynamic_loops_and_locked_queries() {
    for wrapper in ["do", "function", "procedure"] {
        let sql = fixture(&format!("{wrapper}.sql"));
        let facts = extract_migration_facts(&sql);
        assert!(
            facts.unanalyzable_statements.is_empty(),
            "{wrapper}: {facts:#?}"
        );
        for (line, text) in sql
            .lines()
            .enumerate()
            .filter(|(_, text)| text.contains("abs(") && !text.contains("EXECUTE"))
        {
            assert!(
                facts
                    .function_calls
                    .iter()
                    .any(|call| call.name_parts == ["abs"]
                        && call.line == line + 1
                        && call.column == text.find("abs(").unwrap() + 1),
                "missing function at {}: {facts:#?}",
                line + 1
            );
        }
        assert_eq!(
            facts
                .function_calls
                .iter()
                .filter(|call| call.name_parts == ["abs"])
                .count(),
            7,
            "{facts:#?}"
        );
        let dynamic_line = sql
            .lines()
            .position(|line| line.contains("EXECUTE format"))
            .unwrap()
            + 1;
        assert!(
            facts
                .function_calls
                .iter()
                .any(|call| call.name_parts == ["abs"] && call.line == dynamic_line),
            "dynamic template lost its SQL function: {facts:#?}"
        );
        assert!(facts
            .tables
            .iter()
            .any(|table| table.table_name == "following_body_recovery"));
    }
}

#[test]
fn comments_preserve_ast_text_for_adjacent_and_dollar_literals() {
    let sql = fixture("comments.sql");
    let parsed = parse_postgres_sql(&sql).unwrap();
    assert_eq!(parsed.len(), 6);
    assert!(parsed[0].to_string().contains("a. b."), "{:?}", parsed[0]);
    assert!(extract_migration_facts(&sql)
        .unanalyzable_statements
        .is_empty());
}

#[test]
fn malformed_top_level_and_procedural_controls_remain_failures() {
    for line in fixture("malformed.sql").lines() {
        assert!(
            parse_postgres_sql(line).is_err(),
            "accepted malformed SQL: {line}"
        );
        assert!(
            !extract_migration_facts(line)
                .unanalyzable_statements
                .is_empty(),
            "lost malformed SQL: {line}"
        );
    }
    let sql = fixture("malformed-body.sql");
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    let mut state = super::super::BodyState::default();
    for chunk in tokens
        .split(|token| token.token == Token::SemiColon)
        .filter(|chunk| {
            chunk
                .iter()
                .any(|token| !matches!(token.token, Token::Whitespace(_)))
        })
    {
        assert!(
            !state.control_chunk(chunk),
            "accepted malformed control: {chunk:#?}"
        );
    }
}

#[test]
fn mixed_lock_normalization_keeps_query_asts_and_spans() {
    let sql = fixture("mixed-locks.sql");
    let original = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    let mut tokens = original.clone();
    super::super::super::query_locks::rewrite_located(&mut tokens);
    assert!(tokens.iter().all(|token| original.contains(token)));
    let statements = sqlparser::parser::Parser::new(&PostgreSqlDialect {})
        .with_tokens_with_locations(tokens)
        .parse_statements()
        .unwrap();
    let sqlparser::ast::Statement::Query(query) = &statements[0] else {
        panic!("expected query")
    };
    assert_eq!(query.locks.len(), 2);
    assert!(query.order_by.is_some());
    let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
        panic!("expected select")
    };
    assert!(select.selection.is_some());
    assert_eq!(select.projection.len(), 2);
}

#[test]
fn strict_into_uses_only_the_analysis_clone_and_keeps_complete_query_asts() {
    let sql = fixture("do.sql");
    let outer = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    let body = outer
        .iter()
        .find_map(|token| match &token.token {
            Token::DollarQuotedString(body) => Some(&body.value),
            _ => None,
        })
        .unwrap();
    let parsed = crate::parse::parse_postgres_body_with_function_sources(body);
    let queries: Vec<_> = parsed
        .iter()
        .filter(|item| {
            !item.function_projection
                && matches!(item.statement, sqlparser::ast::Statement::Query(_))
        })
        .collect();
    assert_eq!(queries.len(), 2);
    for (index, item) in queries.into_iter().enumerate() {
        assert!(
            item.complete && item.recovery_failure.is_none(),
            "{item:#?}"
        );
        let tokens = item.chunk_tokens.as_ref().unwrap();
        assert!(tokens
            .iter()
            .any(|token| token.token.to_string() == "STRICT"));
        let sqlparser::ast::Statement::Query(query) = &item.statement else {
            unreachable!()
        };
        let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
            panic!("expected select")
        };
        assert!(select.selection.is_some());
        let into = select.into.as_ref().unwrap();
        assert_eq!(into.targets.len(), index + 1);
        assert_eq!(into.targets[0].to_string(), "first_id");
        if index == 1 {
            assert_eq!(into.targets[1].to_string(), "second_id");
        }
    }
}

#[test]
fn procedural_lock_value_recovery_handles_ranges_declarations_and_raise_forms() {
    let sql = fixture("lock-values-coverage.sql");
    let recovered = super::procedural_values(&sql, false);
    let rendered: Vec<String> = recovered.iter().map(ToString::to_string).collect();
    assert!(
        rendered.iter().any(|expr| expr.contains("j.cursor")),
        "missing cursor-column initializer: {rendered:#?}"
    );
    assert!(
        rendered
            .iter()
            .any(|expr| expr.contains("FROM jobs WHERE id = 1 FOR UPDATE")),
        "missing dollar-quoted RAISE argument: {rendered:#?}"
    );
}

#[test]
fn do_blocks_calling_set_config_are_not_certified_clean() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source/regress-utilities/do-set-config.sql");
    let sql = std::fs::read_to_string(path).unwrap();
    let parsed = crate::parse::parse_postgres_sql_with_function_sources(&sql);
    assert!(!crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed));
    let facts = extract_migration_facts(&sql);
    assert!(
        !facts.unanalyzable_statements.is_empty(),
        "expected failure for set_config DO block: {facts:#?}"
    );
    let statement_facts = crate::statements::extract_sql_statement_facts(&sql);
    assert!(
        statement_facts.parse_failed,
        "expected parse_failed for set_config DO block: {statement_facts:#?}"
    );
    for line in sql.lines().filter(|line| line.starts_with("DO ")) {
        let block_facts = crate::statements::extract_sql_statement_facts(line);
        assert!(
            block_facts.parse_failed,
            "expected parse_failed for block: {line}"
        );
    }
    assert!(
        statement_facts
            .lock_inventory_unmatched_advisories
            .is_empty(),
        "no advisory call present: {statement_facts:#?}"
    );
    let empty_fact = crate::SqlFunctionCallFact::new(Vec::new(), 1, 1, None);
    assert!(!empty_fact.is_builtin_advisory_acquisition());
}

#[test]
fn loop_if_guards_and_cursor_for_queries_retain_calls_or_parse_failure() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source/regress-utilities/procedural-loop-and-cursor-calls.sql");
    let lines: Vec<_> = std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    let loop_facts = crate::statements::extract_sql_statement_facts(&lines[0]);
    assert!(!loop_facts.parse_failed);
    assert_eq!(
        loop_facts
            .function_calls
            .iter()
            .filter(|call| call.name_parts == ["pg_try_advisory_lock"])
            .count(),
        1
    );
    let simple_cursor = crate::statements::extract_sql_statement_facts(&lines[1]);
    assert!(!simple_cursor.parse_failed);
    let sleep_cursor = crate::statements::extract_sql_statement_facts(&lines[2]);
    assert!(sleep_cursor.parse_failed);
    let symmetric_guard = crate::statements::extract_sql_statement_facts(&lines[3]);
    assert!(symmetric_guard.parse_failed);
    let move_advisory = crate::statements::extract_sql_statement_facts(&lines[4]);
    assert!(!move_advisory.parse_failed);
    assert_eq!(
        move_advisory
            .function_calls
            .iter()
            .filter(|call| call.name_parts == ["pg_try_advisory_lock"])
            .count(),
        1
    );
    let perform_subselect = crate::statements::extract_sql_statement_facts(&lines[5]);
    assert!(!perform_subselect.parse_failed);
    assert_eq!(
        perform_subselect
            .function_calls
            .iter()
            .filter(|call| call.name_parts == ["abs"])
            .count(),
        1
    );
    let bare_return = crate::statements::extract_sql_statement_facts(&lines[6]);
    assert!(!bare_return.parse_failed);
    assert!(crate::statements::extract_sql_statement_facts(&lines[7]).parse_failed);
    assert!(crate::statements::extract_sql_statement_facts(&lines[8]).parse_failed);
    for routine_return in ["RETURN 1", "RETURN NEXT", "RETURN NEXT 1"] {
        let tokens = crate::parse::unicode::tokenize_escape_continuations(routine_return, false);
        assert!(super::super::BodyState::default().control_chunk(&tokens));
    }
}
