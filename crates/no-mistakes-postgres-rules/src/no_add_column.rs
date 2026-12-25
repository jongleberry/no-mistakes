use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::config_entries::{stale_message, ConfigEntries};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use std::path::Path;

mod compile;
pub use compile::{compile_options, CompiledOptions, Options as RuleOptions};

pub const RULE_ID: &str = "postgres-no-add-column";
const ALLOWED_MIGRATIONS: &str = "allowedMigrations";

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AllowedMigration {
    pub path: String,
    pub table: String,
    pub column: String,
    pub data_type: String,
    pub nullable: bool,
    pub default: Option<String>,
}

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    allowed_migrations: &[AllowedMigration],
    config: &ConfigEntries,
) -> Vec<RuleFinding> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let mut findings = Vec::new();
    let mut unique_allowed_migrations = BTreeMap::new();
    for (index, migration) in allowed_migrations.iter().enumerate() {
        let Entry::Vacant(entry) = unique_allowed_migrations.entry(migration.clone()) else {
            let target = allowed_migration_target(migration);
            findings.push(config.finding(
                RULE_ID,
                (ALLOWED_MIGRATIONS, index),
                format!("duplicate {RULE_ID} {ALLOWED_MIGRATIONS} entry: {target}; remove one of the two entries"),
                target,
            ));
            continue;
        };
        entry.insert(index);
    }
    // Duplicate entries are findings, not additional one-to-one allowances. Keeping
    // only unique entries here prevents a duplicate from also being reported stale.
    let mut remaining_allowed_migrations = unique_allowed_migrations;
    for file in &facts {
        let rel = relative_slash_path(root, &file.path);
        for column in &file.add_columns {
            let actual = AllowedMigration {
                path: rel.clone(),
                table: column.table_name.clone(),
                column: column.column_name.clone(),
                data_type: column.data_type.clone(),
                nullable: column.nullable,
                default: column.default.clone(),
            };
            if remaining_allowed_migrations.remove(&actual).is_some() {
                continue;
            }
            let message = if allowed_migrations.is_empty() {
                format!(
                    "{rel}:{}: migration files must not use ALTER TABLE ADD COLUMN; fold the column into the original CREATE TABLE definition",
                    column.line.max(1)
                )
            } else {
                format!(
                    "{rel}:{}: ALTER TABLE ADD COLUMN does not match an allowedMigrations entry; update the exact path, table, column, type, nullable, and default fields or fold the column into the original CREATE TABLE definition",
                    column.line.max(1)
                )
            };
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: column.line.max(1),
                message,
                import: None,
                target: Some(format!("{}.{}", column.table_name, column.column_name)),
            });
        }
    }
    let checked = facts
        .iter()
        .filter(|file| file.unanalyzable_statements.is_empty())
        .map(|file| relative_slash_path(root, &file.path))
        .collect::<BTreeSet<_>>();
    findings.extend(
        remaining_allowed_migrations
            .iter()
            .filter(|(migration, _)| checked.contains(&migration.path))
            .map(|(migration, index)| {
                let target = allowed_migration_target(migration);
                let message = stale_message(RULE_ID, ALLOWED_MIGRATIONS, &target);
                config.finding(RULE_ID, (ALLOWED_MIGRATIONS, *index), message, target)
            }),
    );
    findings
}

fn allowed_migration_target(migration: &AllowedMigration) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        migration.path,
        migration.table,
        migration.column,
        migration.data_type,
        migration.nullable,
        migration.default.as_deref().unwrap_or("<none>")
    )
}
