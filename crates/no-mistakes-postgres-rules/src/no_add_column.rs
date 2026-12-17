use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod compile;
pub use compile::{compile_options, CompiledOptions, Options as RuleOptions};

pub const RULE_ID: &str = "postgres-no-add-column";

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
    usage: &AllowUsage,
) -> Vec<RuleFinding> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let mut findings = Vec::new();
    let mut unique_allowed_migrations = BTreeSet::new();
    for migration in allowed_migrations {
        if unique_allowed_migrations.insert(migration.clone()) {
            continue;
        }
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: migration.path.clone(),
            line: 1,
            message: format!(
                "duplicate postgres-no-add-column allowedMigrations entry: {}",
                allowed_migration_target(migration)
            ),
            import: None,
            target: Some(allowed_migration_target(migration)),
        });
    }
    let mut first_entry = BTreeMap::new();
    for (index, migration) in allowed_migrations.iter().enumerate() {
        first_entry.entry(migration.clone()).or_insert(index);
    }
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
            if remaining_allowed_migrations.remove(&actual) {
                if let Some(index) = first_entry.get(&actual) {
                    usage.mark(*index);
                }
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
    findings
}

pub fn allowed_migration_target(migration: &AllowedMigration) -> String {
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
