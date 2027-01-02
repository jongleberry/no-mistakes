use super::{writes, BTreeSet, EmbeddedSqlCall, Output, SchemaCatalog, Site, CHECKS};
use no_mistakes_postgres_engine::statements::lock_writes::{
    CteWriteLink, LockWriteFacts, RowAccess,
};
mod keys;
pub(super) use keys::{compare_keys, constant_key, proven_key, stable_prelock_key};
use keys::{compare_proven_values, key_column, transaction_key};
pub(super) fn enabled_for(call: &EmbeddedSqlCall, written: bool, outside: bool) -> bool {
    if call.caller_transaction_id.is_some() {
        written
    } else if call.executor_transaction_known {
        if call.transaction_id.is_some() {
            written
        } else {
            outside
        }
    } else {
        written || outside
    }
}
pub(super) const UNCERTAIN_UPSERT_SCOPE: &str = "cannot prove the upsert covers the physical table scope of this lock; provide a complete catalog with descendant evidence or use FROM ONLY when the lock should target just this table";

pub(super) fn upsert_lock_scope(
    only: bool,
    catalog: Option<&SchemaCatalog>,
    relation: &str,
) -> bool {
    only || catalog.is_some_and(|catalog| {
        super::has_schema_proofs(catalog) && catalog.has_descendants(relation) == Some(false)
    })
}

pub(super) fn check_transaction(
    output: &mut dyn Output,
    site: &Site<'_>,
    lock: &RowAccess,
    writes: &writes::Writes<'_>,
    id: u32,
    unresolved: bool,
    (written_by_trigger, catalog): (bool, Option<&SchemaCatalog>),
) {
    if unresolved {
        output.unresolved(site, "transaction SQL is unresolved; make every write statically visible before comparing the lock with its write set");
    } else if let Some(relation) = &lock.relation {
        if written_by_trigger {
            return;
        }
        let issue = match writes.matches_upsert(id, relation, lock, site.call) {
            Some(true) if upsert_lock_scope(lock.only, catalog, relation) => return,
            Some(true) => Some(UNCERTAIN_UPSERT_SCOPE),
            Some(false) => None,
            None => Some("cannot prove the lock and upsert use the same immutable row key"),
        };
        let (candidates, ambiguous) = writes.for_relation(id, relation);
        check(output, site, lock, candidates, relation, ambiguous, issue);
    } else {
        output.unresolved(
            site,
            "locked relation is unresolved; lock a single explicit base relation",
        );
    }
}

pub(super) fn check_membership(
    output: &mut dyn Output,
    site: &Site<'_>,
    lock: &RowAccess,
    same_statement: bool,
    writes: &writes::Writes<'_>,
    unresolved: &BTreeSet<u32>,
) {
    let call = site.call;
    if same_statement {
        return;
    }
    match call.caller_transaction_id {
        Some(id) if !unresolved.contains(&id) && caller_write(call, lock, writes, id) => {}
        Some(_) => output.unresolved(site, "transaction is owned by the caller and a matching local write could not be proven"),
        None => output.unresolved(site, "transaction membership is unresolved; acquire the lock through a configured transaction factory"),
    }
}

pub(super) fn same_statement(
    call: &EmbeddedSqlCall,
    lock: &RowAccess,
    access: &LockWriteFacts,
    lock_index: usize,
    catalog: Option<&SchemaCatalog>,
) -> bool {
    access
        .linked_cte_locks
        .get(&lock_index)
        .is_some_and(|link| match link {
            CteWriteLink::Complete => true,
            CteWriteLink::RequiresNonNull(column) => catalog.is_some_and(|catalog| {
                super::has_schema_proofs(catalog)
                    && lock
                        .relation
                        .as_deref()
                        .is_some_and(|relation| catalog.column_is_not_null(relation, column))
            }),
        })
        || access
            .self_contained_locks
            .get(&lock_index)
            .is_some_and(|range| {
                access.writes[range.clone()].iter().any(|write| {
                    write.relation == lock.relation
                        && (!write.has_predicate
                            || compare_keys(lock, call, write, call) == Some(true))
                })
            })
}

fn caller_write(
    call: &EmbeddedSqlCall,
    lock: &RowAccess,
    writes: &writes::Writes<'_>,
    id: u32,
) -> bool {
    let Some(relation) = &lock.relation else {
        return false;
    };
    let (candidates, ambiguous) = writes.for_relation(id, relation);
    call.execution_awaited
        && !ambiguous
        && candidates.iter().any(|(write, candidate)| {
            candidate.execution_scope == call.execution_scope
                && candidate.execution_range.0 > call.execution_range.1
                && (!write.has_predicate
                    || compare_keys(lock, call, write, candidate) == Some(true))
        })
}

fn check(
    output: &mut dyn Output,
    site: &Site<'_>,
    lock: &RowAccess,
    candidates: &[(&RowAccess, &EmbeddedSqlCall)],
    relation: &str,
    mut unknown: bool,
    upsert_issue: Option<&str>,
) {
    for (write, call) in candidates {
        let Some(write_column) = key_column(write) else {
            if !write.has_predicate {
                return;
            }
            unknown = true;
            continue;
        };
        let Some(lock_column) = key_column(lock) else {
            unknown |= lock.has_predicate;
            continue;
        };
        if write_column != lock_column {
            unknown |= write.key.is_none() || lock.key.is_none();
            continue;
        }
        match transaction_key(write, call)
            .zip(transaction_key(lock, site.call))
            .and_then(|(write, lock)| compare_proven_values(&write, &lock))
        {
            Some(true) => return,
            Some(false) => {}
            None => unknown = true,
        }
    }
    if candidates.is_empty() && output.write_set(site, relation) {
        return;
    }
    if let Some(reason) = upsert_issue {
        output.unresolved(site, reason);
    } else if unknown {
        output.unresolved(site, "row key identity is unresolved; use the same immutable binding and equality column for the lock and write");
    } else {
        output.emit(site, CHECKS[0], Some(relation), lock.key.as_ref().map(|(_, key)| key.as_str()), &format!("locked row in {relation} is not written by this transaction. Check for a concurrent writer or required lock order before narrowing the lock. Rely on foreign key KEY SHARE only for referential integrity"));
    }
}
