use crate::fx::{FxHashMap, FxHashSet};
use crate::statements::keyed_lookups::table::derived_columns;
use sqlparser::ast::{Expr, TableFactor};

mod labels;

pub(in super::super) fn preceding_column(
    scope: &super::Scope,
    column: &str,
    references: &mut FxHashSet<usize>,
) -> bool {
    let merged = scope.merged_using.get(column);
    if let Some(sources) = merged {
        references.extend(sources.iter().map(|source| source.index));
    }
    if let Some(dependencies) = scope.merged_value_dependencies.get(column) {
        references.extend(dependencies);
        return true;
    }
    let mut resolved = merged.is_some();
    for (qualifier, columns) in &scope.derived_columns {
        if columns.iter().any(|name| name == column) {
            resolved = true;
            if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
                references.extend(dependencies.for_column(Some(column)));
            }
        }
    }
    for (qualifier, output) in &scope.join_outputs {
        if output.known_columns.contains(column) {
            resolved = true;
            if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
                references.extend(dependencies.for_column(Some(column)));
            }
        }
    }
    resolved
}

#[derive(Default)]
pub(in super::super) struct LateralDependencies {
    pub(in super::super) all: FxHashSet<usize>,
    shared: FxHashSet<usize>,
    columns: FxHashMap<String, FxHashSet<usize>>,
}

impl LateralDependencies {
    pub(in super::super) fn with_columns(
        shared: FxHashSet<usize>,
        columns: FxHashMap<String, FxHashSet<usize>>,
    ) -> Self {
        let mut all = shared.clone();
        all.extend(columns.values().flatten());
        Self {
            all,
            shared,
            columns,
        }
    }

    pub(in super::super) fn whole(all: FxHashSet<usize>) -> Self {
        Self {
            shared: all.clone(),
            all,
            ..Self::default()
        }
    }

    pub(in super::super) fn cross_join(scope: &super::Scope, all: FxHashSet<usize>) -> Self {
        let mut recorded = FxHashSet::default();
        let mut shared = FxHashSet::default();
        for output in scope.lateral_outputs.values() {
            recorded.extend(output.all.iter().copied());
            shared.extend(output.shared.iter().copied());
        }
        shared.extend(all.difference(&recorded).copied());
        let mut columns = FxHashMap::<String, FxHashSet<usize>>::default();
        for (qualifier, labels) in &scope.derived_columns {
            for label in labels {
                let dependencies = columns.entry(label.clone()).or_default();
                if let Some(output) = scope.lateral_outputs.get(qualifier) {
                    dependencies.extend(output.for_column(Some(label)));
                }
            }
        }
        Self {
            all,
            shared,
            columns,
        }
    }

    pub(in super::super) fn for_column(
        &self,
        column: Option<&str>,
    ) -> impl Iterator<Item = &usize> {
        let specific = column.and_then(|column| self.columns.get(column));
        let common = if specific.is_some() {
            &self.shared
        } else {
            &self.all
        };
        common.iter().chain(specific.into_iter().flatten())
    }
}

#[derive(Default)]
pub(super) struct OutputUses {
    projection: FxHashMap<*const Expr, String>,
    active: Option<(*const Expr, String, FxHashSet<usize>)>,
    columns: FxHashMap<String, FxHashSet<usize>>,
    pub(super) labels: FxHashSet<*const Expr>,
    shared_outputs: FxHashSet<*const Expr>,
    row_selecting_groups: FxHashSet<*const sqlparser::ast::Select>,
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

    pub(super) fn enter(&mut self, expression: &Expr, dependencies: &mut FxHashSet<usize>) {
        let pointer = std::ptr::from_ref(expression);
        if let Some(name) = self.projection.remove(&pointer) {
            self.active = Some((pointer, name, std::mem::take(dependencies)));
        }
    }

    pub(super) fn include_row_function(&mut self, function: &sqlparser::ast::Function) {
        use crate::statements::keyed_lookups::{builtins, function_clauses, query::outputs};
        let Some((pointer, _, _)) = self.active else {
            return;
        };
        let identity = crate::idents::object_name_identity(&function.name);
        let name = identity.strip_prefix("pg_catalog.").unwrap_or(&identity);
        if builtins::catalog_set_returning_name(name)
            || (!outputs::catalog_nonaggregate_name(name)
                && !outputs::known_scalar(function)
                && !function_clauses::is_eager(function))
        {
            self.shared_outputs.insert(pointer);
        }
    }

    pub(super) fn leave(&mut self, expression: &Expr, dependencies: &mut FxHashSet<usize>) {
        if let Some((pointer, name, mut shared)) = self
            .active
            .take_if(|(pointer, _, _)| std::ptr::eq(*pointer, expression))
        {
            if self.shared_outputs.contains(&pointer) {
                shared.extend(dependencies.iter());
            }
            self.columns
                .insert(name, std::mem::replace(dependencies, shared));
        }
    }

    pub(super) fn finish(self, shared: FxHashSet<usize>) -> LateralDependencies {
        LateralDependencies::with_columns(shared, self.columns)
    }
}
