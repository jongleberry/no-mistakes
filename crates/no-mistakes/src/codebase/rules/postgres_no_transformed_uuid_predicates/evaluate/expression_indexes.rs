use super::{ColumnOwner, Columns};
use crate::codebase::postgres::statements::SqlTransformedColumnUseFact;
use no_mistakes_postgres_sql::erased_visit_mut::VisitMutErased;
use sqlparser::ast::{Expr, InTarget, VisitorMut};
use std::ops::ControlFlow;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "expression_index_casts_tests.rs"]
mod cast_tests;
#[path = "expression_index_casts.rs"]
mod casts;

#[path = "expression_index_nesting.rs"]
mod expression_index_nesting;

#[path = "expression_index_tokens.rs"]
mod expression_index_tokens;
use expression_index_tokens::{catalog_tokens, tokens};

pub(super) type IndexCache = dashmap::DashMap<
    (usize, String),
    (std::sync::Arc<Expr>, IndexEvidence),
    rustc_hash::FxBuildHasher,
>;

impl<'a> Columns<'a> {
    pub(super) fn expression_index(
        &self,
        use_: &SqlTransformedColumnUseFact,
        owner: ColumnOwner<'_>,
    ) -> IndexEvidence {
        if !use_.index_operand || !use_.expression_single_relation {
            return IndexEvidence::Absent;
        }
        let table = owner.table;
        if owner.runtime {
            return match self.expression_owners_match(use_, table) {
                Ok(true) => IndexEvidence::UnknownRuntimeInventory,
                Ok(false) => IndexEvidence::Absent,
                Err(reason) => IndexEvidence::UnresolvedOwner(reason),
            };
        }
        let key = (
            std::sync::Arc::as_ptr(&use_.expression) as usize,
            table.to_string(),
        );
        self.expression_indexes
            .entry(key)
            .or_insert_with(|| {
                (
                    use_.expression.clone(),
                    self.compute_expression_index(use_, table),
                )
            })
            .value()
            .1
    }
    fn compute_expression_index(
        &self,
        use_: &SqlTransformedColumnUseFact,
        table: &str,
    ) -> IndexEvidence {
        if !self.references_match(use_, table) {
            return IndexEvidence::Absent;
        }
        let Some(table) = self.catalog.bounded_relation(table) else {
            return IndexEvidence::Absent;
        };
        let mut expression = (*use_.expression).clone();
        if expression.visit_mut_erased(&mut Unqualify).is_break() {
            return IndexEvidence::Absent;
        }
        expression_index_nesting::strip_redundant_nesting(&mut expression);
        let expression = expression.to_string();
        let expression_tokens = tokens(&expression);
        table
            .indexes
            .iter()
            .filter_map(|index| {
                if !(index.state_unobserved || (index.valid && index.ready && index.live))
                    || index.predicate.is_some()
                    || !index.access_method.eq_ignore_ascii_case("btree")
                {
                    return None;
                }
                let key = index.keys.first()?;
                if key.column.is_some() || !(index.state_unobserved || key.ordering_supported) {
                    return None;
                }
                let matches = crate::codebase::postgres::expression_matches(
                    &key.expression,
                    &expression,
                    false,
                ) || expression_tokens
                    .as_ref()
                    .is_some_and(|tokens| catalog_tokens(&key.expression).as_ref() == Some(tokens));
                matches.then_some(if !index.state_unobserved {
                    IndexEvidence::Usable
                } else if key.collation.is_some()
                    || !matches!(key.opclass.as_deref(), None | Some("pg_catalog.text_ops"))
                {
                    IndexEvidence::UnobservedWithComparisonOptions
                } else {
                    IndexEvidence::Unobserved
                })
            })
            .max()
            .unwrap_or(IndexEvidence::Absent)
    }

    pub(super) fn resolve_comparison<'source>(
        &'source self,
        use_: &'source SqlTransformedColumnUseFact,
        peer: &'source SqlTransformedColumnUseFact,
    ) -> Result<(&'source str, bool), &'static str> {
        if !self.check_transformed_joins {
            return Ok(("", false));
        }
        let owner = self.resolve_expression_owner(use_)?;
        let other_owner = self.resolve_expression_owner(peer)?;
        let mut access = IndexEvidence::Absent;
        for operand in [use_, peer]
            .into_iter()
            .filter(|operand| operand.index_operand)
        {
            access = access.max(self.anchor_index(operand));
            if access == IndexEvidence::Usable {
                return Ok((owner.table, false));
            }
        }
        let access = access.max(self.expression_index(use_, owner));
        if access == IndexEvidence::Usable {
            return Ok((owner.table, false));
        }
        access
            .max(self.expression_index(peer, other_owner))
            .rewrite_needed(owner.table)
    }
}

pub(in super::super) const UNOBSERVED_EXPRESSION_INDEX: &str = "unobserved-expression-index-state";
pub(in super::super) const UNOBSERVED_RUNTIME_INDEX_INVENTORY: &str =
    "unobserved-runtime-index-inventory";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IndexEvidence {
    Absent,
    // A matching expression may use a different collation or operator family.
    UnobservedWithComparisonOptions,
    UnknownRuntimeInventory,
    // A matching index definition is stronger evidence than a missing inventory.
    Unobserved,
    UnresolvedOwner(&'static str),
    Usable,
}

impl IndexEvidence {
    pub(super) fn rewrite_needed(self, table: &str) -> Result<(&str, bool), &'static str> {
        match self {
            Self::Absent => Ok((table, true)),
            Self::Unobserved | Self::UnobservedWithComparisonOptions => {
                Err(UNOBSERVED_EXPRESSION_INDEX)
            }
            Self::UnknownRuntimeInventory => Err(UNOBSERVED_RUNTIME_INDEX_INVENTORY),
            Self::Usable => Ok((table, false)),
            Self::UnresolvedOwner(reason) => Err(reason),
        }
    }
}

struct Unqualify;
impl VisitorMut for Unqualify {
    type Break = ();
    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        match expr {
            Expr::CompoundIdentifier(parts) => {
                *expr = Expr::Identifier(parts.last().expect("compound identifier").clone());
            }
            Expr::Subquery(_)
            | Expr::Exists { .. }
            | Expr::In {
                target: InTarget::Subquery(_),
                ..
            } => {
                return ControlFlow::Break(());
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "expression_index_fallback_tests.rs"]
mod expression_index_fallback_tests;
