use super::RelationKey;
use crate::idents::ident_key;
use crate::migration_order::cmp_sql_rel;
use crate::schema_state::replay::auxiliary::domains::RoleDomain;
use crate::schema_state::{
    call_arguments::known_signature_with_casts, SchemaFunctionKey, SchemaProvenance,
    SqlQualifiedName,
};
use sqlparser::ast::{Expr, Function, Value};
use std::collections::{BTreeMap, BTreeSet};

mod named_types;

#[derive(Clone, Copy)]
pub(super) enum DroppedObject<'a> {
    Function {
        key: &'a SchemaFunctionKey,
        overloaded: bool,
        introduced_at: Option<&'a SchemaProvenance>,
    },
    NamedTypes {
        enumeration: Option<&'a RelationKey>,
        domains: &'a BTreeSet<RelationKey>,
        possible: &'a BTreeSet<RelationKey>,
        role_domain: Option<&'a RoleDomain>,
    },
    UntrackedFunction(&'a SqlQualifiedName, bool),
    UntrackedType(&'a SqlQualifiedName),
}

pub(super) enum Reference {
    Bound,
    Unresolved,
}

impl DroppedObject<'_> {
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Function { .. } | Self::UntrackedFunction(..) => {
                "expression may reference a dropped function"
            }
            Self::NamedTypes { .. } | Self::UntrackedType(_) => {
                "expression may reference a dropped type"
            }
        }
    }

    pub(super) fn reference(
        self,
        expression: &Expr,
        columns: &BTreeMap<String, String>,
        cast_types: &BTreeMap<String, String>,
        established: Option<&SchemaProvenance>,
    ) -> Option<Reference> {
        use super::super::super::type_references::cast_type;
        match self {
            Self::NamedTypes {
                enumeration,
                domains,
                possible,
                role_domain,
            } => named_types::reference(
                expression,
                cast_types,
                enumeration,
                domains,
                possible,
                role_domain,
            ),
            Self::UntrackedType(target) => {
                let cast = cast_type(expression)?;
                matches_name(&cast.name, cast.schema.as_deref(), target)
                    .then_some(Reference::Unresolved)
            }
            Self::UntrackedFunction(_, true) if super::possible_operator(expression, columns) => {
                Some(Reference::Unresolved)
            }
            Self::UntrackedFunction(target, _) => {
                if let Some(reference) = procedure_reference(expression, target, false) {
                    return Some(reference);
                }
                let Expr::Function(call) = expression else {
                    return None;
                };
                let (schema, name) = call_name(call)?;
                matches_name(&name, schema.as_deref(), target).then_some(Reference::Unresolved)
            }
            Self::Function {
                key,
                overloaded,
                introduced_at,
            } => {
                let before_expression = introduced_at.is_some_and(|introduced| {
                    established.is_some_and(|established| {
                        cmp_sql_rel(&introduced.file, &established.file)
                            .then(introduced.line.cmp(&established.line))
                            == std::cmp::Ordering::Less
                    })
                });
                let target = SqlQualifiedName {
                    schema: Some(key.schema.clone()),
                    name: key.name.clone(),
                };
                if let Some(reference) = procedure_reference(
                    expression,
                    &target,
                    before_expression && key.argument_types.is_empty(),
                ) {
                    return Some(reference);
                }
                let Expr::Function(call) = expression else {
                    return None;
                };
                let (schema, routine) = call_name(call)?;
                match reference_to(
                    &routine,
                    schema.as_deref(),
                    &key.name,
                    &key.schema,
                    overloaded,
                ) {
                    Some(Reference::Bound)
                        if !before_expression
                            || !known_signature_with_casts(call, columns, cast_types)
                                .is_some_and(|types| {
                                    types
                                        .iter()
                                        .map(|raw| {
                                            super::super::explicit_builtin_display(raw)
                                                .unwrap_or(raw)
                                        })
                                        .eq(key.argument_types.iter().map(String::as_str))
                                }) =>
                    {
                        Some(Reference::Unresolved)
                    }
                    reference => reference,
                }
            }
        }
    }
}

fn procedure_reference(
    expression: &Expr,
    target: &SqlQualifiedName,
    exact_zero_args: bool,
) -> Option<Reference> {
    use crate::schema_state::oid_literals;

    let value = oid_literals::literal(expression, "regprocedure")?;
    if matches!(value.value, Value::Null) {
        return None;
    }
    let Some((name, zero_args)) = oid_literals::routine_name(value) else {
        return Some(Reference::Unresolved);
    };
    if !matches_name(&name.name, name.schema.as_deref(), target) {
        return None;
    }
    if exact_zero_args && zero_args && name.schema.is_some() {
        Some(Reference::Bound)
    } else {
        Some(Reference::Unresolved)
    }
}

fn call_name(call: &Function) -> Option<(Option<String>, String)> {
    let mut parts = call
        .name
        .0
        .iter()
        .rev()
        .filter_map(|part| part.as_ident())
        .map(ident_key);
    let name = parts.next()?;
    Some((parts.next(), name))
}

fn matches_name(name: &str, schema: Option<&str>, target: &SqlQualifiedName) -> bool {
    name == target.name
        && schema.is_none_or(|schema| target.schema.as_deref().is_none_or(|owner| schema == owner))
}

fn reference_to(
    name: &str,
    schema: Option<&str>,
    dropped_name: &str,
    dropped_schema: &str,
    overloaded: bool,
) -> Option<Reference> {
    if name != dropped_name {
        return None;
    }
    match schema {
        Some(schema) if schema != dropped_schema => None,
        Some(_) if !overloaded => Some(Reference::Bound),
        _ => Some(Reference::Unresolved),
    }
}
