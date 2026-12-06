use super::recover_do_body;
use crate::migration::extract_migration_facts;

#[test]
fn procedural_lock_value_recovery_handles_ranges_declarations_and_raise_forms() {
    let sql = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../fixtures/postgres-facts/source/ddl-compat/body-recovery/lock-values-coverage.sql",
    ))
    .unwrap();
    let recovered = super::super::procedural_values(&sql, false);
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
    let (_, perform_status) = recover_do_body("BEGIN PERFORM (SELECT abs(-1)); END");
    assert_eq!(perform_status, (true, true));
    let (_, config_status) =
        recover_do_body("BEGIN PERFORM set_config('work_mem', '8MB', false); END");
    assert_eq!(config_status, (false, false));
    for routine_return in ["RETURN 1", "RETURN NEXT", "RETURN NEXT 1"] {
        let tokens = crate::parse::unicode::tokenize_escape_continuations(routine_return, false);
        assert!(super::super::BodyState::default().control_chunk(&tokens));
    }
}

#[test]
fn procedural_recovery_handles_asymmetric_begin_work_declare_set_config_and_set_ops() {
    assert!(
        !crate::extract_sql_statement_facts(
            "DO $$ BEGIN PERFORM 5 BETWEEN ASYMMETRIC 1 AND 10; END $$;"
        )
        .parse_failed
    );
    assert!(
        crate::extract_sql_statement_facts(
            "DO $$ BEGIN PERFORM 5 BETWEEN ASYMMETRIC SYMMETRIC 1 AND 10; END $$;"
        )
        .parse_failed
    );
    assert!(crate::extract_sql_statement_facts("DO $$ BEGIN WORK; END $$;").parse_failed);
    assert!(!crate::extract_sql_statement_facts("DO $$ BEGIN NULL; END; $$;").parse_failed);
    assert!(
        !crate::extract_sql_statement_facts("DO $$ <<work>> BEGIN NULL; END work; $$;")
            .parse_failed
    );
    assert!(crate::extract_sql_statement_facts("DO $$ BEGIN NULL; END work; $$;").parse_failed);
    let select_into_asym = "DO $$ DECLARE locked boolean; BEGIN NULL; SELECT pg_try_advisory_lock(1) INTO locked WHERE 2 BETWEEN ASYMMETRIC 1 AND 3; END $$;";
    let asym_facts = crate::extract_sql_statement_facts(select_into_asym);
    assert!(
        asym_facts
            .function_calls
            .iter()
            .any(|c| c.name_parts == ["pg_try_advisory_lock"]),
        "{asym_facts:#?}"
    );
    assert!(asym_facts.parse_failures.is_empty(), "{asym_facts:#?}");
    let select_into_sym = "DO $$ DECLARE v int; BEGIN NULL; SELECT id INTO v FROM items WHERE id BETWEEN SYMMETRIC 5 AND v AND id >= 0 AND id <= 7; END $$;";
    let sym_facts = crate::extract_sql_statement_facts(select_into_sym);
    assert!(sym_facts.parse_failed, "{sym_facts:#?}");
    assert!(!sym_facts.parse_failures.is_empty(), "{sym_facts:#?}");
    assert!(
        !crate::parse::parse_postgres_sql_with_function_sources(select_into_sym)
            .iter()
            .any(|item| !item.function_projection
                && matches!(item.statement, sqlparser::ast::Statement::Query(_)))
    );
    assert!(
        !crate::extract_sql_statement_facts(
            "DO $$ BEGIN NULL; PERFORM 2 BETWEEN SYMMETRIC 3 AND 1; END $$;"
        )
        .parse_failed
    );
    assert!(
        crate::extract_sql_statement_facts(
            "DO $$ BEGIN PERFORM 2 BETWEEN SYMMETRIC ASYMMETRIC 3 AND 1; END $$;"
        )
        .parse_failed
    );
    assert!(
        crate::extract_sql_statement_facts(
            "DO $$ BEGIN NULL; PERFORM id FROM items WHERE id BETWEEN SYMMETRIC 5 AND 1; END $$;"
        )
        .parse_failed
    );
    assert!(
        !crate::extract_sql_statement_facts(
            "DO $$ BEGIN NULL; SET CONSTRAINTS ALL DEFERRED; END $$;"
        )
        .parse_failed
    );
    assert!(
        crate::extract_sql_statement_facts(
            "DO $$ DECLARE v integer; SET CONSTRAINTS ALL DEFERRED; BEGIN NULL; END $$;"
        )
        .parse_failed
    );
    assert!(!crate::extract_sql_statement_facts("SET CONSTRAINTS ALL DEFERRED;").parse_failed);
    assert_eq!(
        recover_do_body("BEGIN PERFORM app.set_config('work_mem', '8MB', false); END").1,
        (true, true)
    );
    assert_eq!(
        recover_do_body("BEGIN PERFORM pg_catalog.set_config('work_mem', '8MB', false); END").1,
        (false, false)
    );
    assert_eq!(
        recover_do_body(
            "DECLARE c REFCURSOR; BEGIN OPEN c FOR (SELECT false) UNION ALL SELECT pg_try_advisory_lock(1); END"
        )
        .1,
        (true, false)
    );
}

