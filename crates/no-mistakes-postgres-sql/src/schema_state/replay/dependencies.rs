use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};

mod expressions;

pub(super) fn invalidate_referencing_constraints(
    state: &mut SchemaState,
    dropped_owner: Option<(String, String)>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    match dropped_owner {
        Some((owner_schema, owner_table)) => {
            let affected: Vec<_> = state
                .relations
                .iter()
                .filter(|(_, rel)| {
                    rel.foreign_keys.values().any(|fk| {
                        fk.referenced_schema == owner_schema && fk.referenced_table == owner_table
                    })
                })
                .map(|((s, t), _)| SqlQualifiedName {
                    schema: Some(s.clone()),
                    name: t.clone(),
                })
                .collect();
            for target in affected {
                super::resolve::apply_opaque(
                    state,
                    Some(&target),
                    &[SchemaCoverageCategory::Constraints],
                    reason,
                    provenance,
                );
            }
        }
        None => super::resolve::poison_all_defined(
            state,
            &[SchemaCoverageCategory::Constraints],
            reason,
            provenance,
        ),
    }
}

pub(super) fn remove_owned_sequences(
    state: &mut SchemaState,
    dropped_relations: &[(String, String)],
) -> Vec<(String, String)> {
    let mut dropped = Vec::new();
    state.sequences.retain(|key, sequence| {
        let owned = sequence
            .owned_by
            .as_ref()
            .is_some_and(|(schema, table, _)| {
                dropped_relations
                    .iter()
                    .any(|(s, t)| s == schema && t == table)
            });
        if owned {
            dropped.push(key.clone());
        }
        !owned
    });
    dropped
}

pub(super) fn invalidate_dropped_relation_expressions(
    state: &mut SchemaState,
    names: impl IntoIterator<Item = (String, String)>,
    at: &SchemaProvenance,
) {
    use SchemaCoverageCategory as Cat;
    let names: expressions::DroppedNames = names.into_iter().collect();
    let reason = "DDL cascade may remove expressions referencing a dropped relation";
    for rel in state.relations.values_mut() {
        for col in &mut rel.columns {
            if col
                .default_sequence
                .as_ref()
                .is_some_and(|seq| names.contains_qualified(seq))
            {
                col.default_expression = None;
                col.default_ast = None;
                col.default_provenance = None;
                col.default_sequence = None;
            }
        }
        if rel.columns.iter().any(|col| {
            col.default_ast
                .as_ref()
                .is_some_and(|ast| names.affects_default(ast, &col.data_type))
                || col
                    .generated_ast
                    .as_ref()
                    .is_some_and(|ast| names.affects(ast))
        }) {
            rel.coverage.mark_unknown(Cat::Columns, reason, at);
        }
        if rel.check_constraints.values().any(|check| {
            check
                .expression
                .as_ref()
                .is_some_and(|ast| names.affects(ast))
        }) {
            rel.coverage.mark_unknown(Cat::Constraints, reason, at);
        }
        if rel.indexes.values().any(|index| {
            index.ast.as_ref().is_some_and(|ast| {
                ast.predicate
                    .as_ref()
                    .is_some_and(|predicate| names.affects(predicate))
                    || ast
                        .columns
                        .iter()
                        .any(|col| names.affects(&col.column.expr))
            })
        }) {
            rel.coverage.mark_unknown(Cat::Indexes, reason, at);
        }
    }
}

pub(super) fn invalidate_expression_dependencies(
    state: &mut SchemaState,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    use SchemaCoverageCategory as Cat;
    for rel in state.relations.values_mut() {
        if rel
            .columns
            .iter()
            .any(|col| col.default_expression.is_some() || col.generated_expression.is_some())
        {
            rel.coverage.mark_unknown(Cat::Columns, reason, provenance);
        }
        if !rel.check_constraints.is_empty() {
            rel.coverage
                .mark_unknown(Cat::Constraints, reason, provenance);
        }
        if rel.indexes.values().any(|index| {
            index.predicate.is_some() || index.keys.iter().any(|key| key.column.is_none())
        }) {
            rel.coverage.mark_unknown(Cat::Indexes, reason, provenance);
        }
    }
}

pub(super) fn invalidate_partition_triggers(
    state: &mut SchemaState,
    root: &(String, String),
    reason: &str,
    provenance: &SchemaProvenance,
) {
    for key in super::resolve::descendant_closure(state, root.clone(), false)
        .into_iter()
        .skip(1)
    {
        if let Some(partition) = state.relations.get_mut(&key) {
            partition
                .coverage
                .mark_unknown(SchemaCoverageCategory::Triggers, reason, provenance);
        }
    }
}

pub(super) fn mark_unknown_reference(
    state: &mut crate::schema_state::SchemaState,
    key: &(String, String),
    provenance: &SchemaProvenance,
) {
    for target in super::resolve::descendant_closure(state, key.clone(), false) {
        if let Some(relation) = state.relations.get_mut(&target) {
            relation.coverage.mark_unknown(
                crate::schema_state::SchemaCoverageCategory::Constraints,
                "foreign key target columns cannot be proven",
                provenance,
            );
        }
    }
}

pub(super) fn reference_columns(
    state: &SchemaState,
    name: &SqlQualifiedName,
    explicit_columns: &[String],
) -> Option<((String, String), Vec<String>)> {
    let key = super::resolve::relation_key(state, name)?;
    if !explicit_columns.is_empty() {
        return Some((key, explicit_columns.to_vec()));
    }
    let relation = state.relations.get(&key)?;
    if !relation.coverage.columns.is_proven() || !relation.coverage.constraints.is_proven() {
        return None;
    }
    let columns = relation.primary_key.as_ref()?.columns.clone();
    Some((key, columns))
}
