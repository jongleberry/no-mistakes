//! The rows of an exported list built with `map`, `flatMap` or `filter`,
//! closed exactly as the module that declares it would close it.
use super::declared::truthiness_key;
use super::{ExportedLiterals, Module, Program};
use crate::embedded::walk::closed_values::domains::arrays::close_module;
use crate::embedded::walk::closed_values::domains::Domains;
use std::collections::BTreeMap;

/// The module's own closed values, built only when a list needs them.
pub(super) fn closed(
    module: &Module<'_, '_>,
    program: &Program<'_>,
    source: &str,
) -> Option<Domains> {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::Expression;
    let derived = module.exports.values().any(|local| {
        let init = module
            .consts
            .get(local.as_str())
            .and_then(|item| item.init.as_ref());
        matches!(init.map(unwrap_ts_wrappers), Some(Expression::CallExpression(call))
            if matches!(unwrap_ts_wrappers(&call.callee), Expression::StaticMemberExpression(member)
                if matches!(member.property.name.as_str(), "map" | "flatMap" | "filter")))
    });
    derived.then(|| {
        let mut domains = Domains {
            reassigned: super::super::super::assigned::Assigned::collect(program, None),
            ..Domains::default()
        };
        close_module(program, source, &mut domains);
        domains
    })
}

pub(super) fn rows(domains: &Domains, name: &str, local: &str) -> Option<ExportedLiterals> {
    if local != name {
        return None;
    }
    let rows = domains.rows_of(local)?;
    if rows.count != rows.items.len() || !rows.opaque_fields.is_empty() {
        return None;
    }
    let exported = rows
        .items
        .iter()
        .map(|row| {
            if !row.deferred.is_empty() || row.contains_key("") {
                return None;
            }
            let strings = row.iter().map(|(key, value)| (key.clone(), value.clone()));
            let flags = row.flags.iter().map(|(field, truthy)| {
                (
                    truthiness_key(field),
                    if *truthy { "1" } else { "" }.to_owned(),
                )
            });
            Some(strings.chain(flags).collect::<BTreeMap<_, _>>())
        })
        .collect::<Option<Vec<_>>>()?;
    (!exported.is_empty()).then_some(ExportedLiterals::Rows(exported))
}
