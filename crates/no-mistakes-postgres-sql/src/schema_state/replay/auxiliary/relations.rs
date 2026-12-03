use super::super::resolve;
use super::named;
use crate::idents::pg_quote_ident;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelationKind, SchemaState,
    SchemaTrigger, SchemaTriggerMode, SqlQualifiedName, SqlSchemaCreateTrigger,
    SqlSchemaRelationObject as Change,
};
use sqlparser::ast::{Ident, ObjectName};
use std::collections::BTreeSet;

mod columns;
mod partition;
mod policies;
pub(in crate::schema_state::replay) use columns::{
    drop_column_dependents, has_query, invalidate_policy_relation_references, rename_local_column,
};
pub(in crate::schema_state::replay) use partition::{
    clone_partition_triggers, detach_partition_triggers,
};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn apply(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    only: bool,
    change: &Change,
    at: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        if !if_exists {
            resolve::poison_all_defined(
                state,
                &[change.coverage_category()],
                "DDL targets an unknown relation",
                at,
            );
        }
        return;
    };
    match change {
        Change::CreateTrigger(trigger) => create_trigger(state, table, &key, trigger, at),
        Change::DropTrigger(name) => drop_trigger(state, key, name),
        Change::TriggerMode { name, mode } => {
            partition::set_trigger_mode(state, &key, name.as_deref(), *mode, only);
        }
        change => {
            let relation = state.relations.get_mut(&key).expect("resolved relation");
            policies::apply(relation, change, at);
        }
    }
}

fn drop_trigger(state: &mut SchemaState, key: RelationKey, name: &str) {
    let relation = state.relations.get_mut(&key).expect("resolved relation");
    if relation.triggers.remove(name).is_none()
        || relation.kind != SchemaRelationKind::PartitionedTable
    {
        return;
    }
    let targets = resolve::descendant_closure(state, key.clone(), false);
    let mut removed_from = BTreeSet::from([key]);
    for child in targets.into_iter().skip(1) {
        let relation = state.relations.get_mut(&child).expect("known partition");
        let inherited = relation
            .triggers
            .get(name)
            .and_then(|trigger| trigger.inherited_from.as_ref());
        if inherited.is_some_and(|origin| removed_from.contains(origin)) {
            relation.triggers.remove(name);
            removed_from.insert(child);
        }
    }
}

fn create_trigger(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    key: &RelationKey,
    create: &SqlSchemaCreateTrigger,
    at: &SchemaProvenance,
) {
    let targets = named::function_keys(state, &create.function, Some(&[]));
    let Some(function) = targets
        .into_iter()
        .next()
        .filter(|key| state.functions[key].has_proven_identity())
    else {
        resolve::apply_opaque(
            state,
            Some(table),
            &[Cat::Triggers],
            "trigger function cannot be resolved",
            at,
        );
        return;
    };
    let referenced_table = create
        .referenced_table
        .as_ref()
        .and_then(|table| resolve::relation_key(state, table));
    if create.referenced_table.is_some() && referenced_table.is_none() {
        resolve::apply_opaque(
            state,
            Some(table),
            &[Cat::Triggers],
            "trigger referenced relation cannot be resolved",
            at,
        );
        return;
    }
    let rel = state
        .relations
        .get_mut(key)
        .expect("resolved trigger table");
    if rel.triggers.contains_key(&create.name) && !create.replace {
        return;
    }
    let comment = rel
        .triggers
        .get(&create.name)
        .and_then(|trigger| trigger.comment.clone());
    let mut ast = (*create.ast).clone();
    ast.or_replace = false;
    if let Some(condition) = ast.condition.take() {
        ast.condition = Some(sqlparser::ast::Expr::Nested(Box::new(condition)));
    }
    if let Some(body) = &mut ast.exec_body {
        body.func_desc.name = object_name(&function.schema, &function.name);
    }
    let trigger = SchemaTrigger {
        definition: ast.to_string(),
        mode: SchemaTriggerMode::Origin,
        function,
        referenced_table,
        row_level: create.row_level,
        inherited_from: None,
        comment,
        provenance: at.clone(),
        ast: Box::new(ast),
    };
    rel.triggers
        .insert(create.name.clone(), with_target(trigger, key));
    if create.row_level {
        for child in resolve::descendant_closure(state, key.clone(), false)
            .into_iter()
            .skip(1)
        {
            let parent = state.relations[&child]
                .partition_of
                .clone()
                .expect("partition has parent");
            partition::clone_partition_trigger(state, &parent, &child, &create.name);
        }
    }
}

fn with_target(mut trigger: SchemaTrigger, key: &RelationKey) -> SchemaTrigger {
    trigger.ast.table_name = object_name(&key.0, &key.1);
    trigger.definition = trigger.ast.to_string();
    trigger
}

pub(super) fn object_name(schema: &str, name: &str) -> ObjectName {
    let ident = |s: &str| {
        if pg_quote_ident(s) == s {
            Ident::new(s)
        } else {
            Ident::with_quote('"', s)
        }
    };
    ObjectName::from(vec![ident(schema), ident(name)])
}
