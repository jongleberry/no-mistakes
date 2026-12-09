use super::Reports;
use crate::config::v2::Unanalyzable;
use no_mistakes_postgres_engine::{OpaqueSchemaStatement, SchemaCoverageCategory as Category};

pub(in super::super) fn migration_gaps(
    reports: &mut Reports,
    statements: &[OpaqueSchemaStatement],
    rule: &str,
    policy: Unanalyzable,
) {
    let (messages, prefix) = match policy {
        Unanalyzable::Report => (&mut reports.errors, "Error: "),
        Unanalyzable::Advise => (&mut reports.warnings, ""),
        Unanalyzable::Ignore => return,
    };
    let relevant: &[Category] = match rule {
        // Broad replay gaps include Columns. They can invalidate row types
        // appearing in signatures even though replay has no routine category.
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
    for statement in statements.iter().filter(|statement| {
        statement
            .categories
            .iter()
            .any(|category| relevant.contains(category))
    }) {
        messages.insert(format!(
            "{prefix}PostgreSQL schema evidence unavailable at {}:{}: {}",
            statement.file, statement.line, statement.reason
        ));
    }
}
