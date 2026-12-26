//! Assemble per-alternative catalog key choices from resolved pin sources.
use super::super::qualified;
use super::{domain_rows, indexes, Keys};
use no_mistakes_postgres_engine::statements::SqlBoundItem;
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog};
use std::collections::BTreeMap;

pub(super) struct Inputs<'a> {
    pub(super) owners: &'a BTreeMap<String, usize>,
    pub(super) specs: &'a [domain_rows::Spec],
    pub(super) sources: &'a [Option<Vec<usize>>],
    pub(super) columns: &'a [Option<String>],
}

pub(super) fn keys(
    (item, item_index, name, table): (&SqlBoundItem, usize, &str, &CatalogTable),
    inputs: Inputs<'_>,
    widths: Option<&mut domain_rows::StatementWidths>,
    catalog: &SchemaCatalog,
) -> Keys {
    let Inputs {
        owners,
        specs,
        sources,
        columns,
    } = inputs;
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
                                .zip(sources)
                                .zip(columns)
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
    indexes::append(
        &mut prepared,
        item,
        item_index,
        owners,
        (name, table, widths),
        (sources, columns),
        catalog,
    );
    prepared
}
