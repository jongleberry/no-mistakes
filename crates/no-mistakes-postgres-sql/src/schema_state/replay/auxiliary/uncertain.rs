use super::{domains, named, views, Event};
use crate::schema_state::{
    SchemaFunctionKey, SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef,
};
pub(in crate::schema_state::replay) fn invalidate_skipped_mutation(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    if let Event::RenameFunction {
        target,
        new,
        conditional,
    } = event
    {
        super::routine_rename::apply(state, target, new, *conditional, false, at);
    }
    if let Event::Comment {
        object_type: sqlparser::ast::CommentObject::Function,
        name,
        argument_types,
        ..
    } = event
    {
        let target = SqlSchemaFunctionRef {
            name: name.clone(),
            argument_types: argument_types.clone(),
            count_star: false,
            argument_count: None,
            unsupported_count_syntax: false,
        };
        for key in routine_targets(state, &target, false, false) {
            let function = state.functions.get_mut(&key).expect("matched routine");
            function.comment = None;
        }
    }
    invalidate_named_mutation(state, event, false, at);
    views::invalidate_view_mutation(state, event, false, None, at);
}

pub(super) fn invalidate_named_mutation(
    state: &mut SchemaState,
    event: &Event,
    known_path: bool,
    at: &SchemaProvenance,
) {
    match event {
        Event::AddEnumValue { name, .. } | Event::RenameEnumValue { name, .. } => {
            invalidate_enum(state, name, None, known_path, at);
        }
        Event::DropDomain { name, cascade, .. } => domains::invalidate_drop(state, name, *cascade),
        Event::DropType { name, cascade, .. } => {
            invalidate_enum(state, name, Some(*cascade), known_path, at)
        }
        Event::ConditionalEnumMutation {
            name,
            cascade,
            may_drop,
        } => invalidate_enum(state, name, may_drop.then_some(*cascade), known_path, at),
        Event::CreateFunction(create) if create.replace => {
            invalidate_routine(state, &create.target, true, false, known_path, at);
        }
        Event::DropFunction {
            target, cascade, ..
        } => {
            invalidate_routine(state, target, false, *cascade, known_path, at);
        }
        Event::ConditionalRoutineMutation {
            target,
            replace,
            cascade,
        } => {
            invalidate_routine(state, target, *replace, *cascade, known_path, at);
        }
        _ => (),
    }
}
fn invalidate_enum(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    drop_cascade: Option<bool>,
    known_path: bool,
    at: &SchemaProvenance,
) {
    let resolved = match drop_cascade {
        Some(cascade) => domains::drops::possible_type_drop(state, name, known_path, cascade),
        None => known_path.then(|| named::enum_key(state, name)).flatten(),
    };
    let matches = |key: &(String, String)| {
        resolved.as_ref().map_or_else(
            || key.1 == name.name && name.schema.as_ref().is_none_or(|schema| schema == &key.0),
            |resolved| resolved == key,
        )
    };
    for (key, item) in &mut state.enums {
        if matches(key) {
            item.values_uncertain = true;
            item.possibly_dropped |= drop_cascade.is_some();
        }
    }
    if drop_cascade == Some(true) {
        let views = super::type_references::view_dependents(state, matches, |column| {
            column.enum_type.as_ref().is_some_and(matches)
        });
        super::type_references::invalidate_view_candidates(state, name, at);
        let routines = state
            .functions
            .iter()
            .filter(|(_, function)| function.type_dependencies.iter().any(matches))
            .map(|(key, _)| key.clone())
            .collect();
        named::invalidate_functions(state, routines, at);
        super::type_columns::invalidate_conditional_enum_dependents(
            state,
            &views,
            |column| column.enum_type.as_ref().is_some_and(matches),
            at,
        );
    }
}

fn invalidate_routine(
    state: &mut SchemaState,
    target: &SqlSchemaFunctionRef,
    replace: bool,
    cascade: bool,
    known_path: bool,
    at: &SchemaProvenance,
) {
    let roots = routine_targets(state, target, replace, known_path);
    if cascade {
        if roots.is_empty() || !known_path {
            named::invalidate_untracked_function(state, &target.name, at);
        }
        named::invalidate_functions(state, roots, at);
    } else {
        for key in roots {
            let function = state.functions.get_mut(&key).expect("matched routine");
            function.identity_uncertain = true;
        }
    }
}

pub(super) fn routine_targets(
    state: &SchemaState,
    target: &SqlSchemaFunctionRef,
    replace: bool,
    known_path: bool,
) -> Vec<SchemaFunctionKey> {
    let name = &target.name;
    let signature = target.argument_types.as_deref();
    if replace {
        if let Some(keys) = super::routine_gaps::replacement_keys(state, target, known_path) {
            return keys
                .into_iter()
                .filter(|key| state.functions.contains_key(key))
                .collect();
        }
    } else if known_path {
        let resolved = named::function_keys(state, name, signature);
        if !resolved.is_empty()
            && resolved
                .iter()
                .all(|key| state.functions[key].has_proven_identity())
        {
            return resolved;
        }
    }
    let candidate_path = if replace {
        super::routine_gaps::possible_creation_path(state, known_path)
    } else {
        known_path.then_some(state.search_path.as_slice())
    };
    state
        .functions
        .keys()
        .filter(|key| {
            key.name == name.name
                && (name.schema.is_some()
                    || candidate_path
                        .is_none_or(|path| key.schema != "pg_temp" && path.contains(&key.schema)))
                && name
                    .schema
                    .as_ref()
                    .is_none_or(|owner| owner == &key.schema)
                && signature.is_none_or(|types| {
                    types.len() == key.argument_types.len()
                        && types.iter().zip(&key.argument_types).all(|(raw, bound)| {
                            super::routine_gaps::argument_matches(
                                state,
                                raw,
                                bound,
                                replace && known_path,
                            )
                        })
                })
        })
        .cloned()
        .collect()
}
