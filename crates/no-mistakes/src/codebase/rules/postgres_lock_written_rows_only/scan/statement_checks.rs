use super::{rows, statements::CatalogInvalidations, Output, Site};
use crate::codebase::{
    check_facts::SqlFactContext,
    postgres::{
        leading_query_annotation,
        statements::lock_writes::{is_advisory_lock_name, LockWriteFacts, StatementLockCheck},
        CatalogCoverage, EmbeddedSqlCall, SchemaCatalog, SqlStatementFileFacts,
    },
    ts_source::{relative_slash_path, SourceStore},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use super::super::{
    CompiledOptions, ANNOTATION_LOCK, GUARD_EXISTS, PRIOR_VALUE, REDUNDANT_SUBQUERY, TRIGGER_LOCK,
};

pub(super) fn emit(
    out: &mut Output<'_>,
    site: &Site<'_>,
    access: &LockWriteFacts,
    catalog: Option<(&SchemaCatalog, &CatalogInvalidations<'_>)>,
    unresolved: &BTreeSet<u32>,
) {
    for check in &access.statement_checks {
        let (id, relation, message) = match check {
            StatementLockCheck::RedundantSubquery { relation, non_null_column }
                if non_null_column.as_ref().is_none_or(|column| {
                    CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved)
                        .is_some_and(|catalog| {
                            catalog.coverage() == CatalogCoverage::Complete
                                && catalog.column_is_not_null(relation, column)
                        })
                }) => (
                REDUNDANT_SUBQUERY,
                Some(relation.as_str()),
                "the key subquery locks rows that the same write already locks; remove the explicit row lock",
            ),
            StatementLockCheck::PriorValue { relation, column, only, requires_non_null, unqualified_outputs } => {
                let Some(catalog) = CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved) else {
                    continue;
                };
                if catalog.coverage() != CatalogCoverage::Complete
                    || !rows::upsert_lock_scope(*only, Some(catalog), relation)
                    || !catalog.columns_pin_one_row(relation, std::slice::from_ref(column))
                    || !proves_returning(catalog, relation, unqualified_outputs)
                    || (*requires_non_null && !catalog.column_is_not_null(relation, column))
                {
                    continue;
                }
                (PRIOR_VALUE, Some(relation.as_str()), "the pre-lock only supplies prior values to RETURNING; on PostgreSQL 18 or newer use RETURNING old.column when the write takes the required lock and the join key stays stable")
            }

            StatementLockCheck::Guard | StatementLockCheck::RedundantSubquery { .. } => (
                GUARD_EXISTS,
                None,
                "a write guard locks rows while evaluating its predicate; remove the explicit row lock or document why the guard must hold the row",
            ),
        };
        out.emit(site, id, relation, None, message);
    }
}

fn proves_returning(catalog: &SchemaCatalog, relation: &str, outputs: &[String]) -> bool {
    outputs.is_empty()
        || catalog.bounded_relation(relation).is_some_and(|table| {
            !table.columns.is_empty()
                && outputs.iter().any(|output| {
                    !matches!(
                        output.as_str(),
                        "ctid" | "tableoid" | "xmin" | "xmax" | "cmin" | "cmax"
                    ) && table.columns.iter().all(|column| &column.name != output)
                })
        })
}

pub(super) fn annotation(
    out: &mut Output<'_>,
    site: &Site<'_>,
    statement: &SqlStatementFileFacts,
    owner_claim: bool,
) {
    let access = &statement.lock_writes;
    if !access.locks.is_empty()
        || !access.table_locks.is_empty()
        || !access.advisory_keys.is_empty()
        || site.call.lock_helper.is_some()
        || statement.function_calls.iter().any(|call| {
            let name = call.name_parts.join(".");
            is_advisory_lock_name(name.strip_prefix("pg_catalog.").unwrap_or(&name))
        })
    {
        return;
    }
    let sql = statement
        .variant_locations
        .as_ref()
        .and_then(|locations| site.call.variants.get(locations.variant_index))
        .map(|variant| variant.sql_text.as_str())
        .or(site.call.sql_text.as_deref());
    let claims_lock = owner_claim
        || claims_lock_name(&site.call.callee)
        || sql
            .and_then(leading_query_annotation)
            .is_some_and(claims_lock_name);
    if claims_lock {
        out.emit(site, ANNOTATION_LOCK, None, None, "the query name claims a lock but the statement does not take one; rename the query or its annotation");
    }
}

fn claims_lock_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    name.to_ascii_lowercase()
        .match_indices("lock")
        .any(|(start, _)| {
            let begins_word = start == 0
                || !bytes[start - 1].is_ascii_alphabetic()
                || (bytes[start].is_ascii_uppercase() && bytes[start - 1].is_ascii_lowercase());
            let ends_word = bytes
                .get(start + 4)
                .is_none_or(|next| !next.is_ascii_lowercase());
            begins_word && ends_word
        })
}

pub(super) fn trigger_file(
    root: &Path,
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let mut out = Output::new(options, facts);
    let Some(schema) = facts.prepared().postgres_readable_schema(path)? else {
        return Ok(out.into_findings());
    };
    let file = relative_slash_path(root, path);
    options.checked_files.insert(file.clone());
    let source = sources.read_source_path(path)?;
    for &line in &schema.trigger_row_lock_lines {
        let call = EmbeddedSqlCall {
            line: line as u32,
            ..Default::default()
        };
        let site = Site {
            file: &file,
            source: &source,
            call: &call,
        };
        out.emit(&site, TRIGGER_LOCK, None, None, "a PL/pgSQL trigger function takes a row lock hidden from its callers; move coordination to a visible write path");
    }
    Ok(out.into_findings())
}

pub(super) fn named_callers(
    facts: &dyn SqlFactContext,
    path: &Path,
    embedded: &[EmbeddedSqlCall],
) -> BTreeSet<u32> {
    let Some(file) = facts.prepared().ts.get(path) else {
        return BTreeSet::new();
    };
    let callers: BTreeMap<_, _> = file
        .ts
        .call_sites
        .iter()
        .filter_map(|site| {
            let owner = site.caller.as_deref()?;
            let owner_offset = site.caller_offset?;
            claims_lock_name(owner).then_some((site.offset, owner_offset))
        })
        .collect();
    let mut counts = BTreeMap::new();
    let calls = embedded
        .iter()
        .filter_map(|call| {
            let offset = call.execution_range.0;
            let &owner = callers.get(&offset)?;
            *counts.entry(owner).or_insert(0usize) += 1;
            Some((offset, owner))
        })
        .collect::<Vec<_>>();
    calls
        .into_iter()
        .filter_map(|(offset, owner)| (counts[&owner] == 1).then_some(offset))
        .collect()
}
