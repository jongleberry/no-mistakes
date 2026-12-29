use super::super::expressions::{
    normalize_expression, normalize_parsed_expression, normalize_sql_display,
};
use super::super::names::normalize_identifier;
use super::super::snapshot::SnapshotTable;
use super::super::{ArbiterTable, CanonicalIndex, CanonicalOrderKey};

pub(super) fn arbiter_table(table: &SnapshotTable) -> ArbiterTable {
    let indexes = table
        .indexes
        .iter()
        .filter(|(_, index)| {
            (index.unique || index.primary)
                && index.valid
                && index.ready
                && index.live.unwrap_or(true)
                && !index.keys.is_empty()
        })
        .map(|(name, index)| CanonicalIndex {
            ordering_supported: index.access_method.eq_ignore_ascii_case("btree")
                && index
                    .keys
                    .iter()
                    .all(|key| key.ordering_supported.unwrap_or(true)),
            immediate: index.immediate.unwrap_or(true),
            name: name.clone(),
            constraint_backed: index.constraint_backed,
            predicate: index.predicate.as_ref().map(|value| {
                index.predicate_ast.as_deref().map_or_else(
                    || {
                        normalize_sql_display(
                            &no_mistakes_postgres_sql::separate_trailing_sign_operators(value),
                        )
                    },
                    |expr| normalize_parsed_expression(expr.clone()),
                )
            }),
            keys: index
                .keys
                .iter()
                .filter(|key| !key.expression.is_empty())
                .map(|key| CanonicalOrderKey {
                    expression: key.expression.clone(),
                    ascending: !key.descending,
                    nulls_first: key.nulls_first,
                })
                .collect(),
        })
        .filter(|index| !index.keys.is_empty())
        .collect();
    let unique_constraints = table
        .unique_constraints
        .iter()
        .map(|(name, constraint)| {
            (
                normalize_identifier(name),
                constraint
                    .columns
                    .iter()
                    .map(|column| normalize_expression(column))
                    .collect(),
            )
        })
        .collect();
    let raw_keys = |filter: fn(&crate::catalog::snapshot::SnapshotIndex) -> bool| {
        table
            .indexes
            .values()
            .filter(|index| {
                filter(index)
                    && index.immediate.unwrap_or(true)
                    && index.predicate.is_none()
                    && index.access_method.eq_ignore_ascii_case("btree")
                    && !index.keys.is_empty()
                    && index
                        .keys
                        .iter()
                        .all(|key| key.ordering_supported.unwrap_or(true))
            })
            .filter_map(|index| {
                index
                    .keys
                    .iter()
                    .map(|key| super::super::names::plain_column(&key.expression))
                    .collect::<Option<Vec<_>>>()
            })
            .collect()
    };
    ArbiterTable {
        indexes,
        bounded_indexes: table
            .indexes
            .iter()
            .filter_map(|(name, index)| super::super::bounded::from_snapshot(name, index))
            .collect(),
        static_unique_keys: raw_keys(|index| index.static_uniqueness && index.constraint_backed),
        migration_lock_keys: raw_keys(|index| {
            index.migration_index_proof && index.unique && !index.primary
        }),
        unique_constraints,
    }
}
