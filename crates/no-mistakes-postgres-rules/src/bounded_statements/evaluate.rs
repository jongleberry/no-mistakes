//! Decide, against a schema catalog, whether a statement's rows are bounded.
use super::view_bounds::{ViewBoundMode, ViewBounds};
use no_mistakes_postgres_engine::statements::{
    SqlBoundInputMode, SqlBoundItem, SqlBoundItemKind, SqlBoundQuery,
};
use no_mistakes_postgres_engine::{CatalogObjectRef, SchemaCatalog};
mod accepts;
pub use accepts::DomainAccept;
mod body_reads;
mod correlated;
mod driven;
mod keys;
pub(super) use keys::{check_qualifiers, names_column};
mod lateral;
mod lookup;

mod outer_reads;
mod ownership;
mod possible_temporary;
mod propagation;
mod qualified;
mod reads;
#[cfg(test)]
mod recursive_domain_tests;
mod scalar_output;
mod scalar_reads;
mod settle;
mod singleton;
mod statement;
mod target;
mod view_key;
use outer_reads::may_read_outer;
pub use view_key::{has_reportable_shape, visible_key};

/// A catalog relation that a statement can read or change in unbounded numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offender {
    pub complete_set_input: bool,
    pub(super) staged_key: bool,
    /// The catalog's name for the table, or the queried name under
    /// `assume_tables` when the catalog does not know it.
    pub table: String,
    pub object: CatalogObjectRef,
    pub line: usize,
    pub column: usize,
    blocking_input: bool,
    /// Unique-key domain product that exceeded `maxDomainRows`.
    pub domain_over: Option<u64>,
}

struct Evaluation {
    /// A `LIMIT`, a pure aggregate, or every FROM item bounded.
    bounded: bool,
    /// Per FROM item: whether that item is bounded.
    items: Vec<bool>,
    finite_outputs: Option<Vec<bool>>,
    offenders: Vec<Offender>,
    credits: Vec<Option<keys::Credit>>,
    accepts: Vec<accepts::DomainAccept>,
}

pub use statement::{judgment_with_views, variant_judgment_with_views, Judgment};
pub use statement::{offenders_with_views, variant_offenders_with_views};

pub(super) use lookup::bound as bound_lookup_items;

fn evaluate(
    query: &SqlBoundQuery,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    precise_columns: bool,
    write_target: Option<usize>,
) -> Evaluation {
    if query.input_mode == SqlBoundInputMode::Skipped {
        return Evaluation {
            bounded: true,
            items: vec![true; query.items.len()],
            finite_outputs: None,
            offenders: Vec::new(),
            credits: vec![None; query.items.len()],
            accepts: Vec::new(),
        };
    }
    let nested: Vec<Option<Evaluation>> = query
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            correlated::nested(item, &query.items[..index], catalog, views, precise_columns)
        })
        .collect();
    let pin_subqueries = correlated::pin_queries(query, catalog, views, precise_columns);
    let pin_arrays = super::arrays::pin_sources(query, catalog);
    let owners = ownership::owners(&query.items, catalog);
    let mut bounded: Vec<bool> = query
        .items
        .iter()
        .zip(&nested)
        .map(|(item, nested)| match &item.kind {
            // A table is bounded only by its pins, known to the catalog or not. An unknown one is
            // reported only under `assume_tables`, and cannot size the relations pinned to it.
            SqlBoundItemKind::Table(name) => views
                .get(name, catalog)
                .is_some_and(|(_, mode)| mode == ViewBoundMode::Bounded),
            // A LATERAL source that reads earlier items is sized per row of them, so it bounds
            // nothing itself; the relations inside it are still judged below.
            SqlBoundItemKind::Query(_) => {
                !item.lateral
                    && !may_read_outer(&item.lateral_reads, catalog)
                    && !qualified::reads_outer(&item.lateral_qualified_reads, catalog)
                    && nested.as_ref().is_some_and(|inner| inner.bounded)
            }
            SqlBoundItemKind::Other => true,
            // Nothing proves what it returns, so it sizes nothing pinned to it.
            SqlBoundItemKind::Opaque => false,
        })
        .collect();
    clear_repeated_returning(&query.items, &mut bounded);
    let write_target =
        write_target.or((query.input_mode == SqlBoundInputMode::Returning).then_some(0));
    let domains = if write_target.is_some() {
        keys::finite_domains(query, &nested)
    } else {
        Default::default()
    };
    let domain_rows = (!query.capped).then_some(views.domain_rows).flatten();
    let mut credits = Vec::new();
    let keys: Vec<_> = query
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            if nested[index].as_ref().is_some_and(|inner| inner.bounded) {
                if let Some(drivers) = lateral::dependencies(item, &query.items[..index], catalog) {
                    credits.push(None);
                    return keys::dependent_on(drivers);
                }
            }
            let (prepared, credit) = keys::prepare(
                &query.items,
                index,
                (
                    &owners,
                    (write_target == Some(index)).then_some(&domains),
                    domain_rows.filter(|_| !bounded[index]),
                ),
                &pin_subqueries[index],
                &pin_arrays[index],
                catalog,
                views,
            );
            credits.push(credit);
            prepared
        })
        .collect();
    let (result_bounded, offenders, accepts) = settle::finish(
        &settle::Inputs {
            query,
            keys: &keys,
            nested: &nested,
            pin_subqueries: &pin_subqueries,
            catalog,
            views,
            precise_columns,
            credits: &credits,
        },
        &mut bounded,
    );
    target::project(
        query,
        Evaluation {
            bounded: result_bounded || reads::proven_capped(query, catalog),
            finite_outputs: keys::output_domains(query, &nested),
            items: bounded,
            offenders,
            credits,
            accepts,
        },
        catalog,
        views,
    )
}

/// A second `INSERT ... RETURNING` reference is not a cardinality proof.
fn clear_repeated_returning(items: &[SqlBoundItem], bounded: &mut [bool]) {
    for (index, item) in items.iter().enumerate() {
        let SqlBoundItemKind::Query(inner) = &item.kind else {
            continue;
        };
        if inner.input_mode == SqlBoundInputMode::ReturningSource
            && items.iter().enumerate().any(|(other, peer)| {
                other != index
                    && matches!(&peer.kind, SqlBoundItemKind::Query(query) if query == inner)
            })
        {
            bounded[index] = false;
        }
    }
}
