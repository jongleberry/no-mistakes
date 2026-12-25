use crate::flow_index::FlowIndex;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Local, Pat, Stmt};

pub(super) fn name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(path) => path.path.get_ident().map(ToString::to_string),
        Expr::MethodCall(m) if m.method == "clone" => name(&m.receiver),
        Expr::Reference(r) => name(&r.expr),
        _ => None,
    }
}

pub(super) fn send(mut expr: &Expr) -> Option<usize> {
    loop {
        match expr {
            Expr::Await(a) => expr = &a.base,
            Expr::Try(t) => expr = &t.expr,
            Expr::Paren(p) => expr = &p.expr,
            Expr::MethodCall(m) if m.method == "send" || m.method == "collect" => {
                return Some(m.method.span().byte_range().start)
            }
            Expr::MethodCall(m)
                if m.method == "unwrap" || m.method == "expect" || m.method == "map_err" =>
            {
                expr = &m.receiver;
            }
            _ => return None,
        }
    }
}

impl<'a> Visit<'a> for FlowIndex {
    fn visit_block(&mut self, block: &'a Block) {
        self.push();
        super::control_flow::statements(self, block);
        if let Some(Stmt::Expr(expr, None)) = block.stmts.last() {
            self.returned(expr);
        }
        self.pop();
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Some(paths) = self
            .batch_paths()
            .filter(|_| matches!(stmt, Stmt::Expr(expr, _) if super::bounds::delay(expr)))
        {
            paths.delay();
        }
        visit::visit_stmt(self, stmt);
    }

    fn visit_local(&mut self, local: &'a Local) {
        visit::visit_local(self, local);
        let pat = super::retry_paths::untyped(&local.pat);
        if let (Pat::TupleStruct(_), Some(init)) = (pat, &local.init) {
            super::control_flow::bind_match(self, pat, &init.expr);
        } else if let Pat::Ident(id) = pat {
            let value = local.init.as_ref().and_then(|i| {
                send(&i.expr)
                    .map(crate::flow_index::Binding::Call)
                    .or_else(|| super::control_flow::field(self, &i.expr))
            });
            let alias = local
                .init
                .as_ref()
                .and_then(|init| name(&init.expr))
                .map(|id| self.request(&id));
            self.declare(&id.ident.to_string(), id.ident.span().byte_range().start);
            self.bind_declared_response(&id.ident.to_string(), value, alias.as_ref());
        } else {
            super::control_flow::pattern(self, pat);
        }
    }

    fn visit_expr_for_loop(&mut self, node: &'a syn::ExprForLoop) {
        self.visit_expr(&node.expr);
        self.push();
        super::control_flow::pattern(self, &node.pat);
        self.visit_block(&node.body);
        self.pop();
    }

    fn visit_expr_if(&mut self, branch: &'a syn::ExprIf) {
        self.visit_expr(&branch.cond);
        self.push();
        if let Expr::Let(binding) = &*branch.cond {
            super::control_flow::bind_match(self, &binding.pat, &binding.expr);
        }
        let incoming = self.batch_entry();
        self.visit_block(&branch.then_branch);
        self.pop();
        let consequent = self.batch_switch(incoming);
        if let Some((_, other)) = &branch.else_branch {
            self.visit_expr(other);
        }
        self.batch_join(consequent);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        let outer = self.current;
        let depth = self.labels.len();
        match expr {
            Expr::Loop(_) | Expr::While(_) | Expr::ForLoop(_) => {
                let key = expr.span().byte_range().start;
                self.enter_loop(key);
                super::control_flow::register_label(self, expr, key);
                let scope = self.loops.entry(key).or_default();
                if let Expr::ForLoop(f) = expr {
                    scope.retry = matches!(&*f.pat, Pat::Ident(id) if id.ident == "attempt");
                    scope.bounded = matches!(&*f.expr, Expr::Range(r) if r.end.is_some())
                        || matches!(&*f.expr, Expr::MethodCall(m) if m.method == "take");
                }
            }
            Expr::Continue(c) => {
                self.carry_pending(
                    c.label.as_ref().map(|id| id.ident.to_string()).as_deref(),
                    c.span().byte_range().start,
                );
                if let Some(paths) = self.batch_paths() {
                    paths.unsupported |= c.label.is_some();
                    paths.carry();
                }
            }
            Expr::Break(b) => return self.visit_batch_break(b),
            Expr::Block(block) if block.label.is_some() => {
                if let Some(label) = &block.label {
                    self.block_labels
                        .push((label.name.ident.to_string(), expr.span().byte_range()));
                }
                self.visit_batch_block(block);
                return;
            }
            Expr::Match(_) => {
                if let Some(paths) = self.batch_paths() {
                    paths.unsupported = true;
                }
            }
            Expr::Closure(closure) => return super::patterns::closure(self, closure),
            Expr::MethodCall(m) => super::control_flow::method(self, expr, m),
            Expr::Field(f) => {
                if let (Some(id), syn::Member::Named(field)) = (name(&f.base), &f.member) {
                    self.observe(&id, &field.to_string());
                }
            }
            Expr::Binary(b)
                if matches!(
                    b.op,
                    syn::BinOp::AddAssign(_)
                        | syn::BinOp::SubAssign(_)
                        | syn::BinOp::MulAssign(_)
                        | syn::BinOp::DivAssign(_)
                        | syn::BinOp::RemAssign(_)
                ) =>
            {
                if let Some(id) = name(&b.left) {
                    self.write(&id);
                }
            }
            Expr::Assign(a) => {
                visit::visit_expr_assign(self, a);
                if let Some(target) = name(&a.left) {
                    let value = send(&a.right)
                        .map(crate::flow_index::Binding::Call)
                        .or_else(|| super::control_flow::field(self, &a.right));
                    let alias = name(&a.right);
                    self.record_assignment(&target, value, alias.as_deref());
                    self.bind_value(target, value);
                } else {
                    super::patterns::write_targets(self, &a.left);
                }
                return;
            }
            Expr::Path(_) => {
                if let Some(scope) = self.active() {
                    scope.retry |=
                        matches!(name(expr).as_deref(), Some("retry" | "attempt" | "retries"));
                }
            }
            Expr::Return(r) => {
                if let Some(value) = &r.expr {
                    self.returned(value);
                    self.visit_expr(value);
                }
                if let Some(paths) = self.batch_paths() {
                    paths.break_to(None);
                }
                return;
            }
            _ => {}
        }
        visit::visit_expr(self, expr);
        self.finish_rust_loop(expr);
        self.labels.truncate(depth);
        self.current = outer;
    }
}
