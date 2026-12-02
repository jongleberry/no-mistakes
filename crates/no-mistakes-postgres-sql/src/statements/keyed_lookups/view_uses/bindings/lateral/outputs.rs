use super::{LateralDependencies, RowDependencies};
use crate::fx::{FxHashMap, FxHashSet};
use crate::statement_facts::SqlViewKeyDependencies;
use crate::statements::keyed_lookups::{
    query::outputs::wildcard_owners::WildcardOwners, table::derived_columns,
};
use sqlparser::ast::{Expr, Select, TableFactor};

mod labels;

#[derive(Default)]
pub(super) struct OutputUses {
    projection: FxHashMap<*const Expr, String>,
    root_select: Option<*const Select>,
    direct_grouping: FxHashSet<*const Expr>,
    active_grouping: Option<(*const Expr, RowDependencies)>,
    active: Option<(*const Expr, String, RowDependencies)>,
    columns: FxHashMap<String, RowDependencies>,
    pub(super) labels: FxHashSet<*const Expr>,
    shared_outputs: FxHashSet<*const Expr>,
    aggregate_outputs: FxHashSet<*const Expr>,
    aggregate_names: Vec<String>,
    grouping_outputs: FxHashSet<*const Expr>,
    conditional_shared_outputs: FxHashMap<*const Expr, SqlViewKeyDependencies>,
    conditional_grouping_outputs: FxHashMap<*const Expr, SqlViewKeyDependencies>,
    group_dependencies: RowDependencies,
    row_selecting_groups: FxHashSet<*const sqlparser::ast::Select>,
    sort_only: FxHashSet<*const Expr>,
    active_sort: Option<(*const Expr, RowDependencies, bool)>,
}

impl OutputUses {
    pub(super) fn for_factor(factor: &TableFactor) -> Self {
        let TableFactor::Derived { subquery, .. } = factor else {
            return Self::default();
        };
        let Some(select) = subquery.body.as_select() else {
            return Self::default();
        };
        let Some(names) = derived_columns(factor) else {
            return Self::default();
        };
        let unique: FxHashSet<_> = names.iter().collect();
        if unique.len() != names.len() {
            return Self::default();
        }
        let projection = select
            .projection
            .iter()
            .filter_map(crate::statements::keyed_lookups::select_item_expr)
            .map(std::ptr::from_ref)
            .zip(names)
            .collect();
        Self {
            projection,
            root_select: Some(std::ptr::from_ref(select)),
            ..Self::default()
        }
    }

    pub(super) fn enter(&mut self, expression: &Expr, dependencies: &mut RowDependencies) {
        let pointer = std::ptr::from_ref(expression);
        if self.direct_grouping.remove(&pointer) {
            self.active_grouping = Some((pointer, std::mem::take(dependencies)));
        }
        if self.sort_only.remove(&pointer) {
            self.active_sort = Some((pointer, std::mem::take(dependencies), false));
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
        if let Some((_, _, affects_rows)) = &mut self.active_sort {
            *affects_rows |= set_returning || (function.over.is_none() && (eager || !scalar));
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
        if let Some((_, mut shared, affects_rows)) = self
            .active_sort
            .take_if(|(pointer, _, _)| std::ptr::eq(*pointer, expression))
        {
            if affects_rows {
                shared.extend(dependencies.drain());
            }
            *dependencies = shared;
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
                self.aggregate_names.push(name.clone());
            }
            self.columns
                .insert(name, std::mem::replace(dependencies, shared));
        }
    }

    pub(super) fn finish(mut self, shared: RowDependencies) -> LateralDependencies {
        for name in self.aggregate_names {
            self.columns
                .entry(name)
                .or_default()
                .extend(self.group_dependencies.iter().cloned());
        }
        LateralDependencies::with_columns(shared, self.columns)
    }
}
