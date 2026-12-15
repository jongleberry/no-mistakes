use super::super::extract_migration_facts;

#[test]
fn routine_header_options_require_unquoted_keywords() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/quoted-routine-options.sql"
    );
    let facts = extract_migration_facts(sql);
    assert_eq!(facts.trigger_row_lock_lines, [10, 24, 38, 49, 54, 76, 88]);
    assert_eq!(
        facts
            .unanalyzable_statements
            .iter()
            .map(|failure| failure.line)
            .collect::<Vec<_>>(),
        [1, 15, 29, 43, 56, 60, 67, 81]
    );
}

#[test]
fn cursor_queries_and_loop_expressions_keep_row_locks() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/cursor-loop-locks.sql"
    );
    let facts = extract_migration_facts(sql);
    assert_eq!(
        facts.trigger_row_lock_lines,
        [
            7, 9, 12, 15, 26, 38, 40, 42, 43, 53, 55, 65, 78, 79, 81, 91, 92, 94, 96, 111, 114,
            123, 136, 139, 142
        ]
    );
    assert!(facts.unanalyzable_statements.is_empty(), "{facts:?}");
}

#[test]
fn cursor_counts_keep_lock_reads_and_malformed_commands_distinct() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/cursor-count-locks.sql"
    );
    let facts = extract_migration_facts(sql);
    assert_eq!(facts.trigger_row_lock_lines, [6, 27, 28, 29, 30]);
    assert_eq!(
        facts
            .unanalyzable_statements
            .iter()
            .map(|failure| failure.line)
            .collect::<Vec<_>>(),
        [7, 8, 9, 10, 14, 31, 32, 33, 34, 35, 36, 37, 55, 56, 66, 69, 81, 84],
        "{facts:?}"
    );
}

#[test]
fn cursor_keyword_types_and_case_loops_keep_row_locks() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/cursor-keyword-types-and-case-loops.sql"
    );
    let facts = extract_migration_facts(sql);
    assert_eq!(facts.trigger_row_lock_lines, [5, 10, 17]);
    assert!(facts.unanalyzable_statements.is_empty(), "{facts:?}");
}

#[test]
fn continued_raise_and_nested_block_actions_keep_lock_locations() {
    let facts = extract_migration_facts(include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/continued-raise-and-block-actions.sql"
    ));
    assert_eq!(
        facts.trigger_row_lock_lines,
        [6, 7, 16, 27, 33, 46, 48, 52, 53, 66, 72]
    );
    assert!(facts.unanalyzable_statements.is_empty(), "{facts:?}");
}

#[test]
fn remapped_trigger_locks_are_unique_in_source_order() {
    let facts = extract_migration_facts(include_str!(
        "../../../../../test-cases/rules/postgres-lock-written-rows-only/fixture/trigger-source-lines/schema.sql"
    ));
    assert_eq!(
        facts.trigger_row_lock_lines,
        [
            5, 6, 7, 10, 18, 24, 25, 35, 36, 39, 41, 55, 59, 65, 66, 76, 80, 96, 97, 109, 118, 122,
            123, 132, 136, 150, 156, 157, 161, 162, 171, 184, 194, 195, 204, 216, 217, 220, 221,
            224, 225, 226, 240, 253, 260, 276, 285, 287, 301, 304, 308
        ]
    );
    let [rule] = facts.unanalyzable_statements.as_slice() else {
        panic!(
            "expected only the CREATE RULE marker, got {:?}",
            facts.unanalyzable_statements
        );
    };
    assert_eq!(rule.line, 182);
    assert!(rule.head.starts_with("CREATE RULE"));
}

#[test]
fn a_qualified_parameter_assignment_invalidates_stale_dynamic_sql() {
    let source = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/qualified-parameter.sql"
    );
    let commands = super::super::dynamic::extract(source);
    let statements: Vec<_> = commands
        .iter()
        .map(|command| command.sql.as_str())
        .collect();
    assert_eq!(statements, ["CREATE TABLE subsequent_value (id integer)"]);
}

