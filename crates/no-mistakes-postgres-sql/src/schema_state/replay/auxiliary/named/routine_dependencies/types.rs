use crate::schema_state::type_identity::qualified_type_identity;
use crate::schema_state::{SchemaState, SqlQualifiedName, SqlSchemaCreateFunction};
use std::collections::BTreeSet;

type TypeKey = (String, String);

pub(in crate::schema_state::replay::auxiliary::named) struct TypeBindings {
    pub(in crate::schema_state::replay::auxiliary::named) signature: Vec<Option<TypeKey>>,
    pub(in crate::schema_state::replay::auxiliary::named) exact: BTreeSet<TypeKey>,
    pub(in crate::schema_state::replay::auxiliary::named) candidates: BTreeSet<SqlQualifiedName>,
}

pub(in crate::schema_state::replay::auxiliary::named) fn bind_types(
    state: &SchemaState,
    create: &SqlSchemaCreateFunction,
) -> TypeBindings {
    let mut exact = BTreeSet::new();
    let mut candidates = BTreeSet::new();
    let mut bind = |name: &SqlQualifiedName| {
        let identity = qualified_type_identity(
            state,
            name.schema.as_deref(),
            &name.name,
            &state.search_path,
        );
        if let Some(key) = identity
            .as_ref()
            .filter(|key| state.enums.contains_key(*key) || state.domains.get(*key) == Some(&true))
        {
            exact.insert(key.clone());
        } else if !super::super::catalog_type_is_first(state, name) {
            candidates.insert(name.clone());
        }
        identity
    };
    let signature = create
        .signature_type_names
        .iter()
        .map(|name| name.as_ref().and_then(&mut bind))
        .collect();
    for name in &create.body_type_names {
        bind(name);
    }
    TypeBindings {
        signature,
        exact,
        candidates,
    }
}
