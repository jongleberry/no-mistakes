use super::{enum_key, function_keys, resolve};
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
            if let [key] = function_keys(state, name, signature).as_slice() {
                state
                    .functions
                    .get_mut(key)
                    .expect("resolved function")
                    .comment
                    .clone_from(comment);
            }
        }
        CommentObject::Index => {
            let schemas = if let Some(schema) = &name.schema {
                vec![schema.clone()]
            } else {
                resolve::effective_search_path(state)
            };
            for schema in schemas {
                if let Some(index) = state
                    .relations
                    .values_mut()
                    .filter(|relation| relation.schema == schema)
                    .find_map(|relation| relation.indexes.get_mut(&name.name))
                {
                    index.comment.clone_from(comment);
                    index.comment_provenance = Some(at.clone());
                    break;
                }
            }
        }
        CommentObject::Sequence => {
            let schemas = if let Some(schema) = &name.schema {
                vec![schema.clone()]
            } else {
                resolve::effective_search_path(state)
            };
            if let Some(sequence) = schemas
                .into_iter()
                .map(|schema| (schema, name.name.clone()))
                .find(|key| state.sequences.contains_key(key))
                .and_then(|key| state.sequences.get_mut(&key))
            {
                sequence.comment.clone_from(comment);
                sequence.comment_provenance = Some(at.clone());
            }
        }
        _ => (),
    }
}
