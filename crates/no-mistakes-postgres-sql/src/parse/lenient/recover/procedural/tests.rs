use super::wrapper::test_helpers::{complete_with_header_scans, complete_wrapper};
use super::*;

#[test]
fn recovered_labels_use_postgres_identifier_length() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source");
    for (name, complete) in [
        ("procedural-label-truncated-mixed.sql", true),
        ("procedural-label-truncated-utf8-boundary.sql", true),
        ("procedural-label-truncated-difference.sql", false),
    ] {
        let sql = std::fs::read_to_string(root.join(name)).expect("fixture");
        let parsed = crate::parse::parse_postgres_sql_with_function_sources(&sql);
        assert_eq!(
            crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed),
            complete,
            "{name}: {parsed:#?}"
        );
    }
}
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::Tokenizer;

#[test]
fn sql_bearing_control_chunks_stay_inside_each_procedural_wrapper() {
    for wrapper in ["do", "function", "procedure"] {
        let path = crate::test_support::rule_fixture_root(
            "../check-runner/postgres-parse-failure-locations",
        )
        .join(format!("procedural-control-{wrapper}.sql"));
        let sql = std::fs::read_to_string(path).unwrap();
        let facts = crate::migration::extract_migration_facts(&sql);
        assert!(
            facts
                .function_calls
                .iter()
                .filter(|call| call.name_parts == ["abs"])
                .count()
                >= 2,
            "SQL inside loops and PERFORM retains function facts: {wrapper}: {facts:#?}"
        );
        let malformed: Vec<_> = sql
            .lines()
            .enumerate()
            .filter(|(_, line)| matches!(*line, "SELECT FROM;" | "ALTER TABLE;"))
            .map(|(line, _)| line + 1)
            .collect();
        assert_eq!(
            facts
                .unanalyzable_statements
                .iter()
                .map(|failure| failure.line)
                .collect::<Vec<_>>(),
            malformed,
            "{wrapper}: {facts:#?}"
        );
        assert!(facts
            .tables
            .iter()
            .any(|table| table.table_name == "following_body"));
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
            .tokenize_with_location()
            .unwrap();
        let body = tokens
            .iter()
            .find_map(|token| match &token.token {
                Token::DollarQuotedString(body) => Some(&body.value),
                _ => None,
            })
            .unwrap();
        let body = Tokenizer::new(&PostgreSqlDialect {}, body)
            .tokenize_with_location()
            .unwrap();
        let mut state = BodyState::default();
        let controls: Vec<_> = body
            .split(|token| token.token == Token::SemiColon)
            .filter(|chunk| {
                chunk
                    .iter()
                    .any(|token| !matches!(token.token, Token::Whitespace(_)))
            })
            .map(|chunk| state.control_chunk(chunk))
            .collect();
        assert!(
            controls.iter().all(|control| *control),
            "{wrapper}: {controls:?}"
        );
    }
}

#[test]
fn malformed_sql_bearing_commands_keep_their_failure() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("../check-runner/postgres-parse-failure-locations")
            .join("procedural-control-malformed.sql"),
    )
    .unwrap();
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    let mut state = BodyState::default();
    for chunk in tokens.split(|token| token.token == Token::SemiColon) {
        if chunk
            .iter()
            .any(|token| !matches!(token.token, Token::Whitespace(_)))
        {
            assert!(!state.control_chunk(chunk), "{chunk:#?}");
        }
    }
}

#[test]
fn execute_result_targets_and_parameters_require_complete_expressions() {
    for (fixture, expected) in [
        ("procedural-execute-targets-valid.sql", true),
        ("procedural-execute-targets-malformed.sql", false),
    ] {
        let sql = std::fs::read_to_string(
            crate::test_support::rule_fixture_root(
                "../check-runner/postgres-parse-failure-locations",
            )
            .join(fixture),
        )
        .unwrap();
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
            .tokenize_with_location()
            .unwrap();
        let mut state = BodyState::default();
        for chunk in tokens.split(|token| token.token == Token::SemiColon) {
            if chunk
                .iter()
                .any(|token| !matches!(token.token, Token::Whitespace(_)))
            {
                assert_eq!(
                    state.control_chunk(chunk),
                    expected,
                    "{fixture}: {chunk:#?}"
                );
            }
        }
    }
}

