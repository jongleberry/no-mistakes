use crate::idents::stored_identifier;
use crate::schema_state::{
    OpaqueSchemaStatement, SchemaCoverageCategory, SchemaProvenance, SchemaRelationKind,
    SchemaState, SqlQualifiedName, SqlSchemaAuxiliaryEvent as Aux, SqlSchemaEventKind as Kind,
};
use sqlparser::ast::CommentObject;

const CONDITIONAL_REASON: &str = "conditional schema statement may execute";

pub(in crate::schema_state::replay) fn apply_conditional_view_comment(
    state: &mut SchemaState,
    object_type: CommentObject,
    name: &SqlQualifiedName,
    comment: &Option<String>,
    at: &SchemaProvenance,
) {
    let rel_kind = view_kind(object_type);
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        if !mark_existing_view_comment(state, &key, rel_kind, comment, CONDITIONAL_REASON, at) {
            record_view_comment_gap(state, Some(key), rel_kind, CONDITIONAL_REASON, at);
        }
        return;
    }
    let bindings = super::super::super::possible_tables::replacement_parent_bindings(state, name);
    for key in &bindings.keys {
        mark_existing_view_comment(state, key, rel_kind, comment, CONDITIONAL_REASON, at);
    }
    if bindings.may_survive_without_known_parent
        || super::super::relation_key(state, name).is_none()
    {
        if state.search_path.iter().any(|schema| schema == "$user") {
            record_view_comment_gap(state, None, rel_kind, CONDITIONAL_REASON, at);
        } else {
            for schema in super::super::effective_search_path(state) {
                if schema != "pg_temp" {
                    record_view_comment_gap(
                        state,
                        Some((schema, name.name.clone())),
                        rel_kind,
                        CONDITIONAL_REASON,
                        at,
                    );
                }
            }
        }
    }
}

pub(super) fn handle_unknown_path_auxiliary_comment(
    state: &mut SchemaState,
    kind: &Kind,
    reason: &str,
    provenance: &SchemaProvenance,
) -> bool {
    let Kind::Auxiliary(aux) = kind else {
        return false;
    };
    let Aux::Comment {
        object_type,
        name,
        comment,
        ..
    } = aux.as_ref()
    else {
        return false;
    };
    if matches!(
        object_type,
        CommentObject::View | CommentObject::MaterializedView
    ) {
        unknown_path_view_comment(state, *object_type, name, comment, reason, provenance);
    }
    true
}

fn unknown_path_view_comment(
    state: &mut SchemaState,
    object_type: CommentObject,
    name: &SqlQualifiedName,
    comment: &Option<String>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let rel_kind = view_kind(object_type);
    for rel in state.relations.values_mut().filter(|rel| {
        rel.kind == rel_kind && stored_identifier(&rel.name) == stored_identifier(&name.name)
    }) {
        if rel.comment != *comment {
            rel.mark_mutation_unknown(SchemaCoverageCategory::TableComments, reason, provenance);
        }
    }
    record_view_comment_gap(state, None, rel_kind, reason, provenance);
}

fn mark_existing_view_comment(
    state: &mut SchemaState,
    key: &(String, String),
    rel_kind: SchemaRelationKind,
    comment: &Option<String>,
    reason: &str,
    at: &SchemaProvenance,
) -> bool {
    let Some(view) = state.relations.get_mut(key) else {
        return false;
    };
    if view.kind == rel_kind
        && (!view.coverage.table_comments.is_proven() || view.comment != *comment)
    {
        view.mark_mutation_unknown(SchemaCoverageCategory::TableComments, reason, at);
        record_view_comment_gap(state, Some(key.clone()), rel_kind, reason, at);
    }
    true
}

pub(super) fn retire_view_comment_gaps(state: &mut SchemaState, key: &(String, String)) {
    state.opaque_statements.retain(|gap| {
        !(gap.target.as_ref() == Some(key)
            && gap.categories == [SchemaCoverageCategory::TableComments])
    });
}

fn record_view_comment_gap(
    state: &mut SchemaState,
    target: Option<(String, String)>,
    rel_kind: SchemaRelationKind,
    reason: &str,
    at: &SchemaProvenance,
) {
    state.record_opaque_statement(OpaqueSchemaStatement {
        file: at.file.clone(),
        line: at.line,
        replay_step: at.replay_step,
        query_catalog_only: false,
        preserves_namespace: at.preserves_namespace,
        reason: reason.to_string(),
        target,
        categories: vec![SchemaCoverageCategory::TableComments],
        view_kind: Some(rel_kind),
    });
}

fn view_kind(object_type: CommentObject) -> SchemaRelationKind {
    if object_type == CommentObject::MaterializedView {
        SchemaRelationKind::MaterializedView
    } else {
        SchemaRelationKind::View
    }
}

#[cfg(test)]
#[path = "conditional_tests.rs"]
mod tests;
