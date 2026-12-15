use crate::idents::ident_key;
use sqlparser::ast::{Expr, Select, TableFactor, Visitor};
use std::ops::ControlFlow;

pub(super) struct RowDependentScan<'a> {
    check: &'a dyn Fn(&Expr) -> bool,
    pub(super) found: bool,
    locals: Vec<Vec<String>>,
}

impl<'a> RowDependentScan<'a> {
    pub(super) fn new(check: &'a dyn Fn(&Expr) -> bool) -> Self {
        Self {
            check,
            found: false,
            locals: Vec::new(),
        }
    }
}

impl Visitor for RowDependentScan<'_> {
    type Break = ();

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        // Only a plain table proves these aliases are local throughout the SELECT.
        // Lateral inputs and joins can have narrower visibility.
        let mut names = Vec::new();
        if let [source] = select.from.as_slice() {
            if let TableFactor::Table {
                alias: Some(alias),
                args: None,
                ..
            } = &source.relation
            {
                if source.joins.is_empty() {
                    names.extend(alias.columns.iter().map(|column| ident_key(&column.name)));
                }
            }
        }
        self.locals.push(names);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _: &Select) -> ControlFlow<()> {
        self.locals.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if let Expr::Identifier(ident) = crate::idents::unwrap_expr(expr) {
            let name = ident_key(ident);
            if self.locals.iter().any(|columns| columns.contains(&name)) {
                return ControlFlow::Continue(());
            }
        }
        if (self.check)(expr) {
            self.found = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}
