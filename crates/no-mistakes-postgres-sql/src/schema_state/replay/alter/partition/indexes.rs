use super::{RelationKey, SchemaProvenance, SchemaState};
use crate::idents::unwrap_expr;
use crate::schema_state::SchemaIndex;
use sqlparser::ast::Expr;
use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn copy_indexes(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    attach_partition: bool,
    provenance: &SchemaProvenance,
) {
    let mut indexes: Vec<_> = state.relations[parent].indexes.values().cloned().collect();
    indexes.sort_by_key(|index| index.creation_order);
    for index in indexes {
        let name = index.name.clone();
        copy_index(
            state,
            parent,
            child,
            &name,
            index,
            attach_partition,
            provenance,
        );
    }
}

pub(in crate::schema_state::replay) fn propagate_index(
    state: &mut SchemaState,
    root: &RelationKey,
    index: &str,
    provenance: &SchemaProvenance,
) {
    use std::collections::BTreeMap;
    let targets = super::resolve::descendant_closure(state, root.clone(), false);
    let mut indexes = BTreeMap::from([(root.clone(), index.to_string())]);
    for target in targets.into_iter().skip(1) {
        let parent = state.relations[&target]
            .partition_of
            .clone()
            .expect("partition parent");
        let name = &indexes[&parent];
        let index = state.relations[&parent].indexes[name].clone();
        let copied = copy_index(state, &parent, &target, name, index, true, provenance);
        indexes.insert(target, copied);
    }
}

fn copy_index(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    name: &str,
    mut index: SchemaIndex,
    attach_partition: bool,
    provenance: &SchemaProvenance,
) -> String {
    let link = (parent.0.clone(), parent.1.clone(), name.to_string());
    if attach_partition {
        if let Some(existing) = state.relations.get_mut(child).and_then(|relation| {
            relation
                .indexes
                .values_mut()
                .filter(|candidate| {
                    candidate.partition_of.as_ref() == Some(&link)
                        || (candidate.partition_of.is_none() && equivalent(candidate, &index))
                })
                .min_by_key(|candidate| {
                    (candidate.partition_of.is_none(), candidate.creation_order)
                })
        }) {
            existing.partition_of = Some(link);
            return existing.name.clone();
        }
    }
    let label = if index.primary {
        "pkey"
    } else if index.constraint_backed {
        "key"
    } else {
        "idx"
    };
    let columns = name_columns(&index);
    let new_name = super::super::super::names::allocate_generated_name(
        &child.1,
        (!index.primary).then_some(columns.as_str()),
        label,
        |candidate| {
            super::resolve::schema_name_taken(state, &child.0, candidate)
                || super::super::super::apply_constraints::constraint_name_taken(
                    &state.relations[child],
                    candidate,
                )
        },
    );
    let relation = &state.relations[parent];
    let primary = relation
        .primary_key
        .as_ref()
        .filter(|pk| pk.name == name)
        .cloned();
    let unique = relation.unique_constraints.get(name).cloned();
    index.creation_order = state.allocate_index_order();
    let target = state
        .relations
        .get_mut(child)
        .expect("existing index target");
    if let Some(mut primary) = primary {
        primary.name.clone_from(&new_name);
        primary.provenance = provenance.clone();
        for column in &mut target.columns {
            if primary.columns.contains(&column.name) {
                column.nullable = false;
            }
        }
        target.primary_key = Some(primary);
    }
    if let Some(mut unique) = unique {
        unique.name.clone_from(&new_name);
        unique.provenance = provenance.clone();
        target.unique_constraints.insert(new_name.clone(), unique);
    }
    index.name.clone_from(&new_name);
    index.provenance = provenance.clone();
    index.partition_of = attach_partition.then_some(link);
    super::super::expressions::render_index(&mut index, child);
    target.indexes.insert(new_name.clone(), index);
    new_name
}

fn equivalent(left: &SchemaIndex, right: &SchemaIndex) -> bool {
    left.unique == right.unique
        && left.primary == right.primary
        && left.constraint_backed == right.constraint_backed
        && left.immediate == right.immediate
        && left.access_method == right.access_method
        && left.include_columns == right.include_columns
        && left.predicate == right.predicate
        && left
            .ast
            .as_ref()
            .and_then(|ast| ast.nulls_distinct)
            .unwrap_or(true)
            == right
                .ast
                .as_ref()
                .and_then(|ast| ast.nulls_distinct)
                .unwrap_or(true)
        && left.keys.len() == right.keys.len()
        && left.keys.iter().zip(&right.keys).all(|(left, right)| {
            left.column == right.column
                && (left.column.is_some() || left.expression == right.expression)
                && left.descending == right.descending
                && left.nulls_first == right.nulls_first
                && left.opclass == right.opclass
        })
}

fn name_columns(index: &SchemaIndex) -> String {
    let mut taken = BTreeSet::new();
    index
        .keys
        .iter()
        .enumerate()
        .map(|(position, key)| {
            key.column
                .as_deref()
                .or_else(|| {
                    let expression = &index.ast.as_ref()?.columns.get(position)?.column.expr;
                    if let Expr::Function(function) = unwrap_expr(expression) {
                        function
                            .name
                            .0
                            .last()?
                            .as_ident()
                            .map(|ident| ident.value.as_str())
                    } else {
                        None
                    }
                })
                .unwrap_or("expr")
        })
        .chain(index.include_columns.iter().map(String::as_str))
        .map(|base| {
            let name = super::resolve::allocate_name(base, |name| taken.contains(name));
            taken.insert(name.clone());
            name
        })
        .collect::<Vec<_>>()
        .join("_")
}
