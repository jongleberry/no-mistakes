use crate::idents::ident_key;
use sqlparser::ast::{Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectNamePart};

/// The schema of a syntactic `count(*)` call, if it has one.
pub(crate) fn count_star(call: &Function) -> Option<Option<&str>> {
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    if !matches!(
        args.args.as_slice(),
        [FunctionArg::Unnamed(FunctionArgExpr::Wildcard)]
    ) || args.duplicate_treatment.is_some()
        || !args.clauses.is_empty()
        || !call.within_group.is_empty()
    {
        return None;
    }
    count_schema(call)
}

pub(crate) fn ordered_set_count(call: &Function) -> bool {
    !call.within_group.is_empty() && count_schema(call).is_some()
}

fn count_schema(call: &Function) -> Option<Option<&str>> {
    match call.name.0.as_slice() {
        [ObjectNamePart::Identifier(name)] if ident_key(name) == "count" => Some(None),
        [ObjectNamePart::Identifier(schema), ObjectNamePart::Identifier(name)]
            if ident_key(schema) == "pg_catalog" && ident_key(name) == "count" =>
        {
            Some(Some("pg_catalog"))
        }
        _ => None,
    }
}
