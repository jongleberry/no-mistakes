use super::resolve::schema_name_taken;
use crate::schema_state::{
    events::SqlSchemaCreateIndex, SchemaCoverageCategory as Cat, SchemaState,
};
use std::collections::BTreeSet;

pub(super) fn default_index_columns(index: &SqlSchemaCreateIndex) -> String {
    let mut occupied = BTreeSet::new();
    let parts: Vec<_> = index
        .keys
        .iter()
        .filter_map(|key| key.column.as_deref().or(key.inferred_name.as_deref()))
        .chain(index.include_columns.iter().map(String::as_str))
        .map(|base| {
            let name = allocate_name(base, |candidate| occupied.contains(candidate));
            occupied.insert(name.clone());
            name
        })
        .collect();
    parts.join("_")
}

pub(super) fn allocate_index_name(
    state: &SchemaState,
    schema: &str,
    table: &str,
    index: &SqlSchemaCreateIndex,
) -> Option<String> {
    let columns = default_index_columns(index);
    let with_removed = allocate_schema_name(state, schema, table, Some(&columns), "idx");
    let has_possibly_removed_view = state.relations.iter().any(|((rel_schema, _), rel)| {
        rel_schema == schema && rel.view.as_ref().is_some_and(|view| view.possibly_removed)
    });
    if has_possibly_removed_view {
        let without_removed = allocate_generated_name(table, Some(&columns), "idx", |candidate| {
            let key = (schema.to_string(), candidate.to_string());
            let taken_by_active_relation = state
                .relations
                .get(&key)
                .is_some_and(|rel| !rel.view.as_ref().is_some_and(|view| view.possibly_removed));
            taken_by_active_relation
                || state.sequences.contains_key(&key)
                || state
                    .relations
                    .iter()
                    .any(|((s, _), rel)| s == schema && rel.indexes.contains_key(candidate))
        });
        if with_removed != without_removed {
            return None;
        }
    }
    Some(with_removed)
}

pub(super) fn allocate_schema_name(
    state: &SchemaState,
    schema: &str,
    first: &str,
    second: Option<&str>,
    label: &str,
) -> String {
    allocate_generated_name(first, second, label, |candidate| {
        schema_name_taken(state, schema, candidate)
    })
}

// A guessed name cannot prove occupancy if replay missed names that may compete for it.
pub(in crate::schema_state::replay) fn namespace_is_uncertain(
    state: &SchemaState,
    schema: &str,
) -> bool {
    namespace_is_incomplete(state, schema, false)
}

pub(super) fn primary_key_namespace_is_bounded(state: &SchemaState, schema: &str) -> bool {
    let first = (schema.to_owned(), String::new());
    !namespace_is_incomplete(state, schema, true)
        && !state
            .possible_moved_indexes
            .range(first.clone()..)
            .take_while(|((owner, _), _)| owner == schema)
            .any(|(_, indexes)| indexes.incomplete)
        && !state
            .possibly_removed_tables
            .range(first..)
            .next()
            .is_some_and(|(owner, _)| owner == schema)
        && !super::resolve::schema_relations(state, schema).any(|relation| {
            !relation.possible_replacements.is_empty()
                || relation
                    .view
                    .as_ref()
                    .is_some_and(|view| view.possibly_removed)
        })
}

fn namespace_is_incomplete(state: &SchemaState, schema: &str, allow_bounded_moves: bool) -> bool {
    let is_bounded_move = |key| {
        allow_bounded_moves
            && state
                .possible_moved_indexes
                .get(key)
                .is_some_and(|indexes| !indexes.incomplete)
    };
    let first = (schema.to_owned(), String::new());
    state
        .possible_tables
        .range(first.clone()..)
        .take_while(|((owner, _), _)| owner == schema)
        .any(|(key, _)| !is_bounded_move(key))
        || state.opaque_statements.iter().any(|gap| {
            !gap.preserves_namespace
                && gap.target.as_ref().is_none_or(|key| {
                    key.0 == schema && !(gap.query_catalog_only && is_bounded_move(key))
                })
                && gap.categories.iter().any(|category| {
                    matches!(
                        category,
                        Cat::Columns | Cat::Constraints | Cat::Indexes | Cat::Partitions
                    )
                })
        })
        || super::indexes_sequences::has_uncertain_sequence_names(state, schema)
        || state
            .relations
            .range(first..)
            .take_while(|((owner, _), _)| owner == schema)
            .any(|(_, relation)| {
                !relation.coverage.indexes.is_proven()
                    || relation.indexes.values().any(|index| index.name_uncertain)
            })
}

pub(super) fn allocate_name(base: &str, mut taken: impl FnMut(&str) -> bool) -> String {
    std::iter::once(base.to_string())
        .chain((1usize..).map(|suffix| format!("{base}{suffix}")))
        .find(|candidate| !taken(candidate))
        .expect("name suffixes are unbounded")
}

pub(super) fn allocate_generated_name(
    first: &str,
    second: Option<&str>,
    label: &str,
    mut taken: impl FnMut(&str) -> bool,
) -> String {
    std::iter::once(label.to_owned())
        .chain((1usize..).map(|suffix| format!("{label}{suffix}")))
        .map(|label| generated_name(first, second, &label))
        .find(|candidate| !taken(candidate))
        .expect("name suffixes are unbounded")
}

fn generated_name(first: &str, second: Option<&str>, label: &str) -> String {
    let extra = label.len() + 1 + usize::from(second.is_some());
    let limit = 63 - extra;
    let mut first_len = first.len();
    let mut second_len = second.map_or(0, str::len);
    while first_len + second_len > limit {
        if first_len > second_len {
            first_len -= 1;
        } else {
            second_len -= 1;
        }
    }
    let first = &first[..first.floor_char_boundary(first_len)];
    second.map_or_else(
        || format!("{first}_{label}"),
        |second| {
            format!(
                "{first}_{}_{label}",
                &second[..second.floor_char_boundary(second_len)]
            )
        },
    )
}
pub(super) fn possibly_occupied(state: &SchemaState, schema: &str, name: &str) -> bool {
    let key = (schema.to_owned(), name.to_owned());
    state.uncertain_sequence_names.contains(&key)
        || state.possible_tables.contains_key(&key)
        || state.possibly_moved_index(schema, name)
}

pub(super) fn could_name_generated_primary_key(table: &str, name: &str) -> bool {
    let Some((_, label)) = name.rsplit_once('_') else {
        return false;
    };
    label.strip_prefix("pkey").is_some_and(|suffix| {
        suffix.is_empty() || (!suffix.starts_with(['0', '+']) && suffix.parse::<usize>().is_ok())
    }) && generated_name(table, None, label) == name
}
