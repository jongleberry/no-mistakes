use anyhow::Result;
use no_mistakes_postgres_engine::{CatalogObjectRef, CatalogView, SchemaCatalog};
use no_mistakes_postgres_sql::{decoded_parts, usage::SqlCatalogUsage};
use sqlparser::ast::Statement;
use std::borrow::Cow;

pub(super) fn collect(catalog: &SchemaCatalog) -> Result<SqlCatalogUsage> {
    collect_with(catalog, collect_query)
}

fn collect_with(
    catalog: &SchemaCatalog,
    mut scan: impl FnMut(&SchemaCatalog, &CatalogView) -> Result<SqlCatalogUsage>,
) -> Result<SqlCatalogUsage> {
    let mut view_reads = SqlCatalogUsage::default();
    for view in catalog.views() {
        let recovered = catalog.recovered_view_reads(&view.name);
        let mut reads = match recovered.as_deref() {
            Some(reads) => Cow::Borrowed(reads),
            None => Cow::Owned(scan(catalog, view)?),
        };
        // A routine can read application rows outside the selected catalog.
        if reads.functions.is_empty()
            && !reads.relations.is_empty()
            && reads.relations.iter().all(|source| {
                matches!(decoded_parts(source).as_slice(), [schema, _] if schema == "pg_catalog")
                    && catalog.relation(source).is_none()
            })
        {
            reads.to_mut().columns.clear();
        }
        view_reads.merge(&reads);
    }
    Ok(view_reads)
}

fn collect_query(catalog: &SchemaCatalog, view: &CatalogView) -> Result<SqlCatalogUsage> {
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
    Ok(SqlCatalogUsage::collect(&[Statement::Query(Box::new(
        (*query).clone(),
    ))]))
}

#[cfg(test)]
mod tests;
