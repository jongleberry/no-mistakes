use super::CompiledOptions;
use crate::codebase::postgres::prepared::PreparedSqlFragment;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::rules::LocatedRuleFinding;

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
    let locate = |(site, mut finding): (_, no_mistakes_rule_kernel::finding::RuleFinding)| {
        let source_offset = fragment.fragment_source_position(source, site);
        if let Some((source, offset)) = source.zip(source_offset).filter(|_| suppressed.is_none()) {
            let line = crate::codebase::ts_source::byte_offset_to_line(source, offset) as usize;
            let prefix = format!("{}:{}:", finding.file, finding.line);
            finding.message = format!(
                "{}:{line}:{}",
                finding.file,
                &finding.message[prefix.len()..]
            );
            finding.line = line;
        }
        LocatedRuleFinding {
            finding,
            source_offset,
        }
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
