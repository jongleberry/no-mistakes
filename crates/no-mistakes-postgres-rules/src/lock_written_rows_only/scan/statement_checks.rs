use super::{rows, statements::CatalogInvalidations, Output, Site};
use crate::lock_written_rows_only::annotation::{
    single_query_lock_callers, statement_claims_stale_lock, CallerSite, ANNOTATION_CLAIMS_LOCK,
    ANNOTATION_CLAIMS_LOCK_MESSAGE,
};
use no_mistakes_postgres_engine::{
    statements::lock_writes::{LockWriteFacts, StatementLockCheck},
    EmbeddedSqlCall, SchemaCatalog, SqlStatementFileFacts,
};
use std::collections::{BTreeMap, BTreeSet};

use super::super::{Mode, GUARD_EXISTS, PRIOR_VALUE, REDUNDANT_SUBQUERY};

const GUARD_MESSAGE: &str = "a write predicate or source takes an explicit row lock. Check whether it protects row selection or lock order against concurrent writes. Keep and document necessary locks";

pub(super) fn emit(
    out: &mut dyn Output,
    site: &Site<'_>,
    access: &LockWriteFacts,
    catalog: Option<(&SchemaCatalog, &CatalogInvalidations<'_>)>,
    unresolved: &BTreeSet<u32>,
    documented: &super::DocumentedRowLocks,
    documented_key: (usize, usize),
) {
    for check in &access.statement_checks {
        let (id, relation, message) = match check {
            StatementLockCheck::RedundantSubquery {
                relation,
                column,
                only,
                requires_non_null,
            } => {
                let current =
                    CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved);
                let proven = current.is_some_and(|catalog| {
                    proves_key(catalog, relation, column, *only, *requires_non_null)
                });
                if proven && prefer_rewrite(out, REDUNDANT_SUBQUERY) {
                    (
                        REDUNDANT_SUBQUERY,
                        Some(relation.as_str()),
                        "the key subquery locks rows that the same write already locks; move its filter onto the outer write or remove the explicit row lock when concurrent updates and row-level security cannot change matched rows",
                    )
                } else {
                    (GUARD_EXISTS, None, GUARD_MESSAGE)
                }
            }
            StatementLockCheck::PriorValue {
                relation,
                column,
                only,
                requires_non_null,
                unqualified_outputs,
            } => {
                let catalog =
                    CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved);
                let proven = catalog.is_some_and(|catalog| {
                    proves_key(catalog, relation, column, *only, *requires_non_null)
                        && proves_returning(catalog, relation, unqualified_outputs)
                });
                if proven && prefer_rewrite(out, PRIOR_VALUE) {
                    (PRIOR_VALUE, Some(relation.as_str()), "the pre-lock only supplies prior values to RETURNING; on PostgreSQL 18 or newer use RETURNING old.column when the write takes the required lock and preserves row selection and returned columns")
                } else {
                    (GUARD_EXISTS, None, GUARD_MESSAGE)
                }
            }
            StatementLockCheck::Guard => (GUARD_EXISTS, None, GUARD_MESSAGE),
        };
        // Keep the allow-entry identity independent of diagnostic detail.
        let targets = if id == GUARD_EXISTS {
            access
                .locks
                .iter()
                .filter_map(|row| row.relation.as_deref())
                .collect::<BTreeSet<_>>()
        } else {
            BTreeSet::new()
        };
        if id != GUARD_EXISTS || !documented.contains(&documented_key) {
            if targets.is_empty() {
                out.emit(site, id, relation, None, message);
            } else {
                let names = targets.into_iter().collect::<Vec<_>>().join(", ");
                out.emit(
                    site,
                    id,
                    relation,
                    None,
                    &format!("{message}. Locked relations in this statement: {names}."),
                );
            }
        }
    }
}

fn prefer_rewrite(out: &dyn Output, check: &str) -> bool {
    let mode = out.mode(check);
    mode == Mode::Fail || (mode == Mode::Advise && out.mode(GUARD_EXISTS) != Mode::Fail)
}

fn proves_key(
    catalog: &SchemaCatalog,
    relation: &str,
    column: &str,
    only: bool,
    requires_non_null: bool,
) -> bool {
    let quoted = format!("\"{}\"", column.replace('"', "\"\""));
    super::has_schema_proofs(catalog)
        && row_security_disabled(catalog, relation)
        && rows::upsert_lock_scope(only, Some(catalog), relation)
        && catalog.columns_pin_one_row_for_lock(relation, std::slice::from_ref(&quoted), only)
        && (!requires_non_null || catalog.column_is_not_null(relation, column))
}

fn row_security_disabled(catalog: &SchemaCatalog, relation: &str) -> bool {
    catalog
        .relation_row_security(relation)
        .is_some_and(|security| !security.enabled)
}

fn proves_returning(catalog: &SchemaCatalog, relation: &str, outputs: &[String]) -> bool {
    outputs.is_empty()
        || catalog.bounded_relation(relation).is_some_and(|table| {
            !table.columns.is_empty()
                && outputs.iter().all(|output| {
                    !matches!(
                        output.as_str(),
                        "ctid" | "tableoid" | "xmin" | "xmax" | "cmin" | "cmax"
                    ) && table.columns.iter().all(|column| &column.name != output)
                })
        })
}

pub(super) fn annotations(
    out: &mut dyn Output,
    site: &Site<'_>,
    versions: &[&SqlStatementFileFacts],
    callers: Option<&BTreeSet<u32>>,
) {
    let Some(callers) = callers else {
        return;
    };
    let owner_claim = callers.contains(&site.call.execution_range.0);
    for version in versions {
        if statement_claims_stale_lock(site.call, version, owner_claim) {
            out.emit(
                site,
                ANNOTATION_CLAIMS_LOCK,
                None,
                None,
                ANNOTATION_CLAIMS_LOCK_MESSAGE,
            );
        }
    }
}

pub(super) fn named_callers<'a>(
    sites: impl Iterator<Item = CallerSite<'a>>,
    embedded: &[EmbeddedSqlCall],
    grouped: &BTreeMap<usize, Vec<&SqlStatementFileFacts>>,
) -> BTreeSet<u32> {
    let calls = embedded.iter().enumerate().map(|(index, call)| {
        let has_lock = grouped.get(&index).is_some_and(|versions| {
            !versions.is_empty()
                && versions
                    .iter()
                    .all(|version| version.lock_writes.has_executed_lock)
        });
        (call.execution_range.0, has_lock)
    });
    single_query_lock_callers(sites, calls)
}