#[test]
fn dynamic_plpgsql_sql_contributes_add_column_and_statement_facts() {
    let facts = extract_migration_facts(include_str!(
        "../../../../../fixtures/rules/postgres-dynamic-sql/fixture.sql"
    ));
    assert_eq!(
        facts
            .add_columns
            .iter()
            .map(|column| (
                column.table_name.as_str(),
                column.column_name.as_str(),
                column.line
            ))
            .collect::<Vec<_>>(),
        [
            ("direct_posts", "direct_status", 48),
            ("function_posts", "direct_status", 78),
            ("procedure_posts", "direct_status", 84),
            ("posts", "status", 22),
            ("comments", "visible", 39),
            ("accounts", "generated", 62),
        ],
        "{facts:?}"
    );
    assert_eq!(
        facts.indexes[0].name.as_deref(),
        Some("dynamic_posts_status_idx")
    );
    assert_eq!(facts.indexes[0].line, 28);
    assert_eq!(facts.foreign_keys[0].table_name, "posts");
    assert_eq!(facts.foreign_keys[0].referenced_table_name, "users");
    assert_eq!(facts.foreign_keys[0].line, 30);
    assert_eq!(
        facts
            .dropped_indexes
            .iter()
            .map(|index| (index.name.as_str(), index.line))
            .collect::<Vec<_>>(),
        [("obsolete", 54), ("dynamic_identifier", 68)]
    );
}

#[test]
fn routine_bodies_recover_every_statement_policy_kind() {
    let facts = extract_migration_facts(include_str!(
        "../../../../../fixtures/rules/postgres-routine-statement-policy/fixture.sql"
    ));
    let counts = facts.statement_kinds.iter().fold(
        std::collections::BTreeMap::<&str, usize>::new(),
        |mut counts, statement| {
            *counts.entry(statement.kind.as_str()).or_default() += 1;
            counts
        },
    );
    assert_eq!(
        counts,
        std::collections::BTreeMap::from([
            ("ALTER TABLE", 3),
            ("CREATE FUNCTION", 1),
            ("CREATE INDEX", 3),
            ("CREATE PROCEDURE", 1),
            ("CREATE TABLE", 3),
            ("CREATE VIEW", 3),
            ("DROP INDEX", 3),
            ("DROP VIEW", 3),
            ("TRUNCATE", 3),
        ]),
        "{facts:#?}"
    );
}

#[test]
fn routine_string_forms_preserve_schema_facts_and_physical_lines() {
    let facts = extract_migration_facts(include_str!(
        "../../../../../fixtures/rules/postgres-routine-string-literals/fixture.sql"
    ));
    assert_eq!(
        facts
            .tables
            .iter()
            .map(|table| table.table_name.as_str())
            .collect::<Vec<_>>(),
        [
            "custom_escape",
            "concatenated_boundary",
            "escaped_same_line",
            "physical_next_line",
            "default_surrogate",
            "dynamic_identifier"
        ],
        "{facts:#?}"
    );
    assert_eq!(
        facts
            .statement_kinds
            .iter()
            .filter(|statement| statement.kind == "CREATE TABLE")
            .map(|statement| statement.line)
            .collect::<Vec<_>>(),
        [1, 4, 15, 16, 18, 8],
        "{facts:#?}"
    );
    assert_eq!(
        facts
            .add_columns
            .iter()
            .map(|column| (column.table_name.as_str(), column.line))
            .collect::<Vec<_>>(),
        [("surrounding_posts", 20), ("dollar_posts", 22)],
        "{facts:#?}"
    );
}

#[test]
fn dynamic_sql_remaps_constraint_and_drop_table_fact_lines() {
    let facts = extract_migration_facts(
        "DO $$\nBEGIN\n  EXECUTE 'DROP TABLE obsolete_table';\n  EXECUTE 'ALTER TABLE posts ADD CHECK (id IS NOT NULL)';\n  EXECUTE 'ALTER TABLE posts ADD CONSTRAINT posts_check CHECK (id IS NOT NULL) NOT VALID';\n  EXECUTE 'ALTER TABLE posts VALIDATE CONSTRAINT posts_check';\nEND\n$$;",
    );
    assert_eq!(facts.dropped_tables[0].line, 3);
    assert_eq!(facts.unnamed_constraints[0].line, 4);
    assert_eq!(facts.not_valid_constraints[0].line, 5);
    assert_eq!(facts.validated_constraints[0].line, 6);
}

