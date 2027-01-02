//! Match a residual to its prepared input by profile and exact call span.
//! Several applications may inspect the same file and call.
use super::{
    CheckFactMap, Path, RuleFinding, SqlObligationVerdict, SqlResidualReason, SqlVerdictStatus,
};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlOptions};
use std::collections::BTreeMap;

type Inputs<'a> = BTreeMap<(u32, u32), &'a EmbeddedSqlCall>;

#[derive(Default)]
pub(super) struct Index<'a> {
    files: BTreeMap<(&'a EmbeddedSqlOptions, &'a str), Inputs<'a>>,
}

impl<'a> Index<'a> {
    pub(super) fn advice(
        &mut self,
        root: &Path,
        facts: &'a CheckFactMap,
        row: &'a SqlObligationVerdict,
    ) -> String {
        if !matches!(
            row.rule.as_str(),
            "postgres-catalog-counts" | "postgres-no-duplicate-keyed-lookups"
        ) {
            return String::new();
        }
        let calls = self
            .files
            .entry((&row.profile, &row.file))
            .or_insert_with(|| {
                let path = no_mistakes::config::resolve(root, row.file.as_ref());
                let Ok(file) = facts.embedded_sql(&path, &row.profile) else {
                    return Inputs::new();
                };
                file.call_spans
                    .iter()
                    .copied()
                    .zip(&file.calls)
                    .filter(|(_, call)| call.is_unanalyzable())
                    .collect()
            });
        calls
            .get(&row.span)
            .map_or_else(String::new, |call| call.input_advice())
    }
}

// Only combine gaps about the query text itself. A proven violation, a
// catalog question or any additional explanation still needs its own row.
pub(super) fn query_reason(
    facts: &CheckFactMap,
    finding: &RuleFinding,
    rows: &[&SqlObligationVerdict],
) -> Option<SqlResidualReason> {
    if crate::check_runner::parse_sites::sql_file(finding)
        || rows.iter().any(|r| r.status != SqlVerdictStatus::Abstain)
    {
        return None;
    }
    let reason = facts.verdict_gap(rows[0])?;
    rows[1..]
        .iter()
        .all(|row| facts.verdict_gap(row) == Some(reason))
        .then_some(reason)
}
