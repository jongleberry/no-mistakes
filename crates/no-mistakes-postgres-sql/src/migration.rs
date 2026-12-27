use super::schema::relation_name;
use super::types::SqlSchemaFileFacts;
use sqlparser::ast::{ObjectType, Statement};
mod constraints;
mod definitions;
pub(crate) use definitions::pg_catalog_type_alias;
pub(crate) mod dynamic;
mod dynamic_merge;
mod identifiers;
mod indexes;
mod locating;
pub(crate) use locating::statement_keyword_position;
pub(super) use locating::{qualified_relation, relation};
pub mod predicate;
mod recovery;
pub(crate) mod statements;
mod table_events;
mod trigger_locks;
#[doc(hidden)]
pub use recovery::recovery_failures;
pub(crate) use trigger_locks::{body_facts_with_ops, TriggerSource};
pub fn extract_migration_facts(sql: &str) -> SqlSchemaFileFacts {
    let parsed = super::parse::parse_postgres_sql_with_function_sources(sql);
    recovery::extract_located_migration_facts(sql, parsed, false, TriggerSource::default())
}

#[doc(hidden)]
pub fn extract_from_parsed_with_failures(
    sql: &str,
    statements: &[Statement],
    functions: &[super::SqlFunctionCallFact],
    failures: &[super::types::SqlUnanalyzableStatement],
    tokens: &[&[sqlparser::tokenizer::TokenWithSpan]],
    statement_locations: Option<&[sqlparser::tokenizer::Location]>,
) -> SqlSchemaFileFacts {
    let (mut facts, _) = extract_parsed_migration_facts(
        sql,
        statements,
        failures,
        tokens,
        statement_locations,
        (false, false),
        TriggerSource::default(),
    );
    facts.function_calls.extend_from_slice(functions);
    facts
}

pub(crate) use statements::policy_facts_with_locations;
#[doc(hidden)]
pub use statements::{collect_query_complexity, SUPPORTED_KINDS, TRANSACTION_CONTROL_KINDS};

pub(in crate::migration) fn extract_parsed_migration_facts(
    sql: &str,
    statements: &[Statement],
    failures: &[super::types::SqlUnanalyzableStatement],
    tokens: &[&[sqlparser::tokenizer::TokenWithSpan]],
    statement_locations: Option<&[sqlparser::tokenizer::Location]>,
    (procedural_body, starts_in_declarations): (bool, bool),
    trigger: TriggerSource<'_>,
) -> (SqlSchemaFileFacts, Vec<table_events::SearchPathOp>) {
    let mut facts = SqlSchemaFileFacts {
        unanalyzable_statements: failures
            .iter()
            .filter(|failure| failure.schema_unanalyzable)
            .cloned()
            .collect(),
        table_events_collected: true,
        tables: statements
            .iter()
            .filter_map(|statement| match statement {
                Statement::CreateTable(table) => Some(super::schema::table_metadata(table)),
                _ => None,
            })
            .collect(),
        ..Default::default()
    };
    let transactions = (!procedural_body && failures.is_empty()).then_some((
        statements,
        tokens,
        statement_locations,
    ));
    let mut table_positions = table_events::Positions::default();
    let mut barriers = definitions::Barriers::new(statements::record_migration_policy(
        sql,
        (procedural_body, starts_in_declarations),
        &mut facts,
        transactions,
        &mut table_positions,
    ));
    let mut identifier_locations = identifiers::Locations::new(sql);
    facts
        .declared_identifiers
        .extend(identifier_locations.unparsed_declarations());
    let mut creation_namespace =
        table_events::CreationNamespace::from_initial(trigger.initial_namespace, procedural_body);
    let mut search_path_ops = Vec::new();
    for (ordinal, statement) in statements.iter().enumerate() {
        let tokens = tokens.get(ordinal).copied().unwrap_or_default();
        let locations = locating::Locations::new(tokens);
        facts
            .declared_identifiers
            .extend(identifiers::collect(&mut identifier_locations, statement));
        let position = locations.statement_position(
            statement,
            statement_locations
                .and_then(|locs| locs.get(ordinal))
                .copied(),
        );
        let line = position.line.max(1) as usize;
        let col = position.column.max(1) as usize;
        statements::record(line, statement, tokens, procedural_body, &mut facts);
        let order = table_positions.statement_order_at(line, col, ordinal);
        facts.record_operator(statement, tokens, &order, procedural_body);
        if creation_namespace.observe_record(statement, order, (line, col), &mut search_path_ops) {
            facts
                .search_path_changes
                .insert((line, col), creation_namespace.at_create());
        }
        table_events::record(
            statement,
            tokens,
            &mut table_positions,
            &mut facts.table_events,
            &creation_namespace,
        );
        dynamic_merge::conditional::record_schema_events(
            statement,
            tokens,
            (line, col, ordinal),
            procedural_body,
            (&table_positions, creation_namespace.active_search_path()),
            &mut facts.schema_events,
        );
        match statement {
            Statement::CreateIndex(index) => {
                facts
                    .indexes
                    .push(indexes::from_create_index(line, ordinal, index));
            }
            Statement::Drop {
                object_type: ObjectType::Index,
                names,
                ..
            } => {
                facts
                    .dropped_indexes
                    .extend(indexes::from_drop(line, ordinal, names));
            }
            Statement::Drop {
                object_type: ObjectType::Table,
                names,
                ..
            } => {
                facts
                    .dropped_tables
                    .extend(indexes::from_drop(line, ordinal, names));
            }
            Statement::CreateTable(table) => {
                let table_name = relation_name(&table.name);
                facts
                    .indexes
                    .extend(indexes::covering_from_table(table, line, ordinal));
                constraints::collect_create_table_fks(
                    line,
                    &table_name,
                    table,
                    &mut facts.foreign_keys,
                );
            }
            Statement::AlterTable(alter) => {
                constraints::collect_alter_table(line, ordinal, alter, &mut facts);
                facts
                    .indexes
                    .extend(indexes::alter_columns(alter, line, ordinal));
            }
            _ => {}
        }
        if !procedural_body {
            barriers.record(statement, position, ordinal, &mut facts);
        }
    }
    if !procedural_body {
        barriers.finish(&mut facts.definition_events);
    }
    dynamic_merge::append(sql, &mut facts, &mut search_path_ops, trigger);
    facts.trigger_row_lock_lines.sort_unstable();
    facts.trigger_row_lock_lines.dedup();
    let expire = !procedural_body && !trigger.nested;
    if let Some(ddl) = &mut facts.ddl_projection {
        table_positions.project_facts(ddl, expire);
    }
    table_positions.project_facts(&mut facts, expire);
    (facts, search_path_ops)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod constraint_index_positions_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
