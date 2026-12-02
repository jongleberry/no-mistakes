use super::{rows, statements::CatalogInvalidations, Output, Site};
use crate::codebase::{
    postgres::{
        statements::lock_writes::{LockWriteFacts, StatementLockCheck},
        CatalogCoverage, SchemaCatalog,
    },
};
use std::collections::BTreeSet;

use super::super::{policy::Mode, GUARD_EXISTS, PRIOR_VALUE, REDUNDANT_SUBQUERY};

const GUARD_MESSAGE: &str = "a write predicate or source takes an explicit row lock; document why the write needs that lock, or remove it if the write is safe without it";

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
        out.emit(site, id, relation, None, message);
    }
}

fn prefer_rewrite(out: &Output<'_>, check: &str) -> bool {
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
    catalog.coverage() == CatalogCoverage::Complete
        && row_security_disabled(catalog, relation)
        && rows::upsert_lock_scope(only, Some(catalog), relation)
        && catalog.columns_pin_one_row(relation, std::slice::from_ref(&quoted))
        && (!requires_non_null || catalog.column_is_not_null(relation, column))
}

fn row_security_disabled(catalog: &SchemaCatalog, relation: &str) -> bool {
    catalog.relation(relation).is_some_and(|table| {
        table.row_security.as_ref().is_some_and(|security| !security.enabled)
    })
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
