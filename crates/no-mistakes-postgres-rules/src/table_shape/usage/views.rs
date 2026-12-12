use anyhow::Result;
use no_mistakes_postgres_engine::{CatalogObjectRef, SchemaCatalog};
use no_mistakes_postgres_sql::{decoded_parts, usage::SqlCatalogUsage};
use sqlparser::ast::Statement;

pub(super) fn collect(catalog: &SchemaCatalog) -> Result<SqlCatalogUsage> {
    let mut view_reads = SqlCatalogUsage::default();
    for view in catalog.views() {
        let query = catalog.try_view_query(&view.name).map_err(|error| {
            let object = if view.materialized {
                CatalogObjectRef::MaterializedView(view.name.clone())
            } else {
                CatalogObjectRef::View(view.name.clone())
            };
            let Some(origin) = catalog.migration_object_location(&object.to_string()) else {
                return anyhow::Error::new(error);
            };
            anyhow::Error::new(error).context(format!(
                "{}:{}: {object}: write-only columns cannot be checked because replay could not prove this view definition",
                origin.file, origin.line
            ))
        })?;
        // Recovery can prove that a bare name is a row, not a scalar column.
        let mut reads = catalog.recovered_view_usage(&view.name).map_or_else(
            || SqlCatalogUsage::collect(&[Statement::Query(Box::new((*query).clone()))]),
            |usage| (*usage).clone(),
        );
        // A routine can read application rows outside the selected catalog.
        if reads.functions.is_empty()
            && !reads.relations.is_empty()
            && reads.relations.iter().all(|source| {
                matches!(decoded_parts(source).as_slice(), [schema, _] if schema == "pg_catalog")
                    && catalog.relation(source).is_none()
            })
        {
            reads.columns.clear();
        }
        view_reads.merge(&reads);
    }
    Ok(view_reads)
}

#[cfg(test)]
mod tests;
