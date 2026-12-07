use super::schema::relation_name;
use super::types::SqlSchemaFileFacts;
use sqlparser::ast::{ObjectName, ObjectType, Statement};
mod constraints;
mod definitions;
mod dynamic;
mod dynamic_merge;
mod identifiers;
mod indexes;
mod locating;
pub(super) use locating::qualified_relation;
pub(crate) use locating::statement_keyword_position;
mod predicate;
mod recovery;
mod statements;
mod table_events;
mod trigger_locks;
#[doc(hidden)]
pub use recovery::recovery_failures;
pub(crate) use trigger_locks::{body_facts as extract_migration_body_facts, TriggerSource};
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
    let mut facts = extract_parsed_migration_facts(
        sql,
        statements,
        failures,
        tokens,
        statement_locations,
        false,
        TriggerSource::default(),
    );
    facts.function_calls.extend_from_slice(functions);
    facts
}

pub(crate) use statements::policy_facts_with_locations;
#[doc(hidden)]
pub use statements::{collect_query_complexity, SUPPORTED_KINDS, TRANSACTION_CONTROL_KINDS};

fn extract_parsed_migration_facts(
    sql: &str,
    statements: &[Statement],
    failures: &[super::types::SqlUnanalyzableStatement],
    tokens: &[&[sqlparser::tokenizer::TokenWithSpan]],
    statement_locations: Option<&[sqlparser::tokenizer::Location]>,
    procedural_body: bool,
    trigger: TriggerSource<'_>,
) -> SqlSchemaFileFacts {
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
    let mut barriers = definitions::Barriers::new(statements::record_migration_policy(
        sql,
        &mut facts,
        transactions,
    ));
    let mut identifier_locations = identifiers::Locations::new(sql);
    facts
        .declared_identifiers
        .extend(identifier_locations.unparsed_declarations());
    let mut table_positions = table_events::Positions::new(sql);
    let mut creation_namespace = table_events::CreationNamespace::default();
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
        statements::record(line, statement, tokens, procedural_body, &mut facts);
        if !procedural_body {
            barriers.record(statement, position, &mut facts.definition_events);
        }
        if creation_namespace.observe(statement) && !procedural_body {
            facts.search_path_changes.insert(
                (line, position.column.max(1) as usize),
                creation_namespace.at_create(),
            );
        }
        table_events::record(
            statement,
            &mut table_positions,
            &mut facts.table_events,
            &creation_namespace,
        );
        let schema_order =
            table_positions.statement_order_at(line, position.column.max(1) as usize, ordinal);
        let executed = table_positions.executed(&schema_order);
        if executed
            || (table_positions.conditional(&schema_order)
                && !matches!(statement, Statement::Execute { .. }))
        {
            let start = facts.schema_events.len();
            crate::schema_state::extract::record_statement(
                statement,
                tokens,
                line,
                schema_order,
                procedural_body,
                &mut facts.schema_events,
            );
            if !executed {
                dynamic_merge::conditional::record_uncertainty(&mut facts.schema_events[start..]);
            }
        }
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
                    .extend(indexes::from_drop_index(line, ordinal, names));
            }
            Statement::Drop {
                object_type: ObjectType::Table,
                names,
                ..
            } => {
                facts
                    .dropped_tables
                    .extend(indexes::from_drop_table(line, ordinal, names));
            }
            Statement::CreateTable(table) => {
                let table_name = relation_name(&table.name);
                facts.indexes.extend(indexes::covering_from_table(
                    &qualified_relation(&table.name),
                    table,
                ));
                constraints::collect_create_table_fks(
                    line,
                    &table_name,
                    table,
                    &mut facts.foreign_keys,
                );
            }
            Statement::AlterTable(alter) => {
                constraints::collect_alter_table(line, alter, &mut facts)
            }
            _ => {}
        }
    }
    if !procedural_body {
        barriers.finish(&mut facts.definition_events);
    }
    dynamic_merge::append(sql, &mut facts, trigger);
    facts.trigger_row_lock_lines.sort_unstable();
    facts.trigger_row_lock_lines.dedup();
    if let Some(ddl) = &mut facts.ddl_projection {
        ddl.unanalyzable_statements.sort_by_key(|item| item.line);
        table_positions.apply_transaction_projection(&mut ddl.table_events);
        table_positions.apply_schema_event_projection(&mut ddl.schema_events);
    }
    facts.unanalyzable_statements.sort_by_key(|item| item.line);
    table_positions.apply_transaction_projection(&mut facts.table_events);
    table_positions.apply_schema_event_projection(&mut facts.schema_events);
    facts
}

pub(super) fn relation(name: &ObjectName) -> String {
    relation_name(name)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