#[test]
fn procedural_select_loop_preserves_following_atomic_routine_and_clause_lines() {
    use crate::types::SqlPolicyClause;

    let facts = extract_migration_facts(include_str!(
        "../../../../../fixtures/rules/postgres-routine-statement-policy/version-and-loop.sql"
    ));
    let version_lines: Vec<_> = facts
        .clause_uses
        .iter()
        .filter(|used| used.clause == SqlPolicyClause::CreateExtensionVersion)
        .map(|used| used.line)
        .collect();
    assert_eq!(version_lines, [4]);
    let procedures: Vec<_> = facts
        .statement_kinds
        .iter()
        .filter(|statement| statement.kind == "CREATE PROCEDURE")
        .map(|statement| statement.line)
        .collect();
    assert_eq!(procedures, [8]);
}

#[test]
fn atomic_generated_columns_cover_explicit_and_implicit_virtual_rewrites() {
    let facts = extract_migration_facts(include_str!(
        "../../../../../test-cases/rules/postgres-sql-statement-policy/fixture/nested-policy/migrations/013_atomic_generated_column.sql"
    ));
    let mut alter_lines: Vec<_> = facts
        .statement_kinds
        .iter()
        .filter(|statement| statement.kind == "ALTER TABLE")
        .map(|statement| statement.line)
        .collect();
    alter_lines.sort_unstable();
    alter_lines.dedup();
    assert_eq!(alter_lines, [3, 4, 5, 6], "{facts:#?}");
}

#[test]
fn conditional_temp_tables_only_shadow_the_named_relation() {
    use crate::schema_state::{OpaqueTablePresence, SqlSchemaEventKind};

    for name in [
        "direct",
        "temporary",
        "local",
        "global",
        "else",
        "elsif",
        "qualified",
        "case",
        "as",
        "execute",
    ] {
        let facts = extract_migration_facts(&temp_fixture(name));
        assert!(
            facts.unanalyzable_statements.is_empty(),
            "{name}: {facts:?}"
        );
        assert!(
            facts.schema_events.iter().any(|event| matches!(
                &event.kind,
                SqlSchemaEventKind::Opaque {
                    table_presence: OpaqueTablePresence::TempTable(Some(table), _), ..
                } if table == "items" && event.line == 5
            )),
            "{name}: {:?}",
            facts.schema_events
        );
    }
}

#[test]
fn invalid_procedural_ddl_keeps_the_schema_gap() {
    for name in [
        "bare",
        "malformed",
        "unknown",
        "reserved",
        "typed-as",
        "missing-type",
    ] {
        let facts = extract_migration_facts(&temp_fixture(name));
        assert!(
            facts
                .unanalyzable_statements
                .iter()
                .any(|failure| failure.schema_unanalyzable && failure.line == 5),
            "{name}: {facts:?}"
        );
    }
}

fn temp_fixture(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let path = no_mistakes_invocation::RepoPath::parse(&format!(
        "test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/direct-temp/{name}.sql"
    )).unwrap();
    std::fs::read_to_string(path.to_os_path(root)).unwrap()
}

#[test]
fn temporary_bindings_only_divert_comments_when_they_precede_the_target() {
    let base = extract_migration_facts(&temp_fixture("base"));
    for (name, definite) in [
        ("direct", false),
        ("both", false),
        ("execute", false),
        ("temporary", false),
        ("permanent-first", true),
        ("explicit", true),
        ("other-name", true),
        ("clear", true),
    ] {
        let facts = extract_migration_facts(&temp_fixture(name));
        let state = crate::SchemaState::from_named_files(&[("01.sql", &base), ("02.sql", &facts)]);
        for schema in ["public", "tenant"] {
            let table = &state.relations[&(schema.into(), "items".into())];
            let expected = definite && schema == "public";
            assert_eq!(table.comment.is_some(), expected, "{name}: {schema}");
            assert_eq!(
                table.columns[0].comment.is_some(),
                expected,
                "{name}: {schema}"
            );
        }
    }
}
