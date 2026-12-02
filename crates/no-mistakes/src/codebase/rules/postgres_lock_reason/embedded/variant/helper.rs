use super::{merge_local_ts_reason, VariantContext};
use crate::codebase::postgres::{statements::SqlFactSite, SqlStatementFileFacts};
use no_mistakes_postgres_engine::lock_inventory::Positions;
use crate::codebase::rules::postgres_lock_reason::{
    findings::{matches_sql_helper, FileOutcome, SiteIdentity},
    options::CompiledOptions,
};

pub(super) fn check_embedded_helpers(
    options: &CompiledOptions,
    check: &VariantContext<'_>,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    out: &mut FileOutcome,
) {
    for (index, function) in statement.function_calls.iter().enumerate() {
        if !matches_sql_helper(options, function) {
            continue;
        }
        let origin = statement
            .variant_locations
            .as_ref()
            .and_then(|locations| locations.position(SqlFactSite::Function(index)));
        let (sql_line, sql_column) = origin.map_or(
            (
                function.line.saturating_sub(statement.origin_line) + 1,
                function.column,
            ),
            |position| (position.sql_line, position.sql_column),
        );
        let imported = origin.filter(|position| position.source_path.is_some());
        let (path, origin_line, offset, fragment_column) = positions.origin(sql_line, sql_column);
        let is_local = imported.is_none() && path.is_none() && !check.helper_application;
        let (report_line, identity) = if let Some(origin) = imported {
            let (column, mapped_offset) = if path == origin.source_path {
                (
                    fragment_column,
                    offset
                        .filter(|offset| *offset != 0)
                        .or_else(|| check.variant_offset(positions, sql_line, sql_column)),
                )
            } else {
                (sql_column, None)
            };
            (
                check.call_line,
                SiteIdentity::mapped(
                    origin.source_path.clone(),
                    origin.source_line,
                    column,
                    origin
                        .source_offset
                        .filter(|offset| *offset != 0)
                        .or(mapped_offset),
                    0,
                ),
            )
        } else {
            let identity_column = if path.is_some() {
                fragment_column
            } else {
                sql_column
            };
            let report_line = if path.is_some() || check.helper_application {
                check.call_line
            } else {
                origin_line
            };
            (
                report_line,
                SiteIdentity::mapped(
                    path,
                    origin_line,
                    identity_column,
                    offset.or_else(|| check.variant_offset(positions, sql_line, sql_column)),
                    check.call_start,
                ),
            )
        };
        let base = check
            .sql_comments
            .status_for_sql_line(sql_line, sql_column)
            .merge(check.call_status);
        let status = merge_local_ts_reason(
            base,
            is_local,
            report_line,
            positions.mapped_offset(sql_line, sql_column),
            check,
        );
        let isolation =
            function.isolation_at(&statement.lock_isolation, sql_line, sql_column, check.isolation);
        out.push_reason(
            check.rel,
            (report_line, identity),
            "helper",
            status,
            check.marker,
            isolation,
        );
    }
}
