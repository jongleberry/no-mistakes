use super::super::view_bounds::ViewBounds;
use super::{lateral, may_read_outer, Evaluation};
use no_mistakes_postgres_engine::statements::{
    SqlBoundItem, SqlBoundItemKind, SqlBoundPin, SqlBoundQuery, SqlPinSource,
};
use no_mistakes_postgres_engine::SchemaCatalog;
use std::borrow::Cow;

mod bare_key;
mod project;
pub(super) use project::project;

pub(super) fn nested(
    item: &SqlBoundItem,
    preceding: &[SqlBoundItem],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    precise_columns: bool,
) -> Option<Evaluation> {
    let SqlBoundItemKind::Query(inner) = &item.kind else {
        return None;
    };
    let projected = if lateral::dependencies(item, preceding, catalog).is_some() {
        project(inner, &item.lateral_qualified_reads, catalog, views)
    } else {
        Cow::Borrowed(inner)
    };
    Some(super::evaluate(
        &projected,
        catalog,
        views,
        precise_columns,
        None,
    ))
}

pub(super) fn pin_queries(
    query: &SqlBoundQuery,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    precise_columns: bool,
) -> Vec<Vec<Option<Evaluation>>> {
    query
        .items
        .iter()
        .map(|item| {
            item.pins
                .iter()
                .map(|pin| match &pin.source {
                    SqlPinSource::Query(inner)
                    | SqlPinSource::ReadQuery(inner)
                    | SqlPinSource::ArrayQuery(inner) => {
                        // A bare outer column has no known relation, so skip judging only when
                        // one can fix a unique key (or projected view key) via `=`, `IN`, or
                        // `IS NOT DISTINCT FROM`.
                        let skip = (pin.expression.is_some()
                            || matches!(item.kind, SqlBoundItemKind::Query(_)))
                            && may_read_outer(&pin.reads, catalog)
                            && bare_key::hides_key(inner, &pin.reads, catalog, views);
                        (!skip).then(|| {
                            pin_query(inner, pin, &query.items, catalog, views, precise_columns)
                        })
                    }
                    _ => None,
                })
                .collect()
        })
        .collect()
}

pub(super) fn pin_query(
    inner: &SqlBoundQuery,
    pin: &SqlBoundPin,
    outer: &[SqlBoundItem],
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    precise_columns: bool,
) -> Evaluation {
    let projected = if !pin.qualified_reads.is_empty()
        && lateral::qualified_dependencies(&pin.qualified_reads, outer, catalog).is_some()
    {
        project(inner, &pin.qualified_reads, catalog, views)
    } else {
        Cow::Borrowed(inner)
    };
    super::evaluate(&projected, catalog, views, precise_columns, None)
}
