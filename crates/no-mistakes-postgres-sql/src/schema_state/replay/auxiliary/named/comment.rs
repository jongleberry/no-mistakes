use super::{enum_key, function_keys};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use sqlparser::ast::CommentObject;

pub(super) fn apply(
    state: &mut SchemaState,
    kind: CommentObject,
    name: &SqlQualifiedName,
    signature: Option<&[String]>,
    comment: &Option<String>,
    _at: &SchemaProvenance,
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
        _ => (),
    }
}
