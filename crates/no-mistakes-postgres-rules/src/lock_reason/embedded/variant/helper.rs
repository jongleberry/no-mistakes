use super::{origins, VariantContext};
use crate::lock_reason::{
    findings::{matches_sql_helper, FileOutcome, SiteIdentity},
    Policy,
};
use no_mistakes_postgres_engine::lock_inventory::{helper_site, places, Positions};
use no_mistakes_postgres_engine::SqlStatementFileFacts;
use origins::merge_local_ts_reason;

pub(super) fn check_embedded_helpers(
    options: &Policy,
    check: &VariantContext<'_>,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    out: &mut FileOutcome,
) {
    let helpers: Vec<_> = statement
        .function_calls
        .iter()
        .enumerate()
        .filter(|(_, function)| matches_sql_helper(options, function))
        .collect();
    let alike: Vec<_> = helpers
        .iter()
        .map(|&(index, _)| {
            let (line, column, imported) = helper_site(statement, index);
            let (path, origin_line, offset, _) = positions.origin(line, column);
            let offset = offset.or_else(|| check.variant_offset(positions, line, column));
            let at_call = imported.is_some() || path.is_some() || check.helper_application;
            let report_line = if at_call {
                check.call_line
            } else {
                origin_line
            };
            ((report_line, offset), positions.numbers_places())
        })
        .collect();
    for ((index, function), place) in helpers.into_iter().zip(places(&alike)) {
        let (sql_line, sql_column, imported) = helper_site(statement, index);
        let (path, origin_line, offset, fragment_column) = positions.origin(sql_line, sql_column);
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
        let in_inserted = positions.inserted_row(sql_line, sql_column) != 0;
        let identity = identity.placed(place, in_inserted, (sql_line, sql_column));
        let base = check
            .sql_comments
            .status_for_sql_line(sql_line, sql_column)
            .merge(check.call_status);
        let base = check.merge_append_reasons(base, (sql_line, sql_column));
        let status = merge_local_ts_reason(
            base,
            origins::local_site(
                positions,
                sql_line,
                sql_column,
                imported.is_some() || check.helper_application,
            ),
            check,
        );
        let isolation = function.isolation_at(
            &statement.lock_isolation,
            sql_line,
            sql_column,
            check.isolation,
        );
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
