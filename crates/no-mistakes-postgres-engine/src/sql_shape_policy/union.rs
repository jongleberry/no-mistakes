use crate::embedded::{has_raw_hole, CallSqlFragment, CallSqlFragmentAssembly};
use crate::EmbeddedSqlFileFacts;
use sqlparser::ast::{SetExpr, SetOperator, SetQuantifier, Statement};
use std::collections::BTreeMap;
pub fn executor_lines(facts: &EmbeddedSqlFileFacts) -> BTreeMap<u32, Vec<u32>> {
    let mut sites: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (span, fragments) in &facts.call_fragments {
        let Some(index) = facts.call_spans.iter().position(|call| call == span) else {
            continue;
        };
        for site in fragments.iter().filter_map(|fragment| fragment.append_site) {
            sites.entry(site).or_default().push(facts.calls[index].line);
        }
    }
    for call in &facts.calls {
        for site in call
            .variants
            .iter()
            .flat_map(|variant| &variant.append_sites)
        {
            sites.entry(*site).or_default().push(call.line);
        }
    }
    sites
}

/// Whether a part of these appends was not read: an unresolved `${...}`, or a branch that
/// only the executor's pieces record.
pub fn partly_read(facts: &EmbeddedSqlFileFacts, appends: &[&CallSqlFragment]) -> bool {
    let opaque = |site| {
        facts.call_fragments.values().flatten().any(|piece| {
            piece.append_site == Some(site) && piece.assembly == CallSqlFragmentAssembly::Opaque
        })
    };
    appends
        .iter()
        .any(|append| has_raw_hole(&append.sql) || append.append_site.is_some_and(opaque))
}

pub fn union_all_arm(fragment: &str) -> Option<bool> {
    if fragment.trim().is_empty() {
        return None;
    }
    let Ok(statements) =
        no_mistakes_postgres_sql::parse_postgres_sql(&format!("SELECT NULL {fragment}"))
    else {
        return None;
    };
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    let mut body = query.body.as_ref();
    while let SetExpr::SetOperation {
        op,
        set_quantifier,
        left,
        ..
    } = body
    {
        if *op == SetOperator::Union && *set_quantifier == SetQuantifier::All {
            return Some(true);
        }
        body = left;
    }
    Some(false)
}
