use crate::schema_state::type_identity::{
    canonical_type_name, generated_array_may_precede, qualified_type_identity,
};
use crate::schema_state::{
    is_catalog_builtin_type_name, ColumnTypeUncertainty, PossibleTypeSchemas, SchemaProvenance,
    SchemaState, SqlQualifiedName,
};

mod catalog;

pub(in crate::schema_state::replay) fn unresolved_type_search_path(
    state: &SchemaState,
    unresolved: bool,
) -> Option<Vec<String>> {
    (unresolved && state.search_path_explicit).then(|| state.search_path.clone())
}

#[derive(Default)]
pub(in crate::schema_state::replay) struct TypeBinding {
    pub(in crate::schema_state::replay) enum_type: Option<(String, String)>,
    pub(in crate::schema_state::replay) row_type: Option<(String, String)>,
    domain: Option<(String, String)>,
    possible_schemas: Option<PossibleTypeSchemas>,
    catalog_builtin: bool,
}

impl TypeBinding {
    pub(in crate::schema_state::replay) fn catalog_array<'a>(
        &self,
        candidate: Option<&'a str>,
    ) -> Option<&'a str> {
        candidate.filter(|_| self.catalog_builtin)
    }

    pub(in crate::schema_state::replay) fn is_proven(&self) -> bool {
        self.possible_schemas.is_none()
    }

    pub(in crate::schema_state::replay) fn uncertainty(
        &self,
        origin: &SchemaProvenance,
    ) -> Option<ColumnTypeUncertainty> {
        self.possible_schemas
            .clone()
            .map(|possible_schemas| ColumnTypeUncertainty {
                origin: origin.clone(),
                possible_schemas,
            })
    }

    pub(in crate::schema_state::replay) fn domain_name(&self, data_type: &str) -> Option<String> {
        self.domain
            .as_ref()
            .map(|key| canonical_type_name(key, data_type))
    }
}

pub(in crate::schema_state::replay) fn bind_type(
    state: &SchemaState,
    name: Option<&SqlQualifiedName>,
) -> TypeBinding {
    let Some(name) = name else {
        return TypeBinding::default();
    };
    if let Some(key) = qualified_type_identity(
        state,
        name.schema.as_deref(),
        &name.name,
        &state.search_path,
    ) {
        let enumeration = state.enums.get(&key);
        if enumeration.is_some_and(|item| item.possibly_dropped) {
            return TypeBinding {
                possible_schemas: Some(unresolved_schemas(state)),
                ..TypeBinding::default()
            };
        }
        let is_enum = enumeration.is_some();
        if is_enum && name.schema.is_none() {
            let mut possible: Vec<_> = state
                .search_path
                .iter()
                .take_while(|schema| **schema != key.0)
                // Replay cannot exclude an unselected type in an earlier application namespace.
                .filter(|schema| {
                    !matches!(schema.as_str(), "pg_catalog" | "pg_temp")
                        && can_shadow_type(state, schema, &name.name)
                })
                .cloned()
                .collect();
            if !possible.is_empty() {
                possible.push(key.0);
                return TypeBinding {
                    possible_schemas: Some(PossibleTypeSchemas::ShadowedEnum(possible)),
                    ..TypeBinding::default()
                };
            }
        }
        let domain = state.domains.get(&key);
        let is_row = !is_enum && domain.is_none() && state.relations.contains_key(&key);
        if domain.is_some() && generated_array_may_precede(state, name, &key.0) {
            return TypeBinding {
                possible_schemas: Some(unresolved_schemas(state)),
                ..TypeBinding::default()
            };
        }
        // A qualified reference identifies its domain even when replay cannot prove the base type.
        let domain_bound =
            domain.is_some() && (name.schema.is_some() || !state.uncertain_domains.contains(&key));
        return TypeBinding {
            enum_type: is_enum.then(|| key.clone()),
            row_type: is_row.then(|| key.clone()),
            domain: domain_bound.then_some(key),
            possible_schemas: (domain == Some(&false)).then(|| unresolved_schemas(state)),
            ..TypeBinding::default()
        };
    }
    let builtin = name
        .schema
        .as_deref()
        .is_none_or(|schema| schema == "pg_catalog")
        && is_catalog_builtin_type_name(&name.name)
        && !catalog::unqualified_array_can_shadow_catalog(state, name);
    TypeBinding {
        possible_schemas: (!builtin).then(|| unresolved_schemas(state)),
        catalog_builtin: builtin,
        ..TypeBinding::default()
    }
}

fn can_shadow_type(state: &SchemaState, schema: &str, name: &str) -> bool {
    // Opaque DDL can recreate a dropped name. A generated array can reuse an underscore name.
    name.starts_with('_')
        || state
            .dropped_type_names
            .get(&(schema.to_owned(), name.to_owned()))
            .is_none_or(|gaps| *gaps != state.opaque_statements.len())
}

fn unresolved_schemas(state: &SchemaState) -> PossibleTypeSchemas {
    PossibleTypeSchemas::Unresolved(unresolved_type_search_path(state, true))
}

pub(in crate::schema_state::replay) fn domain_casts<'a>(
    state: &SchemaState,
    expressions: impl IntoIterator<Item = &'a sqlparser::ast::Expr>,
    unknown_path: bool,
) -> std::collections::BTreeMap<String, String> {
    use crate::schema_state::pg_type::{format_type_reference, lookup_name};
    use sqlparser::ast::Expr;
    use std::collections::BTreeMap;
    use std::ops::ControlFlow;

    let mut bindings = BTreeMap::new();
    if state.domains.is_empty() {
        return bindings;
    }
    for expression in expressions {
        let _ = crate::erased_visit_fn::visit_expressions(expression, |node| {
            let data_type = match node {
                Expr::Cast { data_type, .. } => data_type,
                Expr::TypedString(typed) => &typed.data_type,
                _ => return ControlFlow::<()>::Continue(()),
            };
            let Some(name) =
                lookup_name(data_type).filter(|name| !unknown_path || name.schema.is_some())
            else {
                return ControlFlow::Continue(());
            };
            if let Some(key) = qualified_type_identity(
                state,
                name.schema.as_deref(),
                &name.name,
                &state.search_path,
            )
            .filter(|key| state.domains.get(key) == Some(&true))
            .filter(|key| {
                name.schema.is_some()
                    || (!state.uncertain_domains.contains(key)
                        && !state
                            .search_path
                            .iter()
                            .take_while(|schema| **schema != key.0)
                            .any(|schema| {
                                schema != "pg_catalog"
                                    && !state.fresh_schema_excludes_type(schema, &name.name)
                                    && can_shadow_type(state, schema, &name.name)
                            }))
            }) {
                let authored = format_type_reference(data_type);
                let bound = canonical_type_name(&key, &authored);
                bindings.insert(authored, bound);
            }
            ControlFlow::Continue(())
        });
    }
    bindings
}
