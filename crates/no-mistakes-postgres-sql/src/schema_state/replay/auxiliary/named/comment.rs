use super::{enum_key, function_keys};
use crate::schema_state::replay::indexes_sequences::{index_owner, ownership::sequence_key};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use sqlparser::ast::CommentObject;

pub(super) fn apply(
    state: &mut SchemaState,
    kind: CommentObject,
    name: &SqlQualifiedName,
    signature: Option<&[String]>,
    comment: &Option<String>,
    at: &SchemaProvenance,
) {
    match kind {
        CommentObject::Type => {
            if let Some(key) = enum_key(state, name) {
                state
                    .enums
                    .get_mut(&key)
                    .expect("resolved enum")
                    .comment
                    .clone_from(comment);
            }
        }
        CommentObject::Function => {
            let keys = function_keys(state, name, signature);
            if let [key] = keys.as_slice() {
                if !state.functions[key].has_proven_identity() {
                    return;
                }
                state
                    .functions
                    .get_mut(key)
                    .expect("resolved function")
                    .comment
                    .clone_from(comment);
            }
        }
        CommentObject::Index => apply_index(state, name, comment, at),
        CommentObject::Sequence => apply_sequence(state, name, comment, at),
        _ => (),
    }
}

fn apply_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    comment: &Option<String>,
    at: &SchemaProvenance,
) {
    let Some(owner) = index_owner(state, name) else {
        return;
    };
    let index = state
        .relations
        .get_mut(&owner)
        .expect("resolved relation")
        .indexes
        .get_mut(&name.name)
        .expect("resolved index");
    index.comment.clone_from(comment);
    index.comment_provenance = Some(at.clone());
}

fn apply_sequence(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    comment: &Option<String>,
    at: &SchemaProvenance,
) {
    let Some(key) = sequence_key(state, name) else {
        return;
    };
    let sequence = state.sequences.get_mut(&key).expect("resolved sequence");
    sequence.comment.clone_from(comment);
    sequence.comment_provenance = Some(at.clone());
}
