use super::super::view_bounds::ViewBounds;
use super::{driven, reads::relation_offender, Evaluation, Offender};
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlBoundInputMode, SqlBoundItemKind, SqlBoundQuery,
};

pub(super) fn proven_bounded(
    query: &SqlBoundQuery,
    target: usize,
    evaluation: &Evaluation,
    catalog: &SchemaCatalog,
) -> bool {
    super::reads::proven_capped(query, catalog) || evaluation.items[target]
}

pub(super) fn offenders(
    query: &SqlBoundQuery,
    target: usize,
    evaluation: &Evaluation,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Vec<Offender> {
    if proven_bounded(query, target, evaluation, catalog) {
        return Vec::new();
    }
    if let Some(roots) = driven::roots(query, target, &evaluation.offenders, catalog) {
        return roots;
    }
    let item = &query.items[target];
    match &item.kind {
        SqlBoundItemKind::Table(name) => {
            relation_offender(name, item.line, item.column, catalog, views)
                .map(|mut offender| {
                    offender.staged_key = staged_key(query, target, name, catalog);
                    if let Some(super::keys::Credit::Over(product)) =
                        evaluation.credits.get(target).copied().flatten()
                    {
                        offender.domain_over = Some(product);
                    }
                    offender
                })
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

pub(super) fn project(
    query: &SqlBoundQuery,
    mut evaluation: Evaluation,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Evaluation {
    if query.input_mode == SqlBoundInputMode::Returning {
        evaluation.bounded = super::reads::proven_capped(query, catalog) || evaluation.items[0];
        evaluation.offenders = offenders(query, 0, &evaluation, catalog, views);
    }
    evaluation
}

/// A single staging row must supply the entire key. This explains a finding
/// without granting any cardinality credit to a session-private relation.
fn staged_key(query: &SqlBoundQuery, target: usize, name: &str, catalog: &SchemaCatalog) -> bool {
    use no_mistakes_postgres_sql::decoded_parts;

    let item = &query.items[target];
    let Some(key) = catalog
        .bounded_relation(name)
        .and_then(|table| table.primary_key.as_ref())
    else {
        return false;
    };
    if key.is_empty()
        || !item.column_aliases.is_empty()
        || (!item.only && catalog.has_inheritance_descendants(name))
    {
        return false;
    }
    query.items.iter().enumerate().any(|(index, source)| {
        matches!(&source.kind, SqlBoundItemKind::Table(table)
            if matches!(decoded_parts(table).as_slice(), [schema, _] if schema == "pg_temp"))
            && key.iter().all(|column| joined_column(item, column, index))
    })
}

fn joined_column(item: &super::SqlBoundItem, column: &str, index: usize) -> bool {
    use no_mistakes_postgres_engine::statements::SqlPinSource;

    item.pins.iter().any(|pin| {
        pin.column == column
            && pin.alternative.is_none()
            && pin.expression.is_none()
            && !pin.unqualified_candidate
            && pin.peer_column.is_some()
            && matches!(&pin.source, SqlPinSource::Items(ids) if ids.as_slice() == [index])
    })
}
