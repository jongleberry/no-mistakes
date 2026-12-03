use super::{References, RowDependencies};
use crate::erased_visit::VisitErased;
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::ident_key;
use crate::statements::keyed_lookups::windows::{window_expressions, WindowPlan};
use sqlparser::ast::{
    Expr, Function, NamedWindowExpr, OrderByKind, Query, Select, SetExpr, TableFactor, WindowType,
};

#[derive(Default)]
pub(super) struct NamedWindows<'a> {
    values: FxHashMap<String, Vec<&'a Expr>>,
    definitions: FxHashSet<*const Expr>,
    inactive: FxHashSet<*const Expr>,
    registered: FxHashSet<*const Select>,
    saved: Vec<(*const Expr, RowDependencies)>,
    reading: bool,
}

impl<'a> NamedWindows<'a> {
    pub(super) fn for_factor(factor: &'a TableFactor) -> Self {
        let TableFactor::Derived { subquery, .. } = factor else {
            return Self::default();
        };
        let Some((select, order)) = select_and_order(subquery) else {
            return Self::default();
        };
        let plan = WindowPlan::new(select, &order);
        let active_frames: FxHashSet<_> = plan
            .named_expressions(select)
            .filter(|(_, partitions_rows)| !partitions_rows)
            .map(|(expr, _)| std::ptr::from_ref(expr))
            .collect();
        let mut windows = Self::default();
        windows.registered.insert(std::ptr::from_ref(select));
        for definition in &select.named_window {
            let (parent, spec) = match &definition.1 {
                NamedWindowExpr::NamedWindow(name) => (Some(name), None),
                NamedWindowExpr::WindowSpec(spec) => (spec.window_name.as_ref(), Some(spec)),
            };
            let mut expressions = parent
                .and_then(|name| windows.values.get(&ident_key(name)))
                .cloned()
                .unwrap_or_default();
            if let Some(spec) = spec {
                for (expr, partitions_rows) in window_expressions(spec, true) {
                    let pointer = std::ptr::from_ref(expr);
                    windows.definitions.insert(pointer);
                    if partitions_rows || active_frames.contains(&pointer) {
                        expressions.push(expr);
                    }
                }
            }
            windows.values.insert(ident_key(&definition.0), expressions);
        }
        windows
    }

    pub(super) fn enter_query(&mut self, query: &Query) {
        if let Some((select, order)) = select_and_order(query) {
            self.register_inactive(select, &order);
        }
    }

    pub(super) fn register_inactive(&mut self, select: &Select, order: &[&Expr]) {
        if select.named_window.is_empty() || !self.registered.insert(std::ptr::from_ref(select)) {
            return;
        }
        let plan = WindowPlan::new(select, order);
        let active: FxHashSet<_> = plan
            .named_expressions(select)
            .map(|(expr, _)| std::ptr::from_ref(expr))
            .collect();
        for definition in &select.named_window {
            if let NamedWindowExpr::WindowSpec(spec) = &definition.1 {
                self.inactive.extend(
                    window_expressions(spec, true)
                        .map(|(expr, _)| std::ptr::from_ref(expr))
                        .filter(|ptr| !active.contains(ptr)),
                );
            }
        }
    }

    pub(super) fn enter(&mut self, expr: &Expr, dependencies: &mut RowDependencies) {
        let pointer = std::ptr::from_ref(expr);
        if self.inactive.contains(&pointer) || !self.reading && self.definitions.contains(&pointer)
        {
            self.saved.push((pointer, std::mem::take(dependencies)));
        }
    }

    pub(super) fn leave(&mut self, expr: &Expr, dependencies: &mut RowDependencies) {
        if self
            .saved
            .last()
            .is_some_and(|(ptr, _)| std::ptr::eq(*ptr, expr))
        {
            *dependencies = self.saved.pop().unwrap().1;
        }
    }
}

fn select_and_order(mut query: &Query) -> Option<(&Select, Vec<&Expr>)> {
    let mut body = query.body.as_ref();
    while let SetExpr::Query(inner) = body {
        body = inner.body.as_ref();
    }
    let select = body
        .as_select()
        .filter(|select| !select.named_window.is_empty())?;
    let mut order = Vec::new();
    loop {
        if let Some(order_by) = &query.order_by {
            if let OrderByKind::Expressions(items) = &order_by.kind {
                order.extend(items.iter().map(|item| &item.expr));
            }
        }
        let SetExpr::Query(inner) = query.body.as_ref() else {
            return Some((select, order));
        };
        query = inner;
    }
}

impl References<'_> {
    pub(super) fn read_named_window(&mut self, function: &Function) {
        if self.windows.reading
            || !self
                .nested
                .current_query()
                .is_some_and(|query| self.outputs.factor_queries.contains(&query))
        {
            return;
        }
        let name = match &function.over {
            Some(WindowType::NamedWindow(name)) => Some(name),
            Some(WindowType::WindowSpec(spec)) => spec.window_name.as_ref(),
            None => None,
        };
        let Some(expressions) = name.and_then(|name| self.windows.values.get(&ident_key(name)))
        else {
            return;
        };
        self.windows.reading = true;
        for expr in expressions.clone() {
            let _ = expr.visit_erased(self);
        }
        self.windows.reading = false;
    }
}
