use super::super::keys::key_pins;
use super::super::qualified;
use super::ViewBounds;
use no_mistakes_postgres_engine::catalog::decoded_parts;
use no_mistakes_postgres_engine::statements::{
    SqlBoundItem, SqlBoundItemKind, SqlBoundQuery, SqlPinSource, SqlQualifiedRead,
};
use no_mistakes_postgres_engine::SchemaCatalog;
use std::borrow::Cow;

pub(in super::super) fn project<'a>(
    inner: &'a SqlBoundQuery,
    outer_reads: &[SqlQualifiedRead],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Cow<'a, SqlBoundQuery> {
    let mut projected = Cow::Borrowed(inner);
    for (item_index, item) in inner.items.iter().enumerate() {
        match &item.kind {
            SqlBoundItemKind::Table(name) => {
                project_table(
                    &mut projected,
                    item_index,
                    item,
                    name,
                    outer_reads,
                    catalog,
                    views,
                );
            }
            SqlBoundItemKind::Query(nested) => {
                if item.set_operation_arm {
                    if let Cow::Owned(nested) = project(nested, outer_reads, catalog, views) {
                        projected.to_mut().items[item_index].kind = SqlBoundItemKind::Query(nested);
                    }
                    continue;
                }
                // Only LATERAL items carry these reads. Strip inherited drivers at
                // their own boundary, then let the child resolve its nearer drivers.
                let inherited: Vec<_> = item
                    .lateral_qualified_reads
                    .iter()
                    .filter(|read| approved(read, outer_reads, catalog))
                    .cloned()
                    .collect();
                if inherited.is_empty() {
                    // A condition on an output column moves into the query that projects it.
                    let visible = visible(inner, outer_reads);
                    if let Cow::Owned(nested) = project(nested, &visible, catalog, views) {
                        projected.to_mut().items[item_index].kind = SqlBoundItemKind::Query(nested);
                    }
                    continue;
                }
                if let Cow::Owned(nested) = project(nested, &inherited, catalog, views) {
                    projected.to_mut().items[item_index].kind = SqlBoundItemKind::Query(nested);
                }
                projected.to_mut().items[item_index]
                    .lateral_qualified_reads
                    .retain(|read| !approved(read, outer_reads, catalog));
            }
            _ => {}
        }
    }
    project_pin_queries(&mut projected, inner, outer_reads, catalog, views);
    projected
}

fn project_table(
    projected: &mut Cow<'_, SqlBoundQuery>,
    item_index: usize,
    item: &SqlBoundItem,
    name: &str,
    outer_reads: &[SqlQualifiedRead],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) {
    let on_key = key_pins(item, name, catalog, views);
    for (pin_index, pin) in item.pins.iter().enumerate() {
        if on_key[pin_index]
            && pin
                .qualified_reads
                .iter()
                .any(|read| approved(read, outer_reads, catalog))
        {
            projected.to_mut().items[item_index].pins[pin_index]
                .qualified_reads
                .retain(|read| !approved(read, outer_reads, catalog));
        }
    }
}

/// Subqueries of this level that compare with the same enclosing row.
fn project_pin_queries(
    projected: &mut Cow<'_, SqlBoundQuery>,
    inner: &SqlBoundQuery,
    outer_reads: &[SqlQualifiedRead],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) {
    let visible = visible(inner, outer_reads);
    if visible.is_empty() {
        return;
    }
    for (item_index, item) in inner.items.iter().enumerate() {
        for (pin_index, pin) in item.pins.iter().enumerate() {
            let (SqlPinSource::Query(query)
            | SqlPinSource::ReadQuery(query)
            | SqlPinSource::ArrayQuery(query)) = &pin.source
            else {
                continue;
            };
            if let Cow::Owned(query) = project(query, &visible, catalog, views) {
                let source = &mut projected.to_mut().items[item_index].pins[pin_index].source;
                *source = match source {
                    SqlPinSource::ArrayQuery(_) => SqlPinSource::ArrayQuery(query),
                    SqlPinSource::ReadQuery(_) => SqlPinSource::ReadQuery(query),
                    _ => SqlPinSource::Query(query),
                };
            }
        }
    }
}

/// A relation of this level hides an enclosing one with its name.
fn visible(inner: &SqlBoundQuery, outer_reads: &[SqlQualifiedRead]) -> Vec<SqlQualifiedRead> {
    outer_reads
        .iter()
        .filter(|read| !inner.items.iter().any(|item| answers(item, read)))
        .cloned()
        .collect()
}

fn answers(item: &SqlBoundItem, read: &SqlQualifiedRead) -> bool {
    let qualifier = decoded_parts(&read.qualifier);
    let table = match &item.kind {
        SqlBoundItemKind::Table(name) => decoded_parts(name).pop(),
        _ => None,
    };
    item.alias.as_ref() == qualifier.last() || table.as_ref() == qualifier.last()
}

fn approved(
    read: &SqlQualifiedRead,
    outer_reads: &[SqlQualifiedRead],
    catalog: &SchemaCatalog,
) -> bool {
    outer_reads
        .iter()
        .any(|outer| outer.qualifier == read.qualifier && outer.scopes.starts_with(&read.scopes))
        && qualified::reads_outer(std::slice::from_ref(read), catalog)
}
