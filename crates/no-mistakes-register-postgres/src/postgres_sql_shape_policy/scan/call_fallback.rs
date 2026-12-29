use super::{fragments::relocate, CompiledOptions};
use no_mistakes_core::codebase::postgres::prepared::PreparedSqlFragment;
use no_mistakes_core::codebase::postgres::statements::SqlFactSite;
use no_mistakes_core::codebase::rules::LocatedRuleFinding;

pub(super) fn findings(
    rel: &str,
    fragment: &PreparedSqlFragment,
    opts: &CompiledOptions,
    source: Option<&str>,
) -> Vec<LocatedRuleFinding> {
    let statements = &fragment.statements;
    let shapes = super::super::BannedShapes {
        not_in_subquery: opts.shapes.not_in_subquery,
        count_for_existence: opts.shapes.count_for_existence,
        banned_function_call: opts.shapes.banned_function_call,
        ..Default::default()
    };
    let suppressed = fragment.suppressed_executor_line(source, super::RULE_ID);
    let line_at = |line: usize| fragment.line.saturating_sub(1) as usize + line;
    let locate = |(site, mut finding): (_, no_mistakes_rule_kernel::finding::RuleFinding)| {
        let source_offset = fragment.fragment_source_position(source, site);
        let inserted_row = relocate(&mut finding, fragment, source, source_offset, suppressed);
        LocatedRuleFinding {
            finding,
            source_offset,
            inserted_row,
        }
    };
    let mut output: Vec<_> = super::super::functions::located_findings(
        rel,
        statements,
        &shapes,
        &opts.banned_functions,
        line_at,
    )
    .into_iter()
    .map(|(index, finding)| locate((SqlFactSite::Function(index), finding)))
    .collect();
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
    output
}
