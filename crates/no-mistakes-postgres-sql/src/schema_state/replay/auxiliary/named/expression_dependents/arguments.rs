use super::DroppedObject;
use crate::idents::ident_key;
use crate::schema_state::call_arguments::known_signature;
use sqlparser::ast::Expr;
use std::collections::BTreeMap;

pub(super) enum Reference {
    Bound,
    Unresolved,
}

impl DroppedObject<'_> {
    pub(super) fn reference(
        &self,
        expression: &Expr,
        columns: &BTreeMap<String, String>,
    ) -> Option<Reference> {
        match self {
            Self::Enum((schema, name)) => {
                let cast = super::super::super::type_references::cast_type(expression)?;
                reference_to(&cast.name, cast.schema.as_deref(), name, schema, false)
            }
            Self::Function {
                key,
                overloaded,
                proven,
            } => {
                let Expr::Function(call) = expression else {
                    return None;
                };
                let mut name = call
                    .name
                    .0
                    .iter()
                    .rev()
                    .filter_map(|part| part.as_ident())
                    .map(ident_key);
                let routine = name.next()?;
                let schema = name.next();
                match reference_to(
                    &routine,
                    schema.as_deref(),
                    &key.name,
                    &key.schema,
                    *overloaded,
                ) {
                    Some(Reference::Bound)
                        if !proven
                            || known_signature(call, columns).as_ref()
                                != Some(&key.argument_types) =>
                    {
                        Some(Reference::Unresolved)
                    }
                    reference => reference,
                }
            }
        }
    }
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
