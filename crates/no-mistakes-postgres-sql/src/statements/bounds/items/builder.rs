use super::super::super::value::PlaceholderPositions;
use super::super::using::Using;
use super::super::{pins, Scope};
use crate::statements::{SqlBoundItem, SqlBoundItemKind};
use sqlparser::ast::{Expr, JoinOperator, TableWithJoins};
use std::ops::Range;
enum Condition<'a> {
    On(Range<usize>, Vec<usize>, &'a Expr),
    Hide(Range<usize>, String, bool),
}
/// Gathers FROM items and the join conditions that restrict them, then resolves the pins.
pub(in crate::statements::bounds) struct Builder<'a> {
    scope: &'a Scope,
    positions: PlaceholderPositions<'a>,
    items: Vec<SqlBoundItem>,
    conditions: Vec<Condition<'a>>,
    usings: Vec<Using<'a>>,
    /// The next FROM item is the relation an `UPDATE` or `DELETE` changes.
    target_next: bool,
    limit_columns: super::super::limit_columns::RelationContext<'a>,
}
impl<'a> Builder<'a> {
    pub(in crate::statements::bounds) fn new(
        scope: &'a Scope,
        positions: PlaceholderPositions<'a>,
    ) -> Self {
        Self {
            scope,
            positions,
            items: Vec::new(),
            conditions: Vec::new(),
            usings: Vec::new(),
            target_next: false,
            limit_columns: super::super::limit_columns::RelationContext::new(&scope.limit_columns),
        }
    }
    /// Add the tables of an `UPDATE` or `DELETE`, whose first relation is the one it changes:
    /// a DML target is a physical relation even when a CTE shares its name.
    pub(in crate::statements::bounds) fn target_tables(&mut self, tables: &'a [TableWithJoins]) {
        self.target_next = true;
        self.tables(tables);
    }

    pub(in crate::statements::bounds) fn tables(&mut self, tables: &'a [TableWithJoins]) {
        for table in tables {
            let chain = self.items.len();
            let mut keys = Vec::new();
            if let Some(key) = self.factor(&table.relation) {
                keys.push(key);
            }
            for join in &table.joins {
                let right = self.items.len();
                let (extend_left, extend_right) =
                    super::super::limit_columns::null_extended_sides(&join.join_operator);
                if extend_left {
                    self.limit_columns.null_extend_keys(&keys);
                }
                let added = self.factor(&join.relation);
                if extend_right {
                    if let Some(key) = &added {
                        self.limit_columns
                            .null_extend_keys(std::slice::from_ref(key));
                    }
                }
                if let Some(key) = added {
                    keys.push(key);
                }
                let end = self.items.len();
                // ON restricts only the non-preserved side of an outer join.
                let restricted = match &join.join_operator {
                    JoinOperator::Join(_) | JoinOperator::Inner(_) => chain..end,
                    JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => right..end,
                    JoinOperator::Right(_) | JoinOperator::RightOuter(_) => chain..right,
                    _ => continue,
                };
                if let Some(on) = crate::statements::select::join_expr(&join.join_operator) {
                    self.conditions
                        .push(Condition::On(chain..end, restricted.collect(), on));
                } else if chain + 1 == right && right + 1 == end {
                    self.usings.extend(Using::of(
                        &join.join_operator,
                        restricted.collect(),
                        chain,
                        right,
                    ));
                }
            }
        }
    }

    pub(in crate::statements::bounds) fn finish(
        mut self,
        selection: Option<&Expr>,
    ) -> Vec<SqlBoundItem> {
        if self.conditions.is_empty() && self.usings.is_empty() && selection.is_none() {
            return self.items;
        }
        // Subqueries in these conditions can read these items.
        let scope = &self.scope.with_scalar_scope(&self.items);
        let mut resolver = pins::Resolver::new(&self.items, self.scope.names(), self.positions)
            .with_outer(!self.scope.scalar_scope.names.is_empty());
        let all: Vec<usize> = (0..self.items.len()).collect();
        let (mut found, mut conjuncts, mut nonnull, mut strict_nonnull) = Default::default();
        for step in &self.conditions {
            let (restricted, condition) = match step {
                Condition::On(range, items, expr) => {
                    resolver.visible = range.clone();
                    (items, *expr)
                }
                Condition::Hide(items, alias, _) => {
                    resolver.hide(items.clone(), alias);
                    continue;
                }
            };
            pins::extract(
                condition,
                &resolver,
                restricted,
                scope,
                self.positions,
                &mut found,
            );
            pins::collect_evidence(
                condition,
                &resolver,
                restricted,
                &mut conjuncts,
                &mut nonnull,
                &mut strict_nonnull,
            );
        }
        resolver.visible = 0..self.items.len();
        for using in &self.usings {
            using.pins(&resolver, self.positions, &mut found);
        }
        if let Some(selection) = selection {
            qualified::collect(selection, &mut self.items, &self.conditions);
            pins::extract(
                selection,
                &resolver,
                &all,
                scope,
                self.positions,
                &mut found,
            );
            pins::collect_evidence(
                selection,
                &resolver,
                &all,
                &mut conjuncts,
                &mut nonnull,
                &mut strict_nonnull,
            );
        }
        for (item, pin) in found {
            if !matches!(
                &self.items[item].kind,
                SqlBoundItemKind::Table(_) | SqlBoundItemKind::Query(_)
            ) {
                continue;
            }
            if !self.items[item].pins.contains(&pin) {
                self.items[item].pins.push(pin);
            }
        }
        for (item, conjunct) in conjuncts {
            if !self.items[item].predicate_conjuncts.contains(&conjunct) {
                self.items[item].predicate_conjuncts.push(conjunct);
            }
        }
        for (item, column) in nonnull {
            if !self.items[item].nonnull_columns.contains(&column) {
                self.items[item].nonnull_columns.push(column);
            }
        }
        for (item, column) in strict_nonnull {
            if !self.items[item].strict_nonnull_columns.contains(&column) {
                self.items[item].strict_nonnull_columns.push(column);
            }
        }
        if let Some(selection) = selection {
            super::alternatives::collect(
                selection,
                &resolver,
                scope,
                self.positions,
                &mut self.items,
            );
        }
        super::equijoin::imply(&mut self.items);
        super::derived_pins::push(&mut self.items);
        self.items
    }
}

mod factors;
mod joined;
mod qualified;
