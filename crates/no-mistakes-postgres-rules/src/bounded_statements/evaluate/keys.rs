//! Compile catalog and pin evidence once before bounded-state propagation.
use super::{may_read_outer, qualified, Evaluation};
use no_mistakes_postgres_engine::statements::{SqlBoundItem, SqlBoundItemKind, SqlPinSource};
use no_mistakes_postgres_engine::{RelationKind, SchemaCatalog};
use std::collections::BTreeMap;
mod domain_apply;
mod domain_range;
mod domain_rows;
pub(in crate::bounded_statements) use domain_range::names_column;
pub(in crate::bounded_statements) use domain_rows::check_qualifiers;
mod domains;
mod folded;
mod implied;
mod indexes;
mod not_null;
mod on_key;
pub(super) use on_key::{key_pins, table_pinned_columns};
mod predicate;
mod scalar_subquery;
pub(in crate::bounded_statements) use domain_apply::Credit;
pub(super) use domains::{output_domains, prepare as finite_domains, Domains};
mod view;

/// Each pin source requires all its referenced items to be bounded.
type SourceItems = Vec<usize>;
/// Any source can supply a column; every column must complete one catalog key.
type ColumnSources = Vec<SourceItems>;
type KeyColumns = Vec<ColumnSources>;
/// Any complete unique key proves one predicate branch; every branch must be proven.
type KeyChoices = Vec<KeyColumns>;
pub(super) type Keys = Vec<KeyChoices>;

/// One synthetic key whose source requires every proven preceding driver.
pub(super) fn dependent_on(items: SourceItems) -> Keys {
    vec![vec![vec![vec![items]]]]
}

pub(super) fn prepare(
    items: &[SqlBoundItem],
    item_index: usize,
    (owners, domains, domain_rows): (&BTreeMap<String, usize>, Option<&Domains>, Option<u64>),
    subqueries: &[Option<Evaluation>],
    arrays: &[bool],
    catalog: &SchemaCatalog,
    views: &super::super::view_bounds::ViewBounds,
) -> (Keys, Option<Credit>) {
    let item = &items[item_index];
    let SqlBoundItemKind::Table(name) = &item.kind else {
        return (Vec::new(), None);
    };
    let Some(table) = catalog.bounded_proof_relation(name) else {
        // viewBounds is the cardinality contract, so a derived key must not override it.
        if views.get(name, catalog).is_some() {
            return (Vec::new(), None);
        }
        return (
            view::keys_for(items, item_index, owners, subqueries, arrays, catalog, name),
            None,
        );
    };
    let mut specs: Vec<domain_rows::Spec> = catalog
        .unique_keys_including_migrations(name, item.only)
        .into_iter()
        .filter_map(|key| domain_rows::spec(table, &item.column_aliases, key, true))
        .chain(views.keys.columns(&table.name).filter_map(|column| {
            domain_rows::spec(table, &item.column_aliases, vec![column.to_owned()], false)
        }))
        .collect();
    // A tuple address is local to one physical relation.
    let multiple = table.relation_kind == RelationKind::PartitionedTable
        || (!item.only && catalog.has_inheritance_descendants(name));
    specs.extend(domain_rows::tuple_key(&item.column_aliases, multiple));
    // Static read/cast evidence is independent of the fixed point, including failed proofs.
    let sources: Vec<_> = item
        .pins
        .iter()
        .enumerate()
        .map(|(index, pin)| {
            if !arrays[index] || may_read_outer(&pin.reads, catalog) {
                return None;
            }
            let extra = scalar_subquery::dependencies(pin, items, item_index, catalog)?;
            match &pin.source {
                SqlPinSource::Value => Some(extra),
                SqlPinSource::Items(_)
                    if domains.is_some_and(|domains| domains::supplies(pin, domains)) =>
                {
                    Some(extra)
                }
                SqlPinSource::Items(items) | SqlPinSource::Array { items, .. } => {
                    Some(scalar_subquery::merge(items.clone(), extra))
                }
                SqlPinSource::Query(_) => subqueries[index]
                    .as_ref()
                    .filter(|query| query.bounded)
                    .map(|_| Vec::new()),
                SqlPinSource::ArrayQuery(query) => subqueries[index]
                    .as_ref()
                    .filter(|evaluation| {
                        evaluation.bounded && super::scalar_output::single(query, catalog)
                    })
                    .map(|_| Vec::new()),
                SqlPinSource::StoredArray(_)
                | SqlPinSource::ReadQuery(_)
                | SqlPinSource::BareOuter { .. } => None,
            }
        })
        .collect();
    let columns = folded::pinned_columns(item, table);
    let mut prepared: Keys = (0..item.pin_alternatives.max(1))
        .map(|alternative| {
            // A rejected alternative matches no row, so it needs no catalog key.
            if item.rejected_alternatives.contains(&alternative) {
                return vec![vec![vec![vec![]]]];
            }
            specs
                .iter()
                .map(|spec| {
                    spec.columns
                        .iter()
                        .map(|(visible, physical)| {
                            let not_null = physical == "ctid"
                                || table
                                    .columns
                                    .iter()
                                    .any(|column| column.name == *physical && !column.nullable);
                            if qualified::pins_key(
                                item,
                                name,
                                visible,
                                catalog,
                                owners.get(visible) == Some(&item_index),
                            ) {
                                return vec![Vec::new()];
                            }
                            item.pins
                                .iter()
                                .zip(&sources)
                                .zip(&columns)
                                .filter_map(|((pin, source), column)| {
                                    (column.as_ref() == Some(visible)
                                        && pin
                                            .alternative
                                            .is_none_or(|branch| branch == alternative)
                                        && (!pin.unqualified_candidate
                                            || owners.get(&pin.column) == Some(&item_index))
                                        && (!pin.null_safe || not_null))
                                        .then(|| source.clone())
                                        .flatten()
                                })
                                .collect()
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    let mut widths = domain_rows.map(|_| {
        (0..item.pin_alternatives.max(1))
            .map(|alternative| {
                if item.rejected_alternatives.contains(&alternative) {
                    return vec![vec![None]];
                }
                specs
                    .iter()
                    .map(|spec| {
                        domain_rows::widths_for(
                            table,
                            catalog,
                            item,
                            alternative,
                            &spec.columns,
                            spec.eligible,
                        )
                    })
                    .collect()
            })
            .collect::<domain_rows::StatementWidths>()
    });
    indexes::append(
        &mut prepared,
        item,
        item_index,
        owners,
        (name, table, widths.as_mut()),
        (&sources, &columns),
        catalog,
    );
    let credit = domain_rows.and_then(|cap| {
        domain_apply::apply(
            &mut prepared,
            widths.as_deref().unwrap_or(&[]),
            &item.rejected_alternatives,
            cap,
        )
    });
    (prepared, credit)
}
