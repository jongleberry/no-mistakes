mod catalog;
mod gaps;
mod generated;
mod inheritance_order;
use crate::schema_state::events::SqlQualifiedName;
use crate::schema_state::model::{OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::SchemaState;
use crate::types::SqlUnanalyzableStatement;
pub(in crate::schema_state::replay) use catalog::regclass_relation_key;
pub(super) use gaps::{
    mark_index_removal_gap, mark_non_primary_constraint_gap, mark_resolved_gap,
    record_query_catalog_gap,
};
pub(super) use generated::{changed_by_opaque, lose_generated_columns};
pub(in crate::schema_state::replay) use inheritance_order::{
    descendant_closure, drop_descendant_closure, inheritance_order,
};
use std::collections::BTreeSet;

mod unsupported_ddl;
use unsupported_ddl::unanalyzable_categories;

mod naming;
pub(super) use naming::{
    catalog_first, column_mut, creation_schema, effective_search_path, existing_mut, relation_key,
    schema_name_taken,
};

pub(super) fn apply_unanalyzable(
    state: &mut SchemaState,
    provenance: &SchemaProvenance,
    stmt: &SqlUnanalyzableStatement,
    search_path_unknown: bool,
) {
    // Unsupported DDL can introduce types without leaving a relation gap.
    state.fresh_type_schemas.clear();
    let routine_drop = stmt.drops_routine_inventory();
    let categories = match unanalyzable_categories(stmt) {
        Some(categories) => categories,
        None if routine_drop => Vec::new(),
        None => return,
    };
    if categories.contains(&SchemaCoverageCategory::Columns) && !stmt.preserves_table_presence {
        state.has_unmodeled_temp_tables = true;
        state.dropped_tables.clear();
    }
    // The excerpt is deliberately omitted: raw statement text can carry
    // connection strings or SQL literals (for example, ALTER SUBSCRIPTION
    // CONNECTION), and this reason reaches human and JSON check output.
    let reason = "unanalyzable SQL statement".to_string();
    if let Some((schema, name)) = &stmt.unsupported_index {
        if schema.is_none() && search_path_unknown {
            poison_all_defined(state, &categories, &reason, provenance);
            return;
        }
        let index = SqlQualifiedName {
            schema: schema.clone(),
            name: name.clone(),
        };
        super::indexes_sequences::opaque_index(state, &index, &reason, provenance);
        return;
    }
    let changed = generated::changed_by_unread(state, stmt, search_path_unknown);
    poison_relations(state, &categories, &reason, provenance, changed.as_ref());
    if routine_drop {
        state.record_routine_inventory_drop(stmt.restricted_routine_schemas.clone());
    }
    if unsupported_ddl::declares_routine(&stmt.head) {
        super::auxiliary::record_failed_routine_declaration(state);
    }
}

pub(super) fn apply_opaque(
    state: &mut SchemaState,
    target: Option<&SqlQualifiedName>,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let Some(key) = target.and_then(|target| relation_key(state, target)) else {
        poison_all_defined(state, categories, reason, provenance);
        return;
    };
    if categories.contains(&SchemaCoverageCategory::Triggers) {
        super::dependencies::invalidate_partition_triggers(state, &key, reason, provenance);
    }
    mark_resolved_gap(state, key, categories, reason, provenance);
}

pub(super) fn apply_scoped_opaque(
    state: &mut SchemaState,
    target: &SqlQualifiedName,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    if relation_key(state, target).is_some() {
        apply_opaque(state, Some(target), categories, reason, provenance);
    } else {
        let schema = creation_schema(state, target.schema.as_deref());
        gaps::record_gap(
            state,
            (schema, target.name.clone()),
            categories,
            reason,
            provenance,
            false,
        );
    }
}

pub(super) fn apply_additive_index_opaque(
    state: &mut SchemaState,
    key: (String, String),
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let relation = state.relations.get_mut(&key).expect("resolved DDL target");
    relation
        .coverage
        .mark_unknown(SchemaCoverageCategory::Indexes, reason, provenance);
    state.sync_relation_namespace(&key);
    gaps::record_gap(
        state,
        key,
        &[SchemaCoverageCategory::Indexes],
        reason,
        provenance,
        false,
    );
}

pub(super) fn poison_all_defined(
    state: &mut SchemaState,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    poison_relations(state, categories, reason, provenance, None);
}

/// `changed` lists the tables that may get other generated columns; `None` is every table.
pub(super) fn poison_relations(
    state: &mut SchemaState,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
    changed: Option<&BTreeSet<(String, String)>>,
) {
    if !categories.is_empty() {
        for (key, rel) in &mut state.relations {
            let keeps_generated = changed.is_some_and(|changed| !changed.contains(key));
            for category in categories {
                if keeps_generated && *category == SchemaCoverageCategory::Columns {
                    rel.coverage
                        .mark_columns_unknown_keeping_generated(reason, provenance);
                } else {
                    rel.mark_mutation_unknown(*category, reason, provenance);
                }
            }
        }
        if categories.contains(&SchemaCoverageCategory::Indexes) {
            state.mark_all_index_coverage_uncertain();
        }
    }
    record_unbound(state, categories, reason, provenance);
}

mod comment_targets;
mod comments;
pub(in crate::schema_state::replay) use comment_targets::may_drop_commented_table;
pub(super) use comments::{
    apply_conditional_view_comment, apply_view_comment, finish_comments, shadowed_comment,
    unknown_path_gap,
};

fn record_unbound(
    state: &mut SchemaState,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    state.record_opaque_statement(OpaqueSchemaStatement {
        file: provenance.file.clone(),
        line: provenance.line,
        replay_step: provenance.replay_step,
        query_catalog_only: false,
        preserves_namespace: provenance.preserves_namespace,
        reason: reason.to_string(),
        target: None,
        categories: categories.to_vec(),
        view_kind: None,
    });
}

#[cfg(test)]
mod unanalyzable_scope_tests;
#[cfg(test)]
mod unknown_path_tests;
