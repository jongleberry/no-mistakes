use super::super::super::resolve_names::catalog_type_is_first;
use crate::schema_state::{
    catalog_name_for_display_type, SchemaFunction, SchemaFunctionKey, SchemaState, SqlQualifiedName,
};

mod pg_casts;
use pg_casts::{implicit_cast_preferred, is_concrete_builtin};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgMatch {
    Exact,
    Implicit { preferred: bool },
    Incompatible,
    Possible,
}

struct Candidate<'a> {
    key: &'a SchemaFunctionKey,
    exact_count: usize,
    preferred_count: usize,
}

pub(super) fn resolve_widened_call(
    state: &SchemaState,
    schema: &str,
    name: &str,
    signature: &[String],
    candidates: &[(&SchemaFunctionKey, &SchemaFunction)],
    known_path: bool,
) -> Option<SchemaFunctionKey> {
    if signature.is_empty()
        || candidates.is_empty()
        || has_opaque_conflict(state, schema, name)
        || (signature.len() == 1 && has_same_named_type(state, schema, name))
    {
        return None;
    }
    if candidates
        .iter()
        .any(|(_, func)| func.has_variadic_input() || !func.has_proven_identity())
    {
        return None;
    }
    let mut coercible = Vec::new();
    for &(key, func) in candidates {
        let mut exact_count = 0usize;
        let mut preferred_count = 0usize;
        let mut incompatible = false;
        let mut uncertain = false;
        for (arg, param) in signature.iter().zip(&key.argument_types) {
            match classify_arg(state, func, arg, param, known_path) {
                ArgMatch::Exact => exact_count += 1,
                ArgMatch::Implicit { preferred } => preferred_count += usize::from(preferred),
                ArgMatch::Incompatible => {
                    incompatible = true;
                    break;
                }
                ArgMatch::Possible => uncertain = true,
            }
        }
        if incompatible {
            continue;
        }
        if uncertain {
            return None;
        }
        coercible.push(Candidate {
            key,
            exact_count,
            preferred_count,
        });
    }
    select_unique(&coercible)
}

fn select_unique(candidates: &[Candidate<'_>]) -> Option<SchemaFunctionKey> {
    let max_exact = candidates.iter().map(|c| c.exact_count).max()?;
    let best_exact: Vec<_> = candidates
        .iter()
        .filter(|c| c.exact_count == max_exact)
        .collect();
    if let [sole] = best_exact.as_slice() {
        return Some(sole.key.clone());
    }
    let max_preferred = best_exact
        .iter()
        .map(|c| c.preferred_count)
        .max()
        .unwrap_or(0);
    if max_preferred == 0 {
        return None;
    }
    let best_preferred: Vec<_> = best_exact
        .iter()
        .copied()
        .filter(|c| c.preferred_count == max_preferred)
        .collect();
    match best_preferred.as_slice() {
        [sole] => Some(sole.key.clone()),
        _ => None,
    }
}

fn has_opaque_conflict(state: &SchemaState, schema: &str, name: &str) -> bool {
    (0..state.opaque_statements.len()).any(|index| {
        state.opaque_routine_applies(index, Some(schema)) == Some(true)
            && state
                .opaque_exact_routine_targets(index)
                .is_none_or(|targets| {
                    targets
                        .iter()
                        .any(|(key, _)| key.schema == schema && key.name == name)
                })
    })
}

fn classify_arg(
    state: &SchemaState,
    func: &SchemaFunction,
    arg: &str,
    param: &str,
    known_path: bool,
) -> ArgMatch {
    if arg == param && arg != "unknown" {
        return ArgMatch::Exact;
    }
    if !func.type_candidates.is_empty()
        || !type_unshadowed(state, arg, known_path)
        || !type_unshadowed(state, param, known_path)
    {
        return ArgMatch::Possible;
    }
    if let Some(preferred) = implicit_cast_preferred(arg, param) {
        return ArgMatch::Implicit { preferred };
    }
    if arg.ends_with("[]") && param.ends_with("[]") {
        return ArgMatch::Possible;
    }
    if is_concrete_builtin(arg) && is_concrete_builtin(param) {
        ArgMatch::Incompatible
    } else {
        ArgMatch::Possible
    }
}

fn type_unshadowed(state: &SchemaState, data_type: &str, known_path: bool) -> bool {
    let scalar = data_type.trim_end_matches("[]");
    let catalog_name = if scalar == r#""char""# {
        "char"
    } else {
        catalog_name_for_display_type(scalar)
    };
    let qname = SqlQualifiedName {
        schema: None,
        name: catalog_name.to_owned(),
    };
    known_path
        && !state.has_unmodeled_temp_tables
        && catalog_type_is_first(state, &qname)
        && !has_temp_type(state, scalar)
        && !has_temp_type(state, catalog_name)
}

fn has_temp_type(state: &SchemaState, name: &str) -> bool {
    let key = ("pg_temp".to_owned(), name.to_owned());
    state.relations.contains_key(&key)
        || state.enums.contains_key(&key)
        || state.domains.contains_key(&key)
}

fn has_same_named_type(state: &SchemaState, schema: &str, name: &str) -> bool {
    let key = (schema.to_owned(), name.to_owned());
    state.domains.contains_key(&key)
        || state.enums.contains_key(&key)
        || state.relations.contains_key(&key)
        || state.possible_tables.contains_key(&key)
        || state.uncertain_domains.contains(&key)
        || state.sequences.contains_key(&key)
        || state
            .opaque_statements
            .iter()
            .any(|gap| gap.target.as_ref() == Some(&key))
}
