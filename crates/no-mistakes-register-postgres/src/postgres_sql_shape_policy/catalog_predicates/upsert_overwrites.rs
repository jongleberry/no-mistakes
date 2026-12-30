use super::{
    locations::CatalogSite, Checks, PreparedSqlFragment, SqlFactSite, SqlStatementFileFacts,
};
use no_mistakes_core::codebase::postgres::SqlVerdictStatus;
use no_mistakes_postgres_rules::sql_shape_policy::catalog::overwrites_all;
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
