use super::{scan::finding, UNION_ARM_PER_ITEM};
use crate::codebase::postgres::EmbeddedSqlFileFacts;
use crate::codebase::rules::PostgresFindings;
use sqlparser::ast::{SetExpr, SetOperator, SetQuantifier, Statement};
use std::collections::BTreeSet;

pub(super) fn record(file: &str, facts: &EmbeddedSqlFileFacts, findings: &mut PostgresFindings) {
    if facts.runtime_loop_appends.is_empty() {
        return;
    }
    let executed_sites: BTreeSet<_> = facts
        .call_fragments
        .values()
        .flatten()
        .filter_map(|fragment| fragment.append_site)
        .chain(facts.calls.iter().flat_map(|call| {
            call.variants
                .iter()
                .flat_map(|variant| variant.append_sites.iter().copied())
        }))
        .collect();
    let lines = facts
        .runtime_loop_appends
        .iter()
        .filter(|fragment| {
            fragment
                .append_site
                .is_some_and(|site| executed_sites.contains(&site))
                && union_all_arm(&fragment.sql)
        })
        .map(|fragment| fragment.line.max(1))
        .collect::<BTreeSet<_>>();
    lines.into_iter().for_each(|line| {
            findings.push(finding(
                file,
                line as usize,
                "A loop adds one UNION ALL arm per item. Use = ANY($1) when duplicates do not matter, or preserve duplicate inputs with unnest($1) and CROSS JOIN LATERAL.",
                UNION_ARM_PER_ITEM,
            ));
        });
}

fn union_all_arm(fragment: &str) -> bool {
    let Ok(statements) =
        no_mistakes_postgres_sql::parse_postgres_sql(&format!("SELECT NULL {fragment}"))
    else {
        return false;
    };
    let [Statement::Query(query)] = statements.as_slice() else {
        return false;
    };
    matches!(
        query.body.as_ref(),
        SetExpr::SetOperation {
            op: SetOperator::Union,
            set_quantifier: SetQuantifier::All,
            ..
        }
    )
}