#[test]
fn perform_key_share_recovery_keeps_function_identity_and_source_span() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("../check-runner/postgres-parse-failure-locations")
            .join("procedural-perform-lock-projection.sql"),
    )
    .unwrap();
    let original = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    let original = original
        .split(|token| token.token == Token::SemiColon)
        .next()
        .unwrap();
    let tokens: Vec<_> = original.iter().map(|token| token.token.clone()).collect();
    for located in [true, false] {
        let recovered = super::super::queries::recover(&tokens, located.then_some(original), true);
        assert_eq!(recovered.len(), 1, "{recovered:#?}");
        let (statement, synthetic) = &recovered[0];
        let mut calls = Vec::new();
        crate::function_calls::collect_projected(statement, &mut calls, *synthetic);
        assert_eq!(calls.len(), 1, "{calls:#?}");
        assert_eq!(calls[0].name_parts, ["abs"]);
        if located {
            assert_eq!((calls[0].line, calls[0].column), (2, 9));
        }
    }
}

#[test]
fn plain_locked_queries_keep_complete_asts_and_function_occurrences() {
    for wrapper in ["do", "function", "procedure"] {
        let sql = std::fs::read_to_string(
            crate::test_support::rule_fixture_root(
                "../check-runner/postgres-parse-failure-locations",
            )
            .join(format!("procedural-plain-query-{wrapper}.sql")),
        )
        .unwrap();
        let facts = crate::migration::extract_migration_facts(&sql);
        let expected: Vec<_> = sql
            .lines()
            .enumerate()
            .filter_map(|(line, source)| {
                if source.starts_with("    SELECT") || source.starts_with("    WITH") {
                    Some(("abs", line + 1, source.find("abs").unwrap() + 1))
                } else {
                    None
                }
            })
            .collect();
        for (name, line, column) in &expected {
            assert!(
                facts
                    .function_calls
                    .iter()
                    .any(|call| call.name_parts == [*name]
                        && call.line == *line
                        && call.column == *column),
                "{wrapper}: missing {name} at {line}:{column}: {facts:#?}"
            );
        }
        let malformed = sql
            .lines()
            .position(|line| line.contains("FROBULATE"))
            .unwrap()
            + 1;
        assert_eq!(
            facts
                .unanalyzable_statements
                .iter()
                .map(|failure| failure.line)
                .collect::<Vec<_>>(),
            [malformed],
            "{wrapper}: {facts:#?}"
        );
        assert!(facts
            .tables
            .iter()
            .any(|table| table.table_name == "following_locked_query"));
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
            .tokenize_with_location()
            .unwrap();
        let body = tokens
            .iter()
            .find_map(|token| match &token.token {
                Token::DollarQuotedString(body) => Some(&body.value),
                _ => None,
            })
            .unwrap();
        // All wrappers share the same body parser; inspect its ordinary query projection.
        let parsed = super::super::super::parse_with_sources(body, true, false, true);
        let queries: Vec<_> = parsed
            .iter()
            .filter(|item| matches!(item.statement, Statement::Query(_)))
            .collect();
        assert_eq!(queries.len(), 2, "{wrapper}: {parsed:#?}");
        for query in queries {
            assert!(
                query.complete && !query.function_projection && query.recovery_failure.is_none(),
                "{query:#?}"
            );
            let Statement::Query(query) = &query.statement else {
                unreachable!()
            };
            let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
                panic!("expected SELECT: {query:#?}")
            };
            assert!(select.into.is_some());
            assert_eq!(query.locks.len(), 1);
        }
    }
}

