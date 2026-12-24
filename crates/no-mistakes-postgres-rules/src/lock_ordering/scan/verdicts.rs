use super::super::catalog_check::{
    locks_interpolated_relation, locks_single_row, orders_by_catalog_key,
};
use super::super::directive::{contains_for_update, has_safe_variant_directive};
use super::CompiledOptions;
use crate::lock_reason::SourceWaiver;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, SchemaCatalog, SqlBranchJudgment,
    SqlStatementFileFacts, SqlVerdictStatus,
};
use no_mistakes_postgres_sql::LockingSelectMetadata;
use std::borrow::Cow;
pub fn evaluate_versions<'a>(
    waiver: &SourceWaiver,
    embedded: &EmbeddedSqlFileFacts,
    call_index: usize,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    checks: &[&str],
    prepared: impl Fn(usize) -> Option<&'a SqlStatementFileFacts>,
) -> (bool, Vec<Vec<SqlBranchJudgment>>) {
    let original = &embedded.calls[call_index];
    let safe = |waived, sql: &str| has_safe_variant_directive(waived, sql, &opts.safe_directive);
    let exempt = safe(
        waiver.whole(),
        original.sql_text.as_deref().unwrap_or_default(),
    );
    let versions = original
        .statement_calls()
        .enumerate()
        .map(|(index, version)| {
            let sql = version.sql_text.as_deref().unwrap_or_default();
            let safe = safe(waiver.version(index), sql);
            let metadata =
                if version.kind == EmbeddedSqlKind::Dynamic || safe || !contains_for_update(sql) {
                    Err("metadata-not-required")
                } else {
                    metadata(&version, prepared(index))
                };
            let unresolved_lock = metadata.is_ok()
                && prepared(index)
                    .and_then(|statement| statement.variant_locations.as_ref())
                    .is_some_and(|locations| locations.unresolved_lock);
            checks
                .iter()
                .map(|check| judge(check, safe, &version, catalog, &metadata))
                .map(|judgment| {
                    if unresolved_lock && judgment.status == SqlVerdictStatus::ProvenClear {
                        SqlBranchJudgment::abstain("unresolved-locking-select")
                    } else {
                        judgment
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    (exempt, versions)
}
#[cfg(test)]
mod tests;

fn metadata<'a>(
    call: &'a EmbeddedSqlCall,
    prepared: Option<&'a SqlStatementFileFacts>,
) -> Result<Cow<'a, [LockingSelectMetadata]>, &'static str> {
    if call.sql_text.is_none() {
        return Err("unresolved-sql-fragment");
    }
    if let Some(statement) = prepared {
        if statement.parse_failed {
            return Err("invalid-sql");
        }
        if let Some(locations) = &statement.variant_locations {
            return Ok(Cow::Borrowed(&locations.locking));
        }
    }
    Err("missing-prepared-sql-facts")
}

fn judge(
    check: &str,
    safe: bool,
    call: &EmbeddedSqlCall,
    catalog: Option<&SchemaCatalog>,
    metadata: &Result<Cow<'_, [LockingSelectMetadata]>, &'static str>,
) -> SqlBranchJudgment {
    let sql = call.sql_text.as_deref().unwrap_or_default();
    if safe {
        return SqlBranchJudgment::clear();
    }
    if call.kind == EmbeddedSqlKind::Dynamic {
        return SqlBranchJudgment::abstain("opaque-sql-tail");
    }
    if !contains_for_update(sql) {
        return if call.sql_text.is_some() {
            SqlBranchJudgment::clear()
        } else {
            SqlBranchJudgment::abstain("unresolved-sql-fragment")
        };
    }
    let locks = match metadata {
        Ok(locks) => locks,
        Err(reason) => return SqlBranchJudgment::abstain(reason),
    };
    if locks.is_empty() {
        return SqlBranchJudgment::abstain("unresolved-locking-select");
    }
    let mut unknown = false;
    for lock in locks.iter().filter(|lock| {
        lock.has_multi_row_predicate
            && !lock.skips_locked_rows
            && !catalog.is_some_and(|catalog| locks_single_row(lock, catalog))
    }) {
        let known = catalog.is_some_and(|catalog| {
            lock.tables.as_deref().is_some_and(|tables| {
                !tables.is_empty() && tables.iter().all(|table| catalog.relation(table).is_some())
            })
        });
        if catalog.is_some_and(|catalog| !catalog.is_migration_only()) && !known {
            unknown = true;
            continue;
        }
        if check == "row-lock-order" {
            if !lock.has_order_by {
                return SqlBranchJudgment::violation(false);
            }
            continue;
        }
        let Some(catalog) = catalog else {
            return SqlBranchJudgment::abstain("missing-relation-catalog");
        };
        if locks_interpolated_relation(lock) {
            unknown = true;
        } else if !orders_by_catalog_key(lock, catalog) {
            return SqlBranchJudgment::violation(false);
        }
    }
    if unknown {
        SqlBranchJudgment::abstain("unknown-locked-relation")
    } else if locks
        .iter()
        .any(|lock| unproven_in_write(check, lock, catalog))
    {
        SqlBranchJudgment::abstain("unresolved-locking-select")
    } else {
        SqlBranchJudgment::clear()
    }
}

/// A lock in a write without `IN` or `= ANY` can still take many rows, as in
/// `WHERE id IN (SELECT id FROM jobs WHERE stale FOR UPDATE)`.
fn unproven_in_write(
    check: &str,
    lock: &LockingSelectMetadata,
    catalog: Option<&SchemaCatalog>,
) -> bool {
    let ordered = lock.has_order_by
        && (check == "row-lock-order"
            || catalog.is_some_and(|catalog| orders_by_catalog_key(lock, catalog)));
    lock.in_write
        && !lock.has_multi_row_predicate
        && !lock.skips_locked_rows
        && !ordered
        && !catalog.is_some_and(|catalog| locks_single_row(lock, catalog))
}
