use super::{
    locations::CatalogSite, Checks, PreparedSqlFragment, SqlFactSite, SqlStatementFileFacts,
};
use crate::codebase::postgres::{
    CatalogTable, SqlConflictArbiter, SqlInsertFact, SqlOnConflictAction, SqlVerdictStatus,
};

use no_mistakes_postgres_sql::idents::{catalog_name_key, relation_part_key};

fn overwrites_all(insert: &SqlInsertFact, table: &CatalogTable) -> bool {
    let Some(conflict) = insert
        .on_conflict
        .as_ref()
        .filter(|conflict| insert.executed && conflict.action == SqlOnConflictAction::DoUpdate)
    else {
        return false;
    };
    let key = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) => columns.iter().map(String::as_str).collect(),
        SqlConflictArbiter::Constraint(name) => {
            let Some(index) = table.indexes.iter().find(|index| {
                catalog_name_key(&index.name) == relation_part_key(name)
                    && index.constraint_backed
                    && index.unique
                    && index.immediate
                    && index.valid
                    && index.ready
                    && index.live
            }) else {
                return false;
            };
            let Some(columns) = index
                .keys
                .iter()
                .map(|key| key.column.as_deref())
                .collect::<Option<Vec<_>>>()
            else {
                return false;
            };
            columns
        }
        _ => return false,
    };
    if key.is_empty()
        || !key
            .iter()
            .all(|column| table.columns.iter().any(|entry| entry.name == *column))
    {
        return false;
    }

    let mut payload = insert
        .target_columns
        .iter()
        .filter(|column| !key.contains(&column.as_str()))
        .peekable();
    payload.peek().is_some()
        && payload.all(|column| {
            table
                .columns
                .iter()
                .any(|entry| entry.name == *column && entry.generated.is_none())
                && insert.overwritten_columns.contains(column)
        })
}

impl Checks<'_> {
    pub(super) fn advise_upserts(
        &self,
        file: &str,
        source: Option<&str>,
        statements: &SqlStatementFileFacts,
        fragment: Option<&PreparedSqlFragment>,
    ) {
        for (index, insert) in statements.inserts.iter().enumerate() {
            let Some(table) = self.catalog.relation(&insert.catalog_table) else {
                continue;
            };
            if self
                .opts
                .upsert_overwrite_reasons
                .iter()
                .any(|(relation, reason)| {
                    !reason.trim().is_empty()
                        && self.catalog.same_relation(relation, &insert.catalog_table)
                })
                || !overwrites_all(insert, table)
            {
                continue;
            }
            let location = CatalogSite::new(
                statements,
                fragment,
                &SqlFactSite::Insert(index),
                insert.line,
                source,
            );
            self.advise(
                file,
                source,
                &location,
                super::ShapeAdvice {
                    subcheck: super::super::UPSERT_OVERWRITES_ALL,
                    status: SqlVerdictStatus::Violation,
                    subject: format!("table:{}", table.name),
                    message: format!(
                        "The upsert replaces every inserted non-key column on {}. Update only the columns this writer owns, or document why it owns the whole row.",
                        table.name,
                    ),
                },
            );
        }
    }
}
