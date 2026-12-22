use super::super::catalog_check::{
    locks_interpolated_relation, locks_single_row, orders_by_catalog_key,
};
use super::super::directive::{contains_for_update, has_safe_variant_directive};
use super::CompiledOptions;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, SchemaCatalog, SqlBranchJudgment,
    SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::LockingSelectMetadata;
use std::borrow::Cow;
pub fn evaluate_versions<'a>(
    source: &str,
    embedded: &EmbeddedSqlFileFacts,
    call_index: usize,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    checks: &[&str],
    prepared: impl Fn(usize) -> Option<&'a SqlStatementFileFacts>,
) -> (bool, Vec<Vec<SqlBranchJudgment>>) {
    let original = &embedded.calls[call_index];
    let safe = |sql: &str| {
        has_safe_variant_directive(
            source,
            embedded.call_spans[call_index].0,
            &embedded.source_comment_spans,
            sql,
            &opts.safe_directive,
        )
    };
    let exempt = safe(original.sql_text.as_deref().unwrap_or_default());
    let versions = original
        .statement_calls()
        .enumerate()
        .map(|(index, version)| {
            let sql = version.sql_text.as_deref().unwrap_or_default();
            let safe = safe(sql);
            let metadata =
                if version.kind == EmbeddedSqlKind::Dynamic || safe || !contains_for_update(sql) {
                    Err("metadata-not-required")
                } else {
                    metadata(&version, prepared(index))
                };
            checks
                .iter()
                .map(|check| judge(check, safe, &version, catalog, &metadata))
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
    if locks.iter().any(locks_interpolated_relation) {
        return SqlBranchJudgment::abstain("open-interpolated-relation");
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
        if !orders_by_catalog_key(lock, catalog) {
            return SqlBranchJudgment::violation(false);
        }
    }
    if unknown {
        SqlBranchJudgment::abstain("unknown-locked-relation")
    } else {
        SqlBranchJudgment::clear()
    }
}
