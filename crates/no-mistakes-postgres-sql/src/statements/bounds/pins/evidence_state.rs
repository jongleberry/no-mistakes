use super::super::super::value::PlaceholderPositions;
use super::{bare_candidates, evidence, Resolver};
use crate::statements::{SqlBarePinCandidate, SqlBoundItem};
use sqlparser::ast::Expr;

#[derive(Default)]
pub(in super::super) struct Evidence {
    conjuncts: Vec<(usize, Expr)>,
    nonnull: Vec<(usize, String)>,
    strict_nonnull: Vec<(usize, String)>,
    bare_candidates: Vec<(usize, SqlBarePinCandidate)>,
}

impl Evidence {
    pub(in super::super) fn collect(
        &mut self,
        expr: &Expr,
        resolver: &Resolver,
        restricted: &[usize],
        positions: PlaceholderPositions<'_>,
    ) {
        evidence::collect(
            expr,
            resolver,
            restricted,
            &mut self.conjuncts,
            &mut self.nonnull,
            &mut self.strict_nonnull,
        );
        bare_candidates::collect(
            expr,
            resolver,
            restricted,
            positions,
            &mut self.bare_candidates,
        );
    }

    pub(in super::super) fn apply(self, items: &mut [SqlBoundItem]) {
        for (item, conjunct) in self.conjuncts {
            if !items[item].predicate_conjuncts.contains(&conjunct) {
                items[item].predicate_conjuncts.push(conjunct);
            }
        }
        for (item, column) in self.nonnull {
            if !items[item].nonnull_columns.contains(&column) {
                items[item].nonnull_columns.push(column);
            }
        }
        for (item, column) in self.strict_nonnull {
            if !items[item].strict_nonnull_columns.contains(&column) {
                items[item].strict_nonnull_columns.push(column);
            }
        }
        for (item, candidate) in self.bare_candidates {
            if !items[item].bare_pin_candidates.contains(&candidate) {
                items[item].bare_pin_candidates.push(candidate);
            }
        }
    }
}
