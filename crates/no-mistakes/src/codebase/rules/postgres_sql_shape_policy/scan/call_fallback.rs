use super::CompiledOptions;
use crate::codebase::postgres::prepared::PreparedSqlFragment;
use crate::codebase::rules::PostgresFindings;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn findings(
    rel: &str,
    fragment: &PreparedSqlFragment,
    opts: &CompiledOptions,
    source: Option<&str>,
) -> Vec<RuleFinding> {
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
    let mut output = Vec::new();
    for (index, select) in statements.selects.iter().enumerate() {
        output.extend(
            super::super::select_findings::located_findings_with_count_scope(
                rel,
                select,
                &shapes,
                index,
                line_at,
                !fragment.synthetic_context,
            )
            .into_iter()
            .map(|(_, finding)| finding),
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
        .map(|(_, finding)| finding),
    );
    output
}

pub(super) fn extend(output: &mut PostgresFindings, candidates: Vec<RuleFinding>) {
    let existing: std::collections::BTreeSet<_> =
        output.0.iter().map(|item| item.finding.clone()).collect();
    output.extend(
        candidates
            .into_iter()
            .filter(|item| !existing.contains(item)),
    );
}
