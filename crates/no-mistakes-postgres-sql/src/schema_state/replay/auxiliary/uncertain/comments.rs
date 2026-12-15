use super::super::{named, resolve, Event};
use super::routine_targets;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};
use sqlparser::ast::CommentObject;

pub(in crate::schema_state::replay::auxiliary) fn invalidate_comment(
    state: &mut SchemaState,
    object_type: CommentObject,
    name: &SqlQualifiedName,
    argument_types: Option<&[String]>,
    known_path: bool,
) {
    match object_type {
        CommentObject::Type => {
            let resolved = known_path.then(|| named::enum_key(state, name)).flatten();
            let matches = |key: &(String, String)| {
                resolved.as_ref().map_or_else(
                    || {
                        key.1 == name.name
                            && name.schema.as_ref().is_none_or(|schema| schema == &key.0)
                    },
                    |resolved| resolved == key,
                )
            };
            for (key, item) in &mut state.enums {
                if matches(key) {
                    item.comment = None;
                }
            }
        }
        CommentObject::Function => {
            let target = SqlSchemaFunctionRef {
                name: name.clone(),
                argument_types: argument_types.map(<[String]>::to_vec),
                count_star: false,
                argument_count: None,
                unsupported_count_syntax: false,
            };
            for key in routine_targets(state, &target, false, known_path) {
                state
                    .functions
                    .get_mut(&key)
                    .expect("matched routine")
                    .comment = None;
            }
        }
        CommentObject::Sequence => {
            let resolved = known_path
                .then(|| {
                    crate::schema_state::replay::indexes_sequences::ownership::sequence_key(
                        state, name,
                    )
                })
                .flatten();
            let matches = |key: &(String, String)| {
                resolved.as_ref().map_or_else(
                    || {
                        key.1 == name.name
                            && name.schema.as_ref().is_none_or(|schema| schema == &key.0)
                    },
                    |resolved| resolved == key,
                )
            };
            for (key, sequence) in &mut state.sequences {
                if matches(key) {
                    sequence.comment = None;
                }
            }
        }
        _ => {}
    }
}

pub(in crate::schema_state::replay::auxiliary) fn apply_comment(
    state: &mut SchemaState,
    event: &Event,
    known_path: bool,
    at: &SchemaProvenance,
) {
    let Event::Comment {
        object_type,
        name,
        argument_types,
        comment,
        conditional,
    } = event
    else {
        unreachable!("only comment events are routed here");
    };
    if !*conditional {
        if matches!(
            object_type,
            CommentObject::View | CommentObject::MaterializedView
        ) {
            resolve::apply_view_comment(state, name, comment, at);
        } else {
            named::apply(state, event, at, known_path);
        }
        return;
    }
    if matches!(
        object_type,
        CommentObject::View | CommentObject::MaterializedView
    ) {
        resolve::apply_conditional_view_comment(state, *object_type, name, comment, at);
    } else {
        invalidate_comment(
            state,
            *object_type,
            name,
            argument_types.as_deref(),
            known_path,
        );
    }
}