#[path = "body_recovery_tests.rs"]
mod body_recovery_tests;

#[test]
fn literal_execute_loop_headers_require_complete_commands() {
    let path = crate::test_support::rule_fixture_root("postgres-ddl-unanalyzable")
        .join("loop-policy/malformed.sql");
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, line)
            .tokenize_with_location()
            .unwrap();
        assert!(!BodyState::default().control_chunk(&tokens), "{line}");
    }
}

#[test]
fn wrapper_validates_keyword_labels_declare_placement_and_case_expressions() {
    let valid = [
        "<<work>> BEGIN NULL; END work;",
        "<<\"begin\">> BEGIN NULL; END \"begin\";",
        "<<\"Work\">> BEGIN NULL; END \"Work\";",
        "<<block_a>> DECLARE n int; BEGIN NULL; END block_a;",
        "BEGIN CASE x WHEN 1, 2 THEN NULL; WHEN 3 THEN NULL; ELSE NULL; END CASE; END;",
        "BEGIN CASE WHEN x > 0 THEN NULL; WHEN y > 0 THEN NULL; END CASE; END;",
        "BEGIN NULL; EXCEPTION WHEN sqlstate '23505' THEN NULL; END;",
    ];
    for body in valid {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, body)
            .tokenize_with_location()
            .unwrap();
        assert!(complete_wrapper(&tokens), "should accept: {body}");
    }
    let invalid = [
        "<<work>> BEGIN NULL; END other;",
        "<<begin>> BEGIN NULL; END;",
        "<<\"Work\">> BEGIN NULL; END work;",
        "DECLARE n int; <<block_a>> BEGIN NULL; END block_a;",
        "BEGIN CASE WHEN 1 + THEN NULL; END CASE; END;",
        "BEGIN CASE WHEN x > 0 THEN NULL; WHEN 1 + THEN NULL; END CASE; END;",
        "BEGIN CASE 1 + WHEN 1 THEN NULL; END CASE; END;",
        "BEGIN CASE WHEN a, b THEN NULL; END CASE; END;",
    ];
    for body in invalid {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, body)
            .tokenize_with_location()
            .unwrap();
        assert!(!complete_wrapper(&tokens), "should reject: {body}");
    }
    let bad_case = Tokenizer::new(&PostgreSqlDialect {}, "CASE WHEN 1 + THEN NULL")
        .tokenize_with_location()
        .unwrap();
    assert!(!BodyState::default().control_chunk(&bad_case));
}

#[test]
fn exception_conditions_and_raise_statements_validate_grammar() {
    let valid = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/exception-and-raise-valid.sql"
    ));
    assert!(valid.lines().any(|line| !line.trim().is_empty()));
    for sql in valid.lines().filter(|line| !line.trim().is_empty()) {
        let parsed = crate::parse::parse_postgres_sql_with_function_sources(sql);
        assert!(
            crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed),
            "expected complete recovery for valid DO: {sql}\n{parsed:#?}"
        );
        let facts = crate::extract_migration_facts(sql);
        assert!(
            facts.unanalyzable_statements.is_empty(),
            "unexpected failure for valid DO: {sql}\n{:#?}",
            facts.unanalyzable_statements
        );
    }

    let invalid = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/exception-and-raise-malformed.sql"
    ));
    assert!(invalid.lines().any(|line| !line.trim().is_empty()));
    for sql in invalid.lines().filter(|line| !line.trim().is_empty()) {
        let parsed = crate::parse::parse_postgres_sql_with_function_sources(sql);
        assert!(
            !crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed),
            "malformed DO should not be complete utility recovery: {sql}\n{parsed:#?}"
        );
        let facts = crate::extract_migration_facts(sql);
        assert!(
            !facts.unanalyzable_statements.is_empty(),
            "expected failure for malformed DO: {sql}"
        );
        if let Some(do_start) = sql
            .strip_prefix("VACUUM events; ")
            .map(|body| sql.len() - body.len())
        {
            assert!(facts
                .unanalyzable_statements
                .iter()
                .all(|failure| failure.column > do_start));
        }
    }

    for (body, expected) in [
        (
            "BEGIN NULL; EXCEPTION WHEN unique_violation OR SQLSTATE '22012' THEN NULL; END;",
            true,
        ),
        ("BEGIN NULL; EXCEPTION WHEN 1 + THEN NULL; END;", false),
    ] {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, body)
            .tokenize_with_location()
            .unwrap();
        assert_eq!(complete_wrapper(&tokens), expected, "{body}");
    }
}

