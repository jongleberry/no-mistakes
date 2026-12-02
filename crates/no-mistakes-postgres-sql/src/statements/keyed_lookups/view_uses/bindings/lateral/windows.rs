use super::{References, RowDependencies};
use crate::erased_visit::VisitErased;
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::ident_key;
use crate::statements::keyed_lookups::windows::window_expressions;
use sqlparser::ast::{Expr, Function, NamedWindowExpr, Select, WindowType};

#[derive(Default)]
pub(super) struct NamedWindows<'a> {
    values: FxHashMap<String, Vec<&'a Expr>>,
    definitions: FxHashSet<*const Expr>,
    saved: Option<(*const Expr, RowDependencies)>,
    reading: bool,
}

impl<'a> NamedWindows<'a> {
    pub(super) fn from_select(select: Option<&'a Select>) -> Self {
        let mut windows = Self::default();
        for definition in select.into_iter().flat_map(|select| &select.named_window) {
            let (parent, spec) = match &definition.1 {
                NamedWindowExpr::NamedWindow(name) => (Some(name), None),
                NamedWindowExpr::WindowSpec(spec) => (spec.window_name.as_ref(), Some(spec)),
            };
            let mut expressions = parent
                .and_then(|name| windows.values.get(&ident_key(name)))
                .cloned()
                .unwrap_or_default();
            if let Some(spec) = spec {
                for (expr, _) in window_expressions(spec, true) {
                    windows.definitions.insert(std::ptr::from_ref(expr));
                    expressions.push(expr);
                }
            }
            windows.values.insert(ident_key(&definition.0), expressions);
        }
        windows
    }

    pub(super) fn enter(&mut self, expr: &Expr, dependencies: &mut RowDependencies) {
        let pointer = std::ptr::from_ref(expr);
        if !self.reading && self.definitions.contains(&pointer) {
            self.saved = Some((pointer, std::mem::take(dependencies)));
        }
    }

    pub(super) fn leave(&mut self, expr: &Expr, dependencies: &mut RowDependencies) {
        if let Some((_, previous)) = self.saved.take_if(|(ptr, _)| std::ptr::eq(*ptr, expr)) {
            *dependencies = previous;
        }
    }
}

impl References<'_> {
    pub(super) fn read_named_window(&mut self, function: &Function) {
        if self.windows.reading || self.ctes.len() != self.outputs.projection_depth.max(1) {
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
