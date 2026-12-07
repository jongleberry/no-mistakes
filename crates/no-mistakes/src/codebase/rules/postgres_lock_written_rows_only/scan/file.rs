use super::*;

pub(super) fn scan_file(
    root: &Path,
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    triggers: &triggers::Triggers<'_>,
    catalog: Option<&SchemaCatalog>,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let mut output = Output::new(options, facts);
    let embedded = facts.prepared().embedded_sql(path, &options.embedded)?;
    let statements = facts
        .prepared()
        .postgres_statements(path, Some(&options.embedded))?;
    let file = relative_slash_path(root, path);
    let source = super::super::super::read_language_source(sources, path).unwrap_or_default();
    options.checked_files.insert(file.clone());
    let enabled = |check: &str| options.mode(check) != Mode::Ignore;
    if !CHECKS.iter().any(|check| enabled(check)) {
        return Ok(output.into_findings());
    }
    let check_written = enabled(CHECKS[0]);
    let check_outside = enabled(CHECKS[3]);
    let check_annotation = enabled(super::super::ANNOTATION_CLAIMS_LOCK);
    let grouped = statements::group(statements);
    let callers = check_annotation
        .then(|| statement_checks::named_callers(facts, path, &embedded.calls, &grouped));
    let unresolved = statements::unresolved_transactions(&embedded.calls, &grouped);
    let catalog_invalidations = catalog.map(|_| {
        statements::CatalogInvalidations::collect(
            &embedded.calls,
            &grouped,
            &embedded.transaction_callbacks,
        )
    });
    sequences::scan(
        &mut output,
        (&file, &source),
        &embedded.calls,
        &grouped,
        &unresolved,
        &options.embedded,
        catalog.zip(catalog_invalidations.as_ref()),
    );
    let exemptions = ddl::exemptions(&embedded.calls, &grouped, &unresolved, catalog);
    let trigger_disabled = settings::trigger_disabled_transactions(&embedded.calls, &grouped);
    let (writes, trigger_relations) =
        writes::collect(embedded, &grouped, &trigger_disabled, triggers);
    for (index, call) in embedded.calls.iter().enumerate() {
        let site = Site {
            file: &file,
            source: &source,
            call,
        };
        let versions = grouped.get(&index);
        let recovery_gap = call.is_unanalyzable()
            || versions.is_some_and(|versions| {
                versions.iter().any(|version| {
                    version.parse_failed && !version.lock_writes.ddl_recovery_complete
                })
            });
        let Some(versions) = versions.filter(|_| !recovery_gap) else {
            if !call.helper_definition {
                output.unresolved_sql_recovery(&site, recovery_gap);
            }
            continue;
        };
        if call.helper_definition {
            statement_checks::annotations(&mut output, &site, versions, callers.as_ref());
            continue;
        }
        for version in versions {
            let access = &version.lock_writes;
            statement_checks::emit(
                &mut output,
                &site,
                access,
                catalog.zip(catalog_invalidations.as_ref()),
                &unresolved,
            );
            statement_checks::annotations(&mut output, &site, &[*version], callers.as_ref());
            for (lock, relation) in access.table_locks.iter().enumerate() {
                if exemptions.contains(&(index, lock)) {
                    continue;
                }
                output.emit(
                    &site,
                    CHECKS[1],
                    relation.as_deref(),
                    None,
                    "LOCK TABLE widens contention; lock only the row being written",
                );
            }
            for keys in &access.advisory_keys {
                if let Some(key) = rows::constant_key(keys, call) {
                    output.emit(&site, CHECKS[2], None, Some(&key), "constant advisory key serializes unrelated writes; use a key derived from the written row");
                }
            }
            if rows::enabled_for(call, check_written, check_outside) {
                scan_locks(
                    &mut output,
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
    Ok(output.into_findings())
}

fn scan_locks(
    output: &mut Output<'_>,
    site: &Site<'_>,
    access: &crate::codebase::postgres::statements::lock_writes::LockWriteFacts,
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
            output.emit(site, CHECKS[3], lock.relation.as_deref(), None, "row lock in autocommit is released immediately; move the lock and write into the same transaction");
        }
    }
}
