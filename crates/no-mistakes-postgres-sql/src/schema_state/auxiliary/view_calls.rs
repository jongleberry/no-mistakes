use super::super::SqlQualifiedName;
use super::SchemaFunctionKey;
use crate::idents::pg_quote_ident;
use std::collections::BTreeSet;

pub(crate) fn unbound_call<'a>(
    calls: &'a BTreeSet<SqlQualifiedName>,
    candidates: &BTreeSet<SchemaFunctionKey>,
) -> Option<&'a SqlQualifiedName> {
    let names: BTreeSet<_> = candidates
        .iter()
        .map(|candidate| (candidate.schema.as_str(), candidate.name.as_str()))
        .collect();
    calls.iter().find(|call| match call.schema.as_deref() {
        None => true,
        Some("pg_catalog") => false,
        Some(schema) => !names.contains(&(schema, call.name.as_str())),
    })
}

pub(super) fn unbound_call_message(call: &SqlQualifiedName) -> String {
    let name = pg_quote_ident(&call.name);
    let qualified = match &call.schema {
        Some(schema) => format!("{}.{name}", pg_quote_ident(schema)),
        None => name,
    };
    format!("unbound function call {qualified}")
}
