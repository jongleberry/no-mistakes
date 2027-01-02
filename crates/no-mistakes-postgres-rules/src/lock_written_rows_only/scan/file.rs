use super::{
    ddl, rows, sequences, settings, statement_checks, statements, triggers, writes, BTreeMap,
    BTreeSet, Mode, Output, SchemaCatalog, Site, CHECKS,
};
use no_mistakes_postgres_engine::{
    EmbeddedSqlFileFacts, EmbeddedSqlOptions, SqlStatementFileFacts,
};
pub fn evaluate<'a>(
    output: &mut dyn Output,
    (file, source): (&str, &str),
    embedded: &EmbeddedSqlFileFacts,
    statements: &[SqlStatementFileFacts],
    sites: impl Iterator<Item = super::super::annotation::CallerSite<'a>>,
    options: &EmbeddedSqlOptions,
    context: super::ScanContext<'_>,
) {
    let super::ScanContext {
        triggers,
        catalog,
        documented,
    } = context;
    let enabled = |check: &str| output.mode(check) != Mode::Ignore;
    if !CHECKS.iter().any(|check| enabled(check)) {
        return;
    }
    let check_written = enabled(CHECKS[0]);
    let check_outside = enabled(CHECKS[3]);
    let check_annotation = enabled(super::super::ANNOTATION_CLAIMS_LOCK);
    let grouped = statements::group(statements);
    let callers =
        check_annotation.then(|| statement_checks::named_callers(sites, &embedded.calls, &grouped));
    let unresolved = statements::unresolved_transactions(&embedded.calls, &grouped);
    let catalog_invalidations = catalog.map(|_| {
        statements::CatalogInvalidations::collect(
            &embedded.calls,
            &grouped,
            &embedded.transaction_callbacks,
        )
    });
    sequences::scan(
        output,
        (file, source),
        &embedded.calls,
        &grouped,
        &unresolved,
        options,
        catalog.zip(catalog_invalidations.as_ref()),
    );
    let exemptions = ddl::exemptions(&embedded.calls, &grouped, &unresolved, catalog);
    let trigger_disabled = settings::trigger_disabled_transactions(&embedded.calls, &grouped);
    let (writes, trigger_relations) =
        writes::collect(embedded, &grouped, &trigger_disabled, triggers);
    for (index, call) in embedded.calls.iter().enumerate() {
        let site = Site { file, source, call };
        let versions = grouped.get(&index);
        let recovery_gap = call.is_unanalyzable()
            || versions.is_some_and(|versions| {
                versions.iter().any(|version| {
                    version.parse_failed && !version.lock_writes.ddl_recovery_complete
                })
            });
        let Some(versions) = versions.filter(|_| !recovery_gap) else {
            if !call.helper_definition {
                let span = embedded
                    .call_spans
                    .get(index)
                    .copied()
                    .unwrap_or(call.execution_range);
                output.unresolved_sql_recovery(&site, span, recovery_gap);
            }
            continue;
        };
        if call.helper_definition {
            statement_checks::annotations(output, &site, versions, callers.as_ref());
            continue;
        }
        for (variant_index, version) in versions.iter().enumerate() {
            let access = &version.lock_writes;
            statement_checks::emit(
                output,
                &site,
                access,
                catalog.zip(catalog_invalidations.as_ref()),
                &unresolved,
                documented,
                (index, variant_index),
            );
            statement_checks::annotations(output, &site, &[*version], callers.as_ref());
            for (lock, relation) in access.table_locks.iter().enumerate() {
                if exemptions.contains(&(index, lock)) {
                    continue;
                }
                let target = lock_target(relation.as_deref());
                output.emit(
                    &site,
                    CHECKS[1],
                    relation.as_deref(),
                    None,
                    &format!("LOCK TABLE widens contention{target}. Check whether DDL requires this lock or a specific lock order before narrowing it to the rows being written"),
                );
            }
            for keys in &access.advisory_keys {
                if let Some(key) = rows::constant_key(keys, call) {
                    output.emit(&site, CHECKS[2], None, Some(&key), "constant advisory key serializes unrelated writes; use a key derived from the written row");
                }
            }
            if rows::enabled_for(call, check_written, check_outside) {
                scan_locks(
                    output,
                    &site,
                    access,
                    &writes,
                    (triggers, &trigger_relations),
                    catalog.zip(catalog_invalidations.as_ref()),
                    &unresolved,
                );
            }
        }
    }
}
fn scan_locks(
    output: &mut dyn Output,
    site: &Site<'_>,
    access: &no_mistakes_postgres_engine::statements::lock_writes::LockWriteFacts,
    writes: &writes::Writes<'_>,
    (triggers, trigger_relations): (&triggers::Triggers<'_>, &BTreeMap<u32, BTreeSet<String>>),
    catalog: Option<(&SchemaCatalog, &statements::CatalogInvalidations<'_>)>,
    unresolved: &BTreeSet<u32>,
) {
    let call = site.call;
    for (lock_index, lock) in access.locks.iter().enumerate() {
        let self_contained = access.self_contained_locks.get(&lock_index);
        let lock_catalog = statements::CatalogInvalidations::for_lock(
            catalog,
            call,
            lock.relation.as_deref(),
            unresolved,
        );
        if !call.executor_transaction_known {
            rows::check_membership(
                output,
                site,
                lock,
                rows::same_statement(call, lock, access, lock_index, lock_catalog),
                writes,
                unresolved,
            );
        } else if let Some(id) = call.transaction_id {
            if rows::same_statement(call, lock, access, lock_index, None) {
                continue;
            }
            let written_by_trigger = lock.relation.as_deref().is_some_and(|relation| {
                trigger_relations
                    .get(&id)
                    .is_some_and(|relations| relations.contains(triggers.canonical(relation)))
            });
            rows::check_transaction(
                output,
                site,
                lock,
                writes,
                id,
                unresolved.contains(&id),
                (written_by_trigger, lock_catalog),
            );
        } else if self_contained.is_none() {
            let target = lock_target(lock.relation.as_deref());
            output.emit(site, CHECKS[3], lock.relation.as_deref(), None, &format!("the configured executor indicates autocommit, which releases the row lock{target} at statement end. Keep the lock and write in one transaction. If an option supplies the transaction, configure executorOptions"));
        }
    }
}

fn lock_target(relation: Option<&str>) -> String {
    relation.map_or_else(String::new, |name| format!(" on `{name}`"))
}
