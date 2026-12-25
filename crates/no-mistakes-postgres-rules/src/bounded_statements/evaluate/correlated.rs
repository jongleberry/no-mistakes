use super::super::view_bounds::ViewBounds;
use super::{lateral, may_read_outer, Evaluation};
use no_mistakes_postgres_engine::statements::{
    SqlBoundItem, SqlBoundItemKind, SqlBoundPin, SqlBoundQuery, SqlPinSource,
};
use no_mistakes_postgres_engine::SchemaCatalog;
use std::borrow::Cow;

mod project;
mod project_bare;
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
                        let allow_bare_outer = pin.expression.is_some()
                            || matches!(item.kind, SqlBoundItemKind::Query(_));
                        Some(pin_query(
                            inner,
                            pin,
                            &query.items,
                            allow_bare_outer,
                            catalog,
                            views,
                            precise_columns,
                        ))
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
    allow_bare_outer: bool,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    precise_columns: bool,
) -> Evaluation {
    let projected = if allow_bare_outer && may_read_outer(&pin.reads, catalog) {
        project_bare::project(inner, &pin.reads, catalog)
    } else {
        Cow::Borrowed(inner)
    };
    let projected = if !pin.qualified_reads.is_empty()
        && lateral::qualified_dependencies(&pin.qualified_reads, outer, catalog).is_some()
    {
        match project(&projected, &pin.qualified_reads, catalog, views) {
            Cow::Owned(query) => Cow::Owned(query),
            Cow::Borrowed(_) => projected,
        }
    } else {
        projected
    };
    super::evaluate(&projected, catalog, views, precise_columns, None)
}
