use super::{rows, statements::CatalogInvalidations, Output, Site};
use crate::codebase::{
    postgres::{
        statements::lock_writes::{LockWriteFacts, StatementLockCheck},
        CatalogCoverage, SchemaCatalog,
    },
};
use std::collections::BTreeSet;

use super::super::{GUARD_EXISTS, PRIOR_VALUE, REDUNDANT_SUBQUERY};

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
                let current =
                    CatalogInvalidations::for_lock(catalog, site.call, Some(relation), unresolved);
                let proven = (catalog.is_none() || current.is_some())
                    && !current.is_some_and(|catalog| row_security_enabled(catalog, relation))
                    && non_null_column.as_ref().is_none_or(|column| {
                        current.is_some_and(|catalog| {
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
                    || row_security_enabled(catalog, relation)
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

fn row_security_enabled(catalog: &SchemaCatalog, relation: &str) -> bool {
    catalog.relation(relation).is_some_and(|table| {
        table.row_security.as_ref().is_some_and(|security| security.enabled)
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
