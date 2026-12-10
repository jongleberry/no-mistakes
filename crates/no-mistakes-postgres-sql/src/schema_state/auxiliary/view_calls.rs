use super::super::SqlQualifiedName;
use super::SchemaFunctionKey;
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
