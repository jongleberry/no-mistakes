use super::{resolve, Cat, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::replay::{alter::expressions, dependencies};

const REASON: &str = "column may depend on the dropped enum or its generated array type";

pub(super) fn invalidate(
    state: &mut SchemaState,
    dropped: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let mut affected = Vec::new();
    let mut partition_roots = Vec::new();
    for (key, relation) in &state.relations {
        let columns: Vec<_> = relation
            .columns
            .iter()
            .filter(|column| {
                column.enum_type.is_none()
                    && (matches_candidate(&column.data_type, dropped)
                        || possible_binding(column, dropped))
            })
            .collect();
        if !columns.is_empty() {
            affected.push(key.clone());
        }
        if relation
            .partition_key_ast
            .as_ref()
            .is_some_and(|expression| {
                columns
                    .iter()
                    .any(|column| expressions::references(expression, &column.name))
            })
        {
            partition_roots.push(key.clone());
        }
    }
    for key in &affected {
        let target = SqlQualifiedName {
            schema: Some(key.0.clone()),
            name: key.1.clone(),
        };
        resolve::apply_opaque(
            state,
            Some(&target),
            &[
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
                Cat::Rls,
            ],
            REASON,
            at,
        );
        dependencies::invalidate_referencing_constraints(state, Some(key.clone()), REASON, at);
    }
    for root in partition_roots {
        for key in resolve::descendant_closure(state, root, false) {
            for category in Cat::ALL {
                state
                    .relations
                    .get_mut(&key)
                    .expect("existing partition")
                    .coverage
                    .mark_unknown(category, REASON, at);
            }
        }
    }
    super::super::super::views::invalidate_targets(state, affected, at);
}

fn possible_binding(
    column: &crate::schema_state::SchemaColumn,
    dropped: &SqlQualifiedName,
) -> bool {
    column
        .possible_type_schemas
        .iter()
        .any(|schema| dropped.schema.as_ref() == Some(schema) || schema == "$user")
        && crate::decoded_parts(column.data_type.trim_end_matches("[]")) == [dropped.name.as_str()]
}

fn matches_candidate(data_type: &str, dropped: &SqlQualifiedName) -> bool {
    let base_type = data_type.strip_suffix("[]").unwrap_or(data_type);
    let parts = crate::decoded_parts(base_type);
    let name = match parts.as_slice() {
        [name] => name,
        [schema, name] if dropped.schema.as_ref().is_none_or(|owner| schema == owner) => name,
        _ => return false,
    };
    let mut candidate = name.as_str();
    while let Some(stem) = candidate.strip_prefix('_') {
        if matches_stem(stem, name.len(), &dropped.name) {
            return true;
        }
        candidate = stem;
    }
    false
}

fn matches_stem(mut stem: &str, name_len: usize, element: &str) -> bool {
    loop {
        let available = 63usize.saturating_sub(name_len - stem.len());
        if stem == clipped(element, available) {
            return true;
        }
        let Some((base, suffix)) = stem.rsplit_once('_') else {
            return false;
        };
        if !suffix.parse::<u32>().is_ok_and(|number| number > 0) {
            return false;
        }
        stem = base;
    }
}

fn clipped(name: &str, bytes: usize) -> &str {
    &name[..name.floor_char_boundary(bytes)]
}
