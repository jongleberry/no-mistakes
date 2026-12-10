use super::{bound_function, function_keys};
use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};
use std::collections::BTreeSet;

#[derive(Default)]
pub(in crate::schema_state::replay::auxiliary) struct ViewFunctionDependencies {
    pub(in crate::schema_state::replay::auxiliary) exact: BTreeSet<SchemaFunctionKey>,
    pub(in crate::schema_state::replay::auxiliary) candidates: BTreeSet<SchemaFunctionKey>,
    pub(in crate::schema_state::replay::auxiliary) names: BTreeSet<SqlQualifiedName>,
    pub(in crate::schema_state::replay::auxiliary) unbound_signature: Option<SqlQualifiedName>,
}

impl ViewFunctionDependencies {
    pub(in crate::schema_state::replay::auxiliary) fn has_unbound_call(&self) -> bool {
        self.unbound_signature.is_some()
            || crate::schema_state::auxiliary::view_calls::unbound_call(
                &self.names,
                &self.candidates,
            )
            .is_some()
    }
}

pub(in crate::schema_state::replay::auxiliary) fn view_function_dependencies<'a>(
    state: &SchemaState,
    calls: impl IntoIterator<Item = &'a SqlSchemaFunctionRef>,
) -> ViewFunctionDependencies {
    let mut dependencies = ViewFunctionDependencies::default();
    for call in calls {
        if let Some(key) = bound_function(state, call) {
            dependencies.exact.insert(key);
        } else {
            if has_unbound_signature(call) {
                dependencies
                    .unbound_signature
                    .get_or_insert_with(|| call.name.clone());
            }
            dependencies
                .candidates
                .extend(function_keys(state, &call.name, None));
            dependencies.names.insert(call.name.clone());
        }
    }
    dependencies
}

fn has_unbound_signature(call: &SqlSchemaFunctionRef) -> bool {
    let Some(arguments) = &call.argument_types else {
        return false;
    };
    match call.name.schema.as_deref() {
        Some("pg_catalog") => call.name.name == "count" && arguments.is_empty() && !call.count_star,
        Some(_) => true,
        None => false,
    }
}
