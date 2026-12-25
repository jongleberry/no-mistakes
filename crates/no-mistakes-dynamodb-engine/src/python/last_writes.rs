//! Where a scope last binds its names, for code in it that runs later.
use super::bindings::{Binding, Scope};
use super::rebound::unpacked_nones;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Comprehension, Expr, ExprContext, Stmt};
use ruff_text_size::{Ranged, TextSize};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct LastWrites {
    /// The last place where a scope itself binds each name to more than `None`.
    names: HashMap<String, TextSize>,
    /// Names that an unpacking leaves holding `None`.
    nones: HashSet<TextSize>,
    /// What a call or a loop is given. A generator there runs at once.
    consumed: HashSet<TextSize>,
}

impl LastWrites {
    pub(super) fn of(body: &[Stmt]) -> Self {
        let mut found = Self::default();
        found.visit_body(body);
        found
    }

    /// Where the code of `expr` starts that runs later than the code around it.
    pub(super) fn deferred(&self, expr: &Expr) -> Option<TextSize> {
        (expr.is_generator_expr() && !self.consumed.contains(&expr.start())).then(|| expr.start())
    }

    /// Code that starts at `start` may run after its owner binds the name again,
    /// so a `None` from before it proves nothing inside it.
    pub(super) fn forget_nones(&self, scope: &mut Scope, start: TextSize) {
        scope.retain(|name, bound| {
            *bound != Binding::NoneValue || self.names.get(name).is_none_or(|&write| write < start)
        });
    }
}

impl<'ast> Visitor<'ast> for LastWrites {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
            Stmt::Assign(node) if node.value.is_none_literal_expr() => return,
            Stmt::AnnAssign(node)
                if (node.value.as_ref()).is_none_or(|value| value.is_none_literal_expr()) =>
            {
                return
            }
            Stmt::Assign(node) => {
                let mut nones = Vec::new();
                for target in &node.targets {
                    unpacked_nones(target, &node.value, &Scope::new(), &mut nones);
                }
                self.nones.extend(nones.iter().map(|name| name.start()));
            }
            Stmt::For(node) => {
                self.consumed.insert(node.iter.start());
            }
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }
    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Lambda(_) => return,
            Expr::Name(name) if matches!(name.ctx, ExprContext::Store) => {
                if !self.nones.contains(&name.start()) {
                    self.names.insert(name.id.to_string(), name.start());
                }
            }
            Expr::Call(call) => (self.consumed).extend(call.arguments.args.iter().map(Expr::start)),
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
    /// The targets of a comprehension are its own names.
    fn visit_comprehension(&mut self, node: &'ast Comprehension) {
        self.visit_expr(&node.iter);
        node.ifs.iter().for_each(|test| self.visit_expr(test));
    }
}