#[test]
fn body_state_rejects_mismatched_end_and_recovers_after_failed_headers() {
    for (chunks, expected) in [
        (["BEGIN NULL", "END IF"], vec![true, false]),
        (
            ["<<outer>> DECLARE value integer", "<<inner>> DECLARE"],
            vec![true, false],
        ),
        (
            ["<<outer>> DECLARE value integer", "<<inner>> BEGIN NULL"],
            vec![true, false],
        ),
        (["CASE WHEN 1 + THEN NULL", "END CASE"], vec![false, true]),
        (["IF 1 + THEN NULL", "END IF"], vec![false, true]),
        (["WHILE 1 + LOOP NULL", "END LOOP"], vec![false, true]),
    ] {
        let mut state = BodyState::default();
        let outcomes: Vec<bool> = chunks
            .into_iter()
            .map(|chunk| {
                let tokens = Tokenizer::new(&PostgreSqlDialect {}, chunk)
                    .tokenize_with_location()
                    .unwrap();
                state.control_chunk(&tokens)
            })
            .collect();
        assert_eq!(outcomes, expected, "{chunks:?}");
    }
}

#[test]
fn detached_procedural_chunks_validate_their_own_headers() {
    for (fixture, expected) in [
        (include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/chunk-recovery-valid.sql")), true),
        (include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/chunk-recovery-invalid.sql")), false),
    ] {
        for chunk in fixture.lines() {
            let tokens = Tokenizer::new(&PostgreSqlDialect {}, chunk)
                .tokenize_with_location()
                .unwrap();
            assert_eq!(BodyState::default().control_chunk(&tokens), expected, "{chunk}");
        }
    }
}

#[test]
fn valid_headers_on_each_side_of_the_recovery_depth_limit() {
    for (chunk, expected) in [
        (include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/postgres-facts/source/regress-utilities/procedural-header-depth-63.sql")), true),
        (include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/postgres-facts/source/regress-utilities/procedural-header-depth-64.sql")), false),
    ] {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, chunk)
            .tokenize_with_location()
            .unwrap();
        assert_eq!(
            BodyState::default().control_chunk(&tokens),
            expected,
            "{chunk}"
        );
    }
}

#[test]
fn wrapper_retains_the_terminator_through_multiple_headers_then_advances() {
    let body = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/shared-header-terminator.sql"));
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, body)
        .tokenize_with_location()
        .unwrap();
    let mut scans = 0;
    assert!(complete_with_header_scans(&tokens, || { scans += 1 }));
    assert_eq!(scans, 2);
}

#[test]
fn simple_case_later_arm_retains_its_loop_action_and_neighbor() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/detached-case-arm.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    assert!(facts.unanalyzable_statements.is_empty(), "{facts:#?}");
    let mut call_lines: Vec<_> = facts
        .function_calls
        .iter()
        .filter(|call| call.name_parts == ["abs"])
        .map(|call| call.line)
        .collect();
    call_lines.sort_unstable();
    assert_eq!(call_lines, [6, 12]);
}

#[test]
fn typed_return_expressions_preserve_only_complete_controls() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/return-expressions.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    let failure_lines: Vec<_> = facts
        .unanalyzable_statements
        .iter()
        .map(|failure| failure.line)
        .collect();
    assert_eq!(failure_lines, [4, 5], "{facts:#?}");
}
