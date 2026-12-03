use super::super::resolve;
use super::named;
use crate::schema_state::{
    RelationCoverage, SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelation,
    SchemaRelationKind, SchemaState, SchemaView, SqlQualifiedName, SqlSchemaCreateView,
};
use std::collections::{BTreeMap, BTreeSet};

mod columns;
mod definition;
pub(in crate::schema_state::replay) use columns::{
    column_dependents, rename_column_dependency, rename_relation_dependency,
};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn create(
    state: &mut SchemaState,
    create: &SqlSchemaCreateView,
    at: &SchemaProvenance,
) {
    let schema = if create.temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, create.name.schema.as_deref())
    };
    let key = (schema.clone(), create.name.name.clone());
    let previous = state.relations.get(&key);
    if previous.is_some() && (!create.replace || previous.is_some_and(|rel| rel.view.is_none())) {
        return;
    }
    let dependencies: BTreeSet<_> = create
        .relations
        .iter()
        .filter_map(|name| resolve::relation_key(state, name))
        .collect();
    let dependencies_complete = create.dependencies_complete
        && create
            .relations
            .iter()
            .all(|name| resolve::relation_key(state, name).is_some());
    let (function_candidates, function_dependencies) =
        named::view_function_dependencies(state, &create.functions);
    let type_dependencies = super::type_references::bound_types(state, &create.query);
    let direct_columns = if dependencies.len() == 1 {
        dependencies
            .first()
            .and_then(|key| columns::direct_columns(&create.query, state.relations.get(key)?))
    } else {
        None
    };
    let comment = previous.and_then(|old| old.comment.clone());
    let comment_provenance = previous.and_then(|old| old.comment_provenance.clone());
    let triggers = previous.map(|old| old.triggers.clone()).unwrap_or_default();
    let mut coverage = RelationCoverage::proven();
    if let Some(old) = previous {
        coverage.triggers.clone_from(&old.coverage.triggers);
    }
    coverage.mark_unknown(Cat::Columns, "view output types require query analysis", at);
    state.relations.insert(
        key,
        SchemaRelation {
            schema,
            name: create.name.name.clone(),
            kind: if create.materialized {
                SchemaRelationKind::MaterializedView
            } else {
                SchemaRelationKind::View
            },
            temporary: create.temporary,
            partition_of: None,
            partition_default: false,
            inherited_from: Vec::new(),
            partition_key: None,
            partition_key_ast: None,
            comment,
            comment_provenance,
            columns: Vec::new(),
            primary_key: None,
            unique_constraints: BTreeMap::new(),
            foreign_keys: BTreeMap::new(),
            check_constraints: BTreeMap::new(),
            indexes: BTreeMap::new(),
            coverage,
            provenance: at.clone(),
            view: Some(SchemaView {
                definition: definition::render(&create.query, &create.column_aliases),
                direct_columns,
                type_dependencies,
                definition_stale: false,
                dependencies,
                function_candidates,
                function_dependencies,
                dependencies_complete,
            }),
            triggers,
            policies: BTreeMap::new(),
            row_security_enabled: false,
            row_security_forced: false,
        },
    );
}

pub(in crate::schema_state::replay) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    materialized: bool,
    if_exists: bool,
    cascade: bool,
    at: &SchemaProvenance,
) {
    let kind = if materialized {
        SchemaRelationKind::MaterializedView
    } else {
        SchemaRelationKind::View
    };
    let key = resolve::relation_key(state, name).filter(|key| state.relations[key].kind == kind);
    if let Some(key) = key {
        state.relations.remove(&key);
        if cascade {
            cascade_relation_dependents(state, &[key], at);
        }
    } else if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
        resolve::poison_all_defined(
            state,
            &[Cat::Columns, Cat::Indexes, Cat::Triggers],
            "DROP VIEW CASCADE on an unknown target",
            at,
        );
        for view in state
            .relations
            .values_mut()
            .filter_map(|rel| rel.view.as_mut())
        {
            view.dependencies_complete = false;
        }
    }
}

pub(in crate::schema_state::replay) fn cascade_relation_dependents(
    state: &mut SchemaState,
    roots: &[RelationKey],
    at: &SchemaProvenance,
) {
    let mut by_dependency = BTreeMap::<_, Vec<_>>::new();
    let mut uncertain = Vec::new();
    for (key, rel) in &state.relations {
        if let Some(view) = &rel.view {
            for dependency in &view.dependencies {
                by_dependency
                    .entry(dependency.clone())
                    .or_default()
                    .push(key.clone());
            }
            if !view.dependencies_complete {
                uncertain.push(key.clone());
            }
        }
    }
    let mut deleted = BTreeSet::new();
    let mut queue = roots.to_vec();
    while let Some(key) = queue.pop() {
        if !deleted.insert(key.clone()) {
            continue;
        }
        if let Some(children) = by_dependency.remove(&key) {
            queue.extend(children);
        }
        state.relations.remove(&key);
    }
    for rel in state.relations.values_mut() {
        rel.triggers.retain(|_, trigger| {
            trigger
                .referenced_table
                .as_ref()
                .is_none_or(|key| !deleted.contains(key))
        });
    }
    for (schema, name) in uncertain {
        if !deleted.contains(&(schema.clone(), name.clone())) {
            resolve::apply_opaque(
                state,
                Some(&SqlQualifiedName {
                    schema: Some(schema),
                    name,
                }),
                &[Cat::Columns, Cat::Indexes, Cat::Triggers],
                "view has unresolved cascade dependencies",
                at,
            );
        }
    }
}
