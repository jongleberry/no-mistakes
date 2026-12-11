use super::Reports;
use crate::config::v2::Unanalyzable;
use no_mistakes_postgres_engine::{SchemaCoverageCategory as Category, SchemaState};

pub(in super::super) fn migration_gaps(
    reports: &mut Reports,
    state: &SchemaState,
    rule: &str,
    schema: Option<&str>,
    policy: Unanalyzable,
) {
    let (messages, prefix) = match policy {
        Unanalyzable::Report => (&mut reports.errors, "Error: "),
        Unanalyzable::Advise => (&mut reports.warnings, ""),
        Unanalyzable::Ignore => return,
    };
    let relevant: &[Category] = match rule {
        "postgres-duplicate-function-body" => &[Category::Columns],
        "postgres-column-requires-trigger" => {
            &[Category::Columns, Category::Triggers, Category::Partitions]
        }
        "postgres-materialized-view-shape" => &[
            Category::Columns,
            Category::Constraints,
            Category::Indexes,
            Category::Partitions,
        ],
        _ => &Category::ALL,
    };
    let include_routines = rule == "postgres-duplicate-function-body";
    for (_, statement) in state
        .opaque_statements
        .iter()
        .enumerate()
        .filter(|(index, statement)| {
            if include_routines {
                if let Some(applies) = state.opaque_routine_applies(*index, schema) {
                    return applies;
                }
            }
            statement
                .categories
                .iter()
                .any(|category| relevant.contains(category))
        })
    {
        let message = super::escape_controls(&format!(
            "{prefix}PostgreSQL schema evidence unavailable at {}:{}: {}",
            statement.file, statement.line, statement.reason
        ));
        let mut escaped = String::with_capacity(message.len());
        crate::text::escape_workflow_log_line(&message, &mut escaped);
        messages.insert(escaped);
    }
}
