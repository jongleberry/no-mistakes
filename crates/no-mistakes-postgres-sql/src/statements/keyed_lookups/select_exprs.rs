mod expressions;
pub(super) mod identity;

use super::conditions::cannot_match;
use super::function_clauses::{is_eager, visit_ordinary_aggregates};
use super::grouping;
use super::join::register_table_with_joins;
use super::nested::walk_nested_with_context;
use super::query::outputs::global_aggregate_output;
use super::query::{per_row_output, select_produces_no_rows};
use super::scope::{ScopeSnapshot, ScopeStack};
use super::subquery::inspect_expr;
use super::windows::WindowPlan;
use super::{inspect_exprs, select_item_expr, LookupHistory};
use crate::fx::FxHashSet;
use crate::statement_facts::SqlDuplicateKeyedLookupFact;
pub(super) use expressions::WindowRowGuards;
use expressions::{expressions, uses_pre_having_inputs, Inspection};
pub(super) use identity::target_identity;
use sqlparser::ast::{Expr, Function, Select, SelectItem, WindowSpec};
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};

#[derive(Default)]
pub(super) struct SelectTargets<'a> {
    projection: &'a [SelectItem],
    grouping: Option<&'a grouping::GroupReuse>,
    before_grouping: Option<&'a ScopeSnapshot>,
    keys: OnceCell<RefCell<FxHashSet<Expr>>>,
    windows: Option<&'a WindowPlan>,
    empty_input: bool,
    row_guards: Option<WindowRowGuards<'a>>,
}

impl SelectTargets<'_> {
    pub(super) fn skips_transition_inputs(&self, function: &Function) -> bool {
        self.empty_input && function.over.is_none() && is_eager(function)
    }

    pub(super) fn function_input_scope<'scope>(
        &'scope self,
        function: &Function,
        outer: &'scope ScopeSnapshot,
    ) -> &'scope ScopeSnapshot {
        self.before_grouping
            .filter(|_| function.over.is_none() && is_eager(function))
            .unwrap_or(outer)
    }

    pub(super) fn filter_grouped<'expr>(&self, expr: &'expr Expr) -> Cow<'expr, Expr> {
        self.grouping
            .map_or(Cow::Borrowed(expr), |grouping| grouping.filter(expr))
    }

    pub(super) fn skips_window_call(&self, expr: &Expr) -> bool {
        self.windows.is_some_and(|windows| windows.skips_call(expr))
    }

    pub(super) fn take_inline_frame(&self, spec: &WindowSpec) -> Option<bool> {
        self.windows
            .map_or(Some(true), |windows| windows.take_inline_frame(spec, false))
    }

    pub(super) fn reuses(&self, expr: &Expr) -> bool {
        !self
            .keys
            .get_or_init(|| {
                RefCell::new(
                    self.projection
                        .iter()
                        .filter_map(select_item_expr)
                        .map(target_identity)
                        .collect(),
                )
            })
            .borrow_mut()
            .insert(target_identity(expr))
    }
}

pub(super) fn walk_select(
    select: &Select,
    order_by: &[&Expr],
    discard_projection: bool,
    scopes: &mut ScopeStack,
    out: &mut Vec<SqlDuplicateKeyedLookupFact>,
) -> LookupHistory {
    if select_produces_no_rows(select) && order_by.iter().all(|expr| per_row_output(expr)) {
        return LookupHistory::new();
    }
    scopes.push_frame();
    let mut seen = scopes.outer_guards();
    for table in &select.from {
        register_table_with_joins(table, scopes, &mut seen, out);
    }
    let rejects_rows = select.selection.as_ref().is_some_and(cannot_match);
    if discard_projection {
        inspect_exprs(
            select.selection.iter().filter(|_| !rejects_rows),
            scopes,
            &mut seen,
            out,
        );
        scopes.pop_frame();
        return seen;
    }
    let before_grouping = scopes.snapshot();
    let after_grouping = grouping::can_omit_keys(&select.group_by).then(|| {
        scopes.refresh_bindings(0..scopes.binding_count());
        scopes.snapshot()
    });
    let group_by = grouping::GroupingTargets::new(select);
    let reuse = grouping::GroupReuse::new(&group_by);
    let windows = WindowPlan::new(select, order_by);
    let before_filter = seen.guard_only();
    let mut after_filter = before_filter.guard_only();
    if let Some(selection) = &select.selection {
        after_filter.restrict(selection, &before_grouping, true);
    }
    let empty_input = !after_filter.is_reachable() || rejects_rows;
    let global_output = empty_input && global_aggregate_output(select, order_by);
    let mut grouped_guards = if global_output {
        before_filter.guard_only()
    } else {
        after_filter.guard_only()
    };
    reuse.preserve_guards(
        &mut grouped_guards,
        &before_grouping,
        after_grouping.as_ref().unwrap_or(&before_grouping),
    );
    let mut after_having = grouped_guards.guard_only();
    let rejects_groups = select.having.as_ref().is_some_and(cannot_match);
    if let Some(having) = &select.having {
        after_having.restrict(
            &reuse.filter(having),
            after_grouping.as_ref().unwrap_or(&before_grouping),
            true,
        );
    }
    let window_guards = WindowRowGuards::new(&grouped_guards, &after_having);
    let targets = SelectTargets {
        projection: &select.projection,
        grouping: Some(&reuse),
        before_grouping: after_grouping.as_ref().map(|_| &before_grouping),
        windows: Some(&windows),
        empty_input,
        row_guards: Some(window_guards),
        ..SelectTargets::default()
    };
    for (expr, inspection) in expressions(select, order_by, &targets, &group_by.all, &windows) {
        if empty_input && inspection.needs_input_rows(global_output)
            || rejects_rows && matches!(inspection, Inspection::Selection)
        {
            continue;
        }
        let outer = after_grouping
            .as_ref()
            .filter(|_| !inspection.before_grouping())
            .unwrap_or(&before_grouping);
        let post_having_projection = inspection.after_having() && select.having.is_some();
        let includes_aggregate = post_having_projection && uses_pre_having_inputs(&expr);
        let guards = if !inspection.has_row_filter() {
            &before_filter
        } else if inspection.before_grouping() {
            &after_filter
        } else if post_having_projection && !includes_aggregate {
            &after_having
        } else {
            &grouped_guards
        };
        let mut inspect = |expr: &Expr| {
            seen.with_guards(guards, |seen| {
                inspect_expr(expr, outer, &targets, seen, out);
            });
            walk_nested_with_context(
                expr,
                scopes,
                out,
                guards.guard_only(),
                empty_input,
                Some(&windows),
                Some(window_guards),
            );
        };
        if rejects_groups && inspection.after_having() {
            visit_ordinary_aggregates(&expr, &mut inspect);
        } else {
            inspect(&expr);
        }
    }
    scopes.pop_frame();
    seen
}
