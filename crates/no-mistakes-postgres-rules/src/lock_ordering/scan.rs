use super::catalog_check::{
    catalog_order, locks_interpolated_relation, locks_single_row, orders_by_catalog_key,
    CatalogOrder,
};
use super::directive::{contains_for_update, has_safe_directive, has_safe_variant_directive};
use super::{CompiledOptions, RULE_ID};
use no_mistakes_postgres_engine::{EmbeddedSqlKind, SchemaCatalog, SqlStatementFileFacts};
use no_mistakes_postgres_sql::LockingSelectMetadata;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::borrow::Cow;

pub const UNPARSEABLE_TARGET: &str = "unparseable";
pub(super) const LOCK_ORDERING_TARGET: &str = "lock-ordering";
pub(super) const UNANALYZABLE_TARGET: &str = "unanalyzable";
mod messages;
mod verdicts;
mod versions;
use messages::{
    canonical_order_message, lock_ordering_message, unanalyzable_message, unparseable_message,
};
pub use verdicts::evaluate_versions;
pub use versions::prepared_findings;

pub fn findings_for_prepared_call(
    file: &str,
    source: &str,
    call: &no_mistakes_postgres_engine::EmbeddedSqlCall,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    prepared: Option<&SqlStatementFileFacts>,
    source_comments: Option<(u32, &[(u32, u32)])>,
) -> Vec<RuleFinding> {
    let sql = call.sql_text.as_deref().unwrap_or_default();
    let safe = if let Some((start, spans)) = source_comments {
        has_safe_variant_directive(source, start, spans, sql, &opts.safe_directive)
    } else {
        has_safe_directive(source, call.line, sql, &opts.safe_directive)
    };
    let Some(sql) = call.sql_text.as_deref() else {
        // Opaque executor text could take a FOR UPDATE lock. A recovered prefix
        // without a lock clause is treated as non-locking to keep reads quiet.
        if opts.fail_unanalyzable && call.kind == EmbeddedSqlKind::Dynamic && !safe {
            return vec![finding(
                file,
                call.line,
                unanalyzable_message(file, call.line, &opts.safe_directive),
                UNANALYZABLE_TARGET,
            )];
        }
        return Vec::new();
    };
    if !contains_for_update(sql) {
        return Vec::new();
    }
    if safe {
        return Vec::new();
    }
    let metadata: std::result::Result<Cow<'_, [LockingSelectMetadata]>, ()> = match prepared {
        Some(statement) if statement.parse_failed => Err(()),
        Some(statement) => statement
            .variant_locations
            .as_ref()
            .map(|locations| Cow::Borrowed(locations.locking.as_slice()))
            .ok_or(()),
        None => no_mistakes_postgres_sql::extract_locking_select_metadata_with_placeholders(
            sql,
            &call.recovered_placeholder_positions,
        )
        .map(Cow::Owned)
        .map_err(|_| ()),
    };
    match metadata {
        Err(_) => vec![finding(
            file,
            call.line,
            unparseable_message(file, call.line, &opts.safe_directive),
            UNPARSEABLE_TARGET,
        )],
        Ok(locks) => lock_findings(file, call, opts, catalog, &locks),
    }
}

fn lock_findings(
    file: &str,
    call: &no_mistakes_postgres_engine::EmbeddedSqlCall,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    locks: &[LockingSelectMetadata],
) -> Vec<RuleFinding> {
    let directive = &opts.safe_directive;
    if locks.iter().any(locks_interpolated_relation) {
        if opts.fail_unanalyzable {
            return vec![finding(
                file,
                call.line,
                unanalyzable_message(file, call.line, directive),
                UNANALYZABLE_TARGET,
            )];
        }
        return Vec::new();
    }
    // A catalog unique key pinned by equality bounds the lock to one row, so an
    // `IN` / `= ANY` on another column is only a filter.
    let multi_row = |lock: &&LockingSelectMetadata| {
        lock.has_multi_row_predicate
            && !lock.skips_locked_rows
            && !catalog.is_some_and(|catalog| locks_single_row(lock, catalog))
    };
    let multi_row_locks: Vec<_> = locks.iter().filter(multi_row).collect();
    if multi_row_locks.iter().any(|lock| !lock.has_order_by) {
        return vec![finding(
            file,
            call.line,
            lock_ordering_message(file, call.line, directive),
            LOCK_ORDERING_TARGET,
        )];
    }
    let Some(catalog) = catalog.filter(|catalog| !catalog.is_migration_only()) else {
        return Vec::new();
    };
    let unordered: Vec<_> = locks
        .iter()
        .filter(multi_row)
        .filter(|lock| !orders_by_catalog_key(lock, catalog))
        .collect();
    match catalog_order(&unordered, catalog) {
        CatalogOrder::Abstain => Vec::new(),
        CatalogOrder::Canonical => vec![finding(
            file,
            call.line,
            canonical_order_message(file, call.line, directive),
            LOCK_ORDERING_TARGET,
        )],
    }
}

fn finding(file: &str, line: u32, message: String, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: line as usize,
        message,
        import: None,
        target: Some(target.to_string()),
    }
}
