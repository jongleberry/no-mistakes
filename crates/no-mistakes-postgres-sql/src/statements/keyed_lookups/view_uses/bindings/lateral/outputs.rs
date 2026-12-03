use super::{LateralDependencies, RowDependencies};
use crate::fx::{FxHashMap, FxHashSet};
use crate::statement_facts::SqlViewKeyDependencies;
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::WildcardOwners;
use sqlparser::ast::{Expr, Query, Select};

mod labels;
mod projection;

#[derive(Default)]
pub(super) struct OutputUses {
    projection: FxHashMap<*const Expr, String>,
    root_select: Option<*const Select>,
    pub(super) projection_depth: usize,
    inherited_limits: FxHashSet<*const Query>,
    pub(super) factor_queries: FxHashSet<*const Query>,
    direct_grouping: FxHashSet<*const Expr>,
    active_grouping: Option<(*const Expr, RowDependencies)>,
    active: Option<(*const Expr, String, RowDependencies)>,
    columns: FxHashMap<String, RowDependencies>,
    pub(super) wildcard_columns: Option<RowDependencies>,
    pub(super) labels: FxHashSet<*const Expr>,
    shared_outputs: FxHashSet<*const Expr>,
    aggregate_outputs: FxHashSet<*const Expr>,
    aggregate_names: Vec<(String, bool)>,
    grouping_outputs: FxHashSet<*const Expr>,
    conditional_shared_outputs: FxHashMap<*const Expr, SqlViewKeyDependencies>,
    conditional_grouping_outputs: FxHashMap<*const Expr, SqlViewKeyDependencies>,
    group_dependencies: RowDependencies,
    row_selecting_groups: FxHashSet<*const sqlparser::ast::Select>,
    sort_only: FxHashMap<*const Expr, bool>,
    active_sort: Option<SortDependencies>,
}

struct SortDependencies {
    expression: *const Expr,
    previous: RowDependencies,
    may_create_group: bool,
    affects_rows: bool,
}

impl OutputUses {
    pub(super) fn enter(&mut self, expression: &Expr, dependencies: &mut RowDependencies) {
        let pointer = std::ptr::from_ref(expression);
        if self.direct_grouping.remove(&pointer) {
            self.active_grouping = Some((pointer, std::mem::take(dependencies)));
        }
        if let Some(may_create_group) = self.sort_only.remove(&pointer) {
            self.active_sort = Some(SortDependencies {
                expression: pointer,
                previous: std::mem::take(dependencies),
                may_create_group,
                affects_rows: false,
            });
        }
        if let Some(name) = self.projection.remove(&pointer) {
            self.active = Some((pointer, name, std::mem::take(dependencies)));
        }
    }

    pub(super) fn include_row_function(
        &mut self,
        function: &sqlparser::ast::Function,
        current: &WildcardOwners,
        nested: bool,
    ) {
        use crate::statements::keyed_lookups::{builtins, function_clauses, query::outputs};
        if nested {
            self.include_nested_aggregate(function, current);
            return;
        }
        if self.active.is_none() && self.active_sort.is_none() {
            return;
        }
        let identity = crate::idents::object_name_identity(&function.name);
        let name = identity.strip_prefix("pg_catalog.").unwrap_or(&identity);
        let set_returning = builtins::catalog_set_returning_name(name);
        let eager = function_clauses::is_eager(function);
        let scalar = outputs::known_scalar(function)
            || super::super::super::embedding::whole_row(function).is_some();
        if let Some(sort) = &mut self.active_sort {
            sort.affects_rows |= set_returning
                || (function.over.is_none()
                    && if eager {
                        sort.may_create_group
                    } else {
                        !scalar
                    });
        }
        if let Some((pointer, _, _)) = self.active {
            if (eager || (!set_returning && function_clauses::could_be_custom_aggregate(function)))
                && function_clauses::belongs_to_current_select(function, current)
            {
                self.aggregate_outputs.insert(pointer);
            }
            if set_returning || (!scalar && !eager) {
                self.shared_outputs.insert(pointer);
            }
        }
    }

    fn include_nested_aggregate(
        &mut self,
        function: &sqlparser::ast::Function,
        current: &WildcardOwners,
    ) {
        use crate::statements::keyed_lookups::{builtins, function_clauses};
        let Some((pointer, _, _)) = self.active else {
            return;
        };
        let name = crate::idents::object_name_identity(&function.name);
        let may_be_custom = || {
            !builtins::catalog_set_returning_name(&name)
                && super::super::super::embedding::whole_row(function).is_none()
                && function_clauses::could_be_custom_aggregate(function)
        };
        if (function_clauses::is_eager(function) || may_be_custom())
            && function_clauses::belongs_to_root_select(function, current)
        {
            self.aggregate_outputs.insert(pointer);
        }
    }

    pub(super) fn leave(&mut self, expression: &Expr, dependencies: &mut RowDependencies) {
        if let Some((_, shared)) = self
            .active_grouping
            .take_if(|(pointer, _)| std::ptr::eq(*pointer, expression))
        {
            self.group_dependencies
                .extend(std::mem::replace(dependencies, shared));
        }
        if let Some(mut sort) = self
            .active_sort
            .take_if(|sort| std::ptr::eq(sort.expression, expression))
        {
            if sort.affects_rows {
                sort.previous.extend(dependencies.drain());
            }
            *dependencies = sort.previous;
        }
        if let Some((pointer, name, mut shared)) = self
            .active
            .take_if(|(pointer, _, _)| std::ptr::eq(*pointer, expression))
        {
            if self.shared_outputs.contains(&pointer) {
                shared.extend(dependencies.iter().cloned());
            }
            if self.grouping_outputs.contains(&pointer) {
                self.group_dependencies.extend(dependencies.iter().cloned());
            }
            if let Some(guards) = self.conditional_shared_outputs.remove(&pointer) {
                shared.extend(guards.iter().flat_map(|guards| {
                    dependencies.iter().cloned().map(|dep| dep.guarded(guards))
                }));
            }
            if let Some(guards) = self.conditional_grouping_outputs.remove(&pointer) {
                self.group_dependencies
                    .extend(guards.iter().flat_map(|guards| {
                        dependencies.iter().cloned().map(|dep| dep.guarded(guards))
                    }));
            }
            if self.aggregate_outputs.contains(&pointer) {
                self.aggregate_names
                    .push((name.clone(), self.shared_outputs.contains(&pointer)));
            }
            self.columns
                .entry(name)
                .or_default()
                .extend(std::mem::replace(dependencies, shared));
        }
    }

    pub(super) fn finish(mut self, mut shared: RowDependencies) -> LateralDependencies {
        for (name, shares_grouping) in self.aggregate_names {
            if shares_grouping {
                shared.extend(self.group_dependencies.iter().cloned());
            }
            self.columns
                .entry(name)
                .or_default()
                .extend(self.group_dependencies.iter().cloned());
        }
        let mut result = LateralDependencies::with_columns(shared, self.columns);
        result
            .all
            .extend(self.wildcard_columns.into_iter().flatten());
        result
    }
}