#[test]
fn relation_reads_or_locks_behind_omitted_or_unrecognized_plpgsql_keep_advisory() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source/regress-utilities/do-unrecognized-relation-and-lock.sql");
    let sql = std::fs::read_to_string(path).unwrap();
    for line in sql.lines().filter(|line| !line.trim().is_empty()) {
        let parsed = crate::parse::parse_postgres_sql_with_function_sources(line);
        assert!(
            !crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed),
            "{line}"
        );
        let statement_facts = crate::statements::extract_sql_statement_facts(line);
        assert!(
            statement_facts.parse_failed,
            "expected parse_failed for: {line}"
        );
        assert!(
            !statement_facts.parse_failures.is_empty(),
            "expected statement unanalyzable advisory for: {line}\n{statement_facts:#?}"
        );
    }
    assert!(
        !crate::statements::extract_sql_statement_facts(
            "DO $$ DECLARE rec record; BEGIN rec.update := 1; END $$;"
        )
        .parse_failed
    );
    let kw_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../fixtures/postgres-facts/source/regress-utilities/do-certification-keyword-names-and-views.sql",
    );
    let kw_lines: Vec<_> = std::fs::read_to_string(kw_path)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert!(!crate::statements::extract_sql_statement_facts(&kw_lines[0]).parse_failed);
    assert!(crate::statements::extract_sql_statement_facts(&kw_lines[1]).parse_failed);
    assert!(!crate::statements::extract_sql_statement_facts(&kw_lines[2]).parse_failed);
    assert!(extract_migration_facts(&kw_lines[3])
        .unanalyzable_statements
        .is_empty());
    assert!(!extract_migration_facts(&kw_lines[4])
        .unanalyzable_statements
        .is_empty());
    assert!(extract_migration_facts(&kw_lines[5])
        .unanalyzable_statements
        .is_empty());
    assert!(!extract_migration_facts(&kw_lines[6])
        .unanalyzable_statements
        .is_empty());
    assert!(!extract_migration_facts(&kw_lines[7])
        .unanalyzable_statements
        .is_empty());
    assert!(crate::statements::extract_sql_statement_facts(&kw_lines[8]).parse_failed);
    assert!(!crate::statements::extract_sql_statement_facts(&kw_lines[9]).parse_failed);
    assert!(extract_migration_facts(&kw_lines[10])
        .unanalyzable_statements
        .is_empty());
    assert!(extract_migration_facts(&kw_lines[11])
        .unanalyzable_statements
        .is_empty());
    assert!(!extract_migration_facts(&kw_lines[12])
        .unanalyzable_statements
        .is_empty());
    assert!(extract_migration_facts(&kw_lines[13])
        .unanalyzable_statements
        .is_empty());
    assert!(!extract_migration_facts(&kw_lines[14])
        .unanalyzable_statements
        .is_empty());
}
