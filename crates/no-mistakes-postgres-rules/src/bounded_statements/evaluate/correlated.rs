use super::super::view_bounds::ViewBounds;
use super::{lateral, may_read_outer, Evaluation};
use no_mistakes_postgres_engine::statements::{
    SqlBareRead, SqlBoundItem, SqlBoundItemKind, SqlBoundPin, SqlBoundQuery, SqlPinSource,
};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, Expr};
use sqlparser::tokenizer::Location;
use std::borrow::Cow;
use std::collections::BTreeSet;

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
                        // A bare outer column has no known relation, so a key on it cannot be
                        // proved. Skip judging unless every bare outer read site is a non-pin comparison.
                        let skip = (pin.expression.is_some()
                            || matches!(item.kind, SqlBoundItemKind::Query(_)))
                            && may_read_outer(&pin.reads, catalog)
                            && bare_outer_hides_key(inner, &pin.reads, catalog);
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

/// A bare outer column can only hide a key when it could pin a relation. If every outer bare
/// read site only appears inside a `<>` conjunct (such as `o.status <> label`), judge the query.
fn bare_outer_hides_key(
    inner: &SqlBoundQuery,
    reads: &[SqlBareRead],
    catalog: &SchemaCatalog,
) -> bool {
    let mut non_pin = BTreeSet::new();
    collect_non_pin_sites(inner, &mut non_pin);
    reads
        .iter()
        .filter(|read| may_read_outer(std::slice::from_ref(read), catalog))
        .any(|read| read.sites.is_empty() || read.sites.iter().any(|site| !non_pin.contains(site)))
}

fn collect_non_pin_sites(query: &SqlBoundQuery, out: &mut BTreeSet<Location>) {
    for item in &query.items {
        for predicate in &item.predicate_conjuncts {
            if let Expr::BinaryOp {
                left,
                op: BinaryOperator::NotEq,
                right,
            } = unwrap_expr(predicate)
            {
                for side in [left.as_ref(), right.as_ref()] {
                    if let Expr::Identifier(ident) = unwrap_expr(side) {
                        out.insert(ident.span.start);
                    }
                }
            }
        }
    }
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
