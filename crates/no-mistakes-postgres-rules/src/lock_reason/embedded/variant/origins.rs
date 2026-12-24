use super::{EmbeddedCtx, EmbeddedSqlCall, SqlStatementFileFacts};
use super::{Positions, ReasonStatus, VariantContext};
use crate::lock_reason::findings::{is_lock_category, matches_sql_helper, statement_has_lock_work};
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_engine::statements::SqlFactSite;
use no_mistakes_postgres_engine::EmbeddedSqlVariant;
use no_mistakes_postgres_sql::statement_facts::SqlFactPosition;

impl VariantContext<'_> {
    pub(super) fn variant_offset(
        &self,
        positions: &Positions<'_>,
        line: usize,
        column: usize,
    ) -> Option<usize> {
        self.variant?
            .sql_source_offsets
            .get(positions.byte_offset(line, column)?)
            .filter(|offset| *offset != 0)
            .map(|offset| offset as usize)
    }

    /// A reason above the call that appends the lock's text, which can be
    /// written elsewhere, such as in a constant.
    pub(super) fn merge_append_reasons(
        &self,
        status: ReasonStatus,
        at: (usize, usize),
    ) -> ReasonStatus {
        let Some(comments) = self.ts_index.filter(|_| !self.helper_application) else {
            return status;
        };
        append_arguments(self.variant, self.syntax, at)
            .into_iter()
            .fold(status, |status, offset| {
                status.merge(comments.status_at(offset))
            })
    }
}

/// The arguments of the `.append(..)` calls of this file that put the text at
/// `position` into the statement.
fn append_arguments(
    variant: Option<&EmbeddedSqlVariant>,
    syntax: Option<&LockReasonSyntax>,
    position: (usize, usize),
) -> Vec<u32> {
    let (Some(variant), Some(syntax)) = (variant, syntax) else {
        return Vec::new();
    };
    // Other calls are recorded by their start, or belong to another file.
    let ends = variant.invocations.at(&variant.sql_text, position);
    ends.into_iter()
        .filter_map(|end| syntax.appends.get(&end))
        .filter(|(start, _)| variant.append_sites.contains(start))
        .map(|&(_, argument)| argument)
        .collect()
}

pub(super) fn merge_local_ts_reason(
    status: ReasonStatus,
    site: Option<(usize, Option<u32>)>,
    check: &VariantContext<'_>,
) -> ReasonStatus {
    if let Some((source_line, source_offset)) = site {
        if let Some(comments) = check.ts_index {
            if let Some(offset) = source_offset {
                return status.merge(comments.status_for_ts_offset(source_line, offset));
            }
            if source_line != check.call_line {
                return status.merge(comments.status_for_ts_line(source_line));
            }
        }
    }
    status
}

pub(super) fn merge_site_reasons(
    status: ReasonStatus,
    positions: &Positions<'_>,
    sites: [(usize, usize); 2],
    check: &VariantContext<'_>,
) -> ReasonStatus {
    let status = check.merge_append_reasons(status, sites[1]);
    sites.into_iter().fold(status, |status, (line, column)| {
        let site = local_site(positions, line, column, check.helper_application);
        merge_local_ts_reason(status, site, check)
    })
}

pub(in super::super) fn prepare<'c>(
    ctx: &mut EmbeddedCtx<'_, '_>,
    call: &'c EmbeddedSqlCall,
    versions: &[SqlStatementFileFacts],
) -> Vec<Option<Positions<'c>>> {
    let syntax = ctx.ts_comments.syntax;
    let locks = &mut ctx.ts_comments.locks;
    let execution = call.execution_range.0;
    let prepared: Vec<_> = versions
        .iter()
        .enumerate()
        .map(|(index, statement)| {
            if statement.parse_failed
                || call
                    .variants
                    .get(index)
                    .is_some_and(|v| v.variants_truncated)
                || !statement_has_lock_work(ctx.options, statement)
            {
                return None;
            }
            let positions = Positions::new(call, index);
            if call.lock_helper.is_none() {
                let mut register = |line, column, imported| {
                    if let Some((_, Some(offset))) = local_site(&positions, line, column, imported)
                    {
                        locks.origins.push((execution, offset));
                    }
                    let variant = call.variants.get(index);
                    let appended = append_arguments(variant, syntax, (line, column));
                    let appended = appended.into_iter().map(|offset| (execution, offset));
                    locks.origins.extend(appended);
                };
                for lock in &statement.lock_inventory {
                    if is_lock_category(&lock.category) {
                        register(
                            lock.statement_start_line,
                            lock.statement_start_column,
                            false,
                        );
                        register(lock.line, lock.column, false);
                    }
                }
                for (i, function) in statement.function_calls.iter().enumerate() {
                    if matches_sql_helper(ctx.options, function) {
                        let (line, column, imported) = helper_site(statement, i);
                        register(line, column, imported.is_some());
                    }
                }
            }
            Some(positions)
        })
        .collect();
    if prepared.iter().any(Option::is_some) {
        locks.calls.push(execution);
        if let Some(offset) = call.local_lock_helper_offset {
            locks.origins.push((execution, offset));
        }
    }
    prepared
}

pub(super) fn helper_site(
    statement: &SqlStatementFileFacts,
    index: usize,
) -> (usize, usize, Option<&SqlFactPosition>) {
    let function = &statement.function_calls[index];
    let origin = statement
        .variant_locations
        .as_ref()
        .and_then(|locations| locations.position(SqlFactSite::Function(index)));
    let (line, column) = origin.map_or(
        (
            function.line.saturating_sub(statement.origin_line) + 1,
            function.column,
        ),
        |position| (position.sql_line, position.sql_column),
    );
    (
        line,
        column,
        origin.filter(|position| position.source_path.is_some()),
    )
}

pub(super) fn local_site(
    positions: &Positions<'_>,
    line: usize,
    column: usize,
    excluded: bool,
) -> Option<(usize, Option<u32>)> {
    let (path, source_line, _) = positions.source(line, column);
    (!excluded && path.is_none()).then(|| (source_line, positions.mapped_offset(line, column)))
}
