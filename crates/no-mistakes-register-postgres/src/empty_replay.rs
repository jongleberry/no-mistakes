//! A migration replay that declares no table turns table-dependent checks off.
//! The decision and the message live here; each rule says what it would have judged.
use crate::postgres::{SchemaCatalog, SqlSchemaFileFacts};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::rules::RuleFinding;

mod applications;
pub(crate) use applications::{application_finding, Application, Probe};

/// Migrations were asked for, nothing declared a table, and the rule had something to judge.
pub(crate) fn turned_off(
    asked: bool,
    replayed: Option<&SchemaCatalog>,
    selected_declares_table: bool,
    judged: impl FnOnce() -> Result<bool>,
) -> Result<bool> {
    Ok(asked
        && !replayed.is_some_and(|catalog| catalog.tables().next().is_some())
        && !selected_declares_table
        && judged()?)
}

/// One finding for the whole rule, on its config entry: every table is equally unknown.
pub(crate) fn finding(
    anchor: &ConfigAnchor,
    rule_id: &str,
    unchecked: &str,
    tables: &str,
    target: Option<&str>,
) -> RuleFinding {
    let line = anchor.rule_line();
    let message = format!(
        "{}:{line}: {unchecked}: replaying the migrations selected by \
         postgresCatalog.sqlInclude (or the project's postgres.sqlInclude) proves no table, and \
         no selected file creates one. Point sqlInclude at the migrations that create {tables}, \
         set postgresCatalog.schema to the schema that holds them, or set \
         schemaCatalogPath to a saved catalog.",
        anchor.file()
    );
    anchor.emit(rule_id, line, message, None, target.map(str::to_owned))
}

/// Whether a selected file creates a table that outlives its session.
fn creates_lasting_table(facts: &CheckFactMap, path: &std::path::Path) -> Result<bool> {
    use no_mistakes_postgres_sql::SqlTableSchemaEvent;
    let lasting = |file: &SqlSchemaFileFacts| {
        if !file.table_events_collected {
            return !file.tables.is_empty();
        }
        file.table_events.iter().any(|event| {
            matches!(
                event,
                SqlTableSchemaEvent::Create {
                    temporary: false,
                    ..
                }
            )
        })
    };
    Ok(facts.postgres_readable_schema(path)?.is_some_and(lasting))
}
