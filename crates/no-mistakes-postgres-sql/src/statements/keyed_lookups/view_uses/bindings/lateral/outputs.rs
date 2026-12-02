use super::{LateralDependencies, RowDependencies};
use crate::fx::{FxHashMap, FxHashSet};
use crate::statements::keyed_lookups::table::derived_columns;
use sqlparser::ast::{Expr, TableFactor};

mod labels;

pub(in super::super) fn preceding_column(
    scope: &super::Scope,
    column: &str,
    references: &mut RowDependencies,
) -> bool {
    let merged = scope.merged_using.get(column);
    if let Some(sources) = merged {
        references.extend(sources.iter().map(|source| source.index.into()));
    }
    if let Some(dependencies) = scope.merged_value_dependencies.get(column) {
        references.extend(dependencies.iter().cloned());
        return true;
    }
    let mut resolved = merged.is_some();
    for (qualifier, columns) in &scope.derived_columns {
        if columns.iter().any(|name| name == column) {
            resolved = true;
            if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
                references.extend(dependencies.for_column(Some(column)).cloned());
            }
        }
    }
    for (qualifier, output) in &scope.join_outputs {
        if output.known_columns.contains(column) {
            resolved = true;
            if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
                references.extend(dependencies.for_column(Some(column)).cloned());
            }
        }
    }
    for input in &scope.physical_inputs {
        if input.column_aliases.iter().any(|name| name == column) {
            resolved = true;
            references.extend(input.candidate.map(super::RowDependency::from));
        }
    }
    resolved
}

#[derive(Default)]
pub(super) struct OutputUses {
    projection: FxHashMap<*const Expr, String>,
    active: Option<(*const Expr, String, RowDependencies)>,
    columns: FxHashMap<String, RowDependencies>,
    pub(super) labels: FxHashSet<*const Expr>,
    shared_outputs: FxHashSet<*const Expr>,
    aggregate_outputs: FxHashSet<*const Expr>,
    aggregate_names: Vec<String>,
    grouping_outputs: FxHashSet<*const Expr>,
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
            ..Self::default()
        }
    }

    pub(super) fn enter(&mut self, expression: &Expr, dependencies: &mut RowDependencies) {
        let pointer = std::ptr::from_ref(expression);
        if self.sort_only.remove(&pointer) {
            self.active_sort = Some((pointer, std::mem::take(dependencies), false));
        }
        if let Some(name) = self.projection.remove(&pointer) {
            self.active = Some((pointer, name, std::mem::take(dependencies)));
        }
    }

    pub(super) fn include_row_function(
        &mut self,
        expression: &Expr,
        function: &sqlparser::ast::Function,
    ) {
        use crate::statements::keyed_lookups::{builtins, function_clauses, query::outputs};
        if self.active.is_none() && self.active_sort.is_none() {
            return;
        }
        let identity = crate::idents::object_name_identity(&function.name);
        let name = identity.strip_prefix("pg_catalog.").unwrap_or(&identity);
        let set_returning = builtins::catalog_set_returning_name(name);
        let eager = function_clauses::is_eager(function);
        let scalar = outputs::known_scalar(function);
        if let Some((_, _, affects_rows)) = &mut self.active_sort {
            *affects_rows |= eager || set_returning || !scalar;
        }
        if let Some((pointer, _, _)) = self.active {
            if (eager || (!set_returning && function_clauses::could_be_custom_aggregate(function)))
                && !function_clauses::is_outer_aggregate(expression)
            {
                self.aggregate_outputs.insert(pointer);
            }
            if set_returning || (!outputs::catalog_nonaggregate_name(name) && !scalar && !eager) {
                self.shared_outputs.insert(pointer);
            }
        }
    }

    pub(super) fn leave(&mut self, expression: &Expr, dependencies: &mut RowDependencies) {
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
