use super::CompiledOptions;
use crate::codebase::postgres::prepared::PreparedSqlFragment;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::rules::{LocatedRuleFinding, PostgresFindings};

pub(super) fn findings(
    rel: &str,
    fragment: &PreparedSqlFragment,
    opts: &CompiledOptions,
    source: Option<&str>,
) -> Vec<LocatedRuleFinding> {
    let statements = &fragment.statements;
    if statements.parse_failed {
        return Vec::new();
    }
    let shapes = super::super::BannedShapes {
        not_in_subquery: opts.shapes.not_in_subquery,
        count_for_existence: opts.shapes.count_for_existence,
        banned_function_call: opts.shapes.banned_function_call,
        ..Default::default()
    };
    let suppressed = fragment.suppressed_executor_line(source, super::RULE_ID);
    let line_at =
        |line: usize| suppressed.unwrap_or(fragment.line.saturating_sub(1) as usize + line);
    let locate = |(site, finding)| LocatedRuleFinding {
        finding,
        source_offset: fragment.fragment_source_position(source, site),
    };
    let mut output = Vec::new();
    for (index, select) in statements.selects.iter().enumerate() {
        output.extend(
            super::super::select_findings::located_findings_with_count_scope(
                rel,
                select,
                &shapes,
                index,
                line_at,
                !fragment.synthetic_context || select.sql_position != (1, 1),
            )
            .into_iter()
            .map(locate),
        );
    }
    output.extend(
        super::super::functions::located_findings(
            rel,
            statements,
            &shapes,
            &opts.banned_functions,
            line_at,
        )
        .into_iter()
        .map(|(index, finding)| locate((SqlFactSite::Function(index), finding))),
    );
    output
}

pub(super) fn extend(output: &mut PostgresFindings, candidates: Vec<LocatedRuleFinding>) {
    let located: std::collections::BTreeSet<_> = candidates
        .iter()
        .filter(|item| item.source_offset.is_some())
        .map(|item| item.finding.clone())
        .collect();
    let existing: std::collections::BTreeSet<_> =
        output.0.iter().map(|item| item.finding.clone()).collect();
    output
        .0
        .retain(|item| item.source_offset.is_some() || !located.contains(&item.finding));
    output.extend(candidates.into_iter().filter(|item| {
        item.source_offset.is_some()
            || !existing.contains(&item.finding) && !located.contains(&item.finding)
    }));
}
