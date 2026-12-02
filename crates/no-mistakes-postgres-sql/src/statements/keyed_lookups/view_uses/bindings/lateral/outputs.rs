use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::keyed_lookups::table::{derived_columns, output_label};
use sqlparser::ast::{Distinct, Expr, OrderByKind, Query, Select, TableFactor};

pub(super) fn preceding_column(
    scope: &super::Scope,
    column: &str,
    references: &mut FxHashSet<usize>,
) -> bool {
    let mut resolved = false;
    for (qualifier, columns) in &scope.derived_columns {
        if columns.iter().any(|name| name == column) {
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
    pub(in super::super) fn whole(all: FxHashSet<usize>) -> Self {
        Self {
            all,
            ..Self::default()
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

    pub(super) fn leave(&mut self, expression: &Expr, dependencies: &mut FxHashSet<usize>) {
        if let Some((_, name, shared)) = self
            .active
            .take_if(|(pointer, _, _)| std::ptr::eq(*pointer, expression))
        {
            self.columns
                .insert(name, std::mem::replace(dependencies, shared));
        }
    }

    pub(super) fn finish(self, shared: FxHashSet<usize>) -> LateralDependencies {
        let mut all = shared.clone();
        all.extend(self.columns.values().flatten());
        LateralDependencies {
            all,
            shared,
            columns: self.columns,
        }
    }

    pub(super) fn add_order_labels(&mut self, query: &Query) {
        let items = query.order_by.as_ref().and_then(|order| match &order.kind {
            OrderByKind::Expressions(items) => Some(items),
            _ => None,
        });
        if let Some((items, select)) =
            items.zip(crate::output_label::leftmost_output(&query.body).as_select())
        {
            self.add_labels(select, items.iter().map(|item| &item.expr));
        }
    }

    pub(super) fn add_distinct_labels(&mut self, select: &Select) {
        if let Some(Distinct::On(items)) = &select.distinct {
            self.add_labels(select, items.iter());
        }
    }

    fn add_labels<'a>(&mut self, select: &Select, expressions: impl Iterator<Item = &'a Expr>) {
        let labels: FxHashSet<_> = select.projection.iter().filter_map(output_label).collect();
        self.labels
            .extend(expressions.map(unwrap_expr).filter_map(|expr| {
                matches!(expr, Expr::Identifier(name) if labels.contains(&ident_key(name)))
                    .then_some(std::ptr::from_ref(expr))
            }));
    }
}
