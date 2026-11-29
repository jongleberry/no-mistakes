use super::{merge_local_ts_reason, VariantContext};
use crate::codebase::postgres::{statements::SqlFactSite, SqlStatementFileFacts};
use crate::codebase::rules::postgres_lock_inventory::embedded::Positions;
use crate::codebase::rules::postgres_lock_reason::{
    findings::{matches_sql_helper, push_reason_finding},
    options::CompiledOptions,
};
use crate::codebase::rules::RuleFinding;

pub(super) fn check_embedded_helpers(
    options: &CompiledOptions,
    check: &VariantContext<'_>,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    findings: &mut Vec<RuleFinding>,
) {
    for (index, function) in statement.function_calls.iter().enumerate() {
        if !matches_sql_helper(options, function) {
            continue;
        }
        let origin = statement
            .variant_locations
            .as_ref()
            .and_then(|locations| locations.position(SqlFactSite::Function(index)));
        let (sql_line, sql_col) = origin.map_or(
            (
                function.line.saturating_sub(statement.origin_line) + 1,
                function.column,
            ),
            |site| (site.sql_line, site.sql_column),
        );
        let imported = origin.is_some_and(|site| site.source_path.is_some());
        let report_line = if imported {
            check.call_line
        } else {
            function.line
        };
        let base = check
            .sql_comments
            .status_for_sql_line(sql_line, sql_col)
            .merge(check.call_status);
        let status = merge_local_ts_reason(
            base,
            !imported,
            report_line,
            positions.mapped_offset(sql_line, sql_col),
            check,
        );
        push_reason_finding(check.rel, report_line, "helper", status, findings);
    }
}
