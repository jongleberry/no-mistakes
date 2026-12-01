use super::{rows, statements::CatalogInvalidations, Output, Site};
use crate::codebase::{
    check_facts::SqlFactContext,
    postgres::{
        leading_query_annotation,
        statements::lock_writes::{is_advisory_lock_name, LockWriteFacts, StatementLockCheck},
        CatalogCoverage, EmbeddedSqlCall, SchemaCatalog, SqlStatementFileFacts,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use super::super::{ANNOTATION_LOCK, GUARD_EXISTS, PRIOR_VALUE, REDUNDANT_SUBQUERY};

const GUARD_MESSAGE: &str = "a write guard locks rows while evaluating its predicate; remove the explicit row lock or document why the guard must hold the row";

pub(super) fn emit(
    out: &mut Output<'_>,
    site: &Site<'_>,
    access: &LockWriteFacts,
    catalog: Option<(&SchemaCatalog, &CatalogInvalidations<'_>)>,
    unresolved: &BTreeSet<u32>,
) {
    for check in &access.statement_checks {
        let (id, relation, message) = match check {
            StatementLockCheck::RedundantSubquery {
                relation,
                non_null_column,
                from_guard,
            } => {
                let proven = non_null_column.as_ref().is_none_or(|column| {
                    CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved)
                        .is_some_and(|catalog| {
                            catalog.coverage() == CatalogCoverage::Complete
                                && catalog.column_is_not_null(relation, column)
                        })
                });
                let red_mode = out.mode(REDUNDANT_SUBQUERY);
                let guard_wins = *from_guard
                    && out.mode(GUARD_EXISTS) == super::super::policy::Mode::Fail
                    && red_mode != super::super::policy::Mode::Fail;
                if proven && red_mode != super::super::policy::Mode::Ignore && !guard_wins {
                    (
                        REDUNDANT_SUBQUERY,
                        Some(relation.as_str()),
                        "the key subquery locks rows that the same write already locks; move its filter onto the outer write or remove the explicit row lock when concurrent updates and row-level security cannot change matched rows",
                    )
                } else if *from_guard {
                    (GUARD_EXISTS, None, GUARD_MESSAGE)
                } else {
                    continue;
                }
            }
            StatementLockCheck::PriorValue {
                relation,
                column,
                only,
                requires_non_null,
                unqualified_outputs,
            } => {
                let Some(catalog) =
                    CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved)
                else {
                    continue;
                };
                let quoted = format!("\"{}\"", column.replace('"', "\"\""));
                if catalog.coverage() != CatalogCoverage::Complete
                    || !rows::upsert_lock_scope(*only, Some(catalog), relation)
                    || !catalog.columns_pin_one_row(relation, std::slice::from_ref(&quoted))
                    || !proves_returning(catalog, relation, unqualified_outputs)
                    || (*requires_non_null && !catalog.column_is_not_null(relation, column))
                {
                    continue;
                }
                (PRIOR_VALUE, Some(relation.as_str()), "the pre-lock only supplies prior values to RETURNING; on PostgreSQL 18 or newer use RETURNING old.column when the write takes the required lock and the join key stays stable")
            }
            StatementLockCheck::Guard => (GUARD_EXISTS, None, GUARD_MESSAGE),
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
                || (bytes[start].is_ascii_uppercase()
                    && (bytes[start - 1].is_ascii_lowercase()
                        || bytes.get(start + 1).is_some_and(u8::is_ascii_lowercase)));
            let ends_word = bytes
                .get(start + 4)
                .is_none_or(|next| !next.is_ascii_lowercase());
            begins_word && ends_word
        })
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
