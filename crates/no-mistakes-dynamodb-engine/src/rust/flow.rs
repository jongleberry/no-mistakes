use crate::flow_index::FlowIndex;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{BinOp, Block, Expr, Local, Pat, Stmt};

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
                expr = &m.receiver
            }
            _ => return None,
        }
    }
}

fn cap(expr: &Expr, exit: bool) -> bool {
    let Expr::Binary(b) = expr else { return false };
    if matches!(b.op, BinOp::And(_)) && !exit || matches!(b.op, BinOp::Or(_)) && exit {
        return cap(&b.left, exit) || cap(&b.right, exit);
    }
    let direction = if exit {
        matches!(b.op, BinOp::Ge(_) | BinOp::Gt(_))
    } else {
        matches!(b.op, BinOp::Lt(_) | BinOp::Le(_))
    };
    direction
        && matches!(
            name(&b.left).as_deref(),
            Some("pages" | "page_count" | "attempt" | "attempts" | "retries")
        )
        && matches!(&*b.right, Expr::Lit(_) | Expr::Path(_))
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

    fn visit_local(&mut self, local: &'a Local) {
        visit::visit_local(self, local);
        if let (Pat::TupleStruct(_), Some(init)) = (&local.pat, &local.init) {
            super::control_flow::bind_match(self, &local.pat, &init.expr);
        } else if let Pat::Ident(id) = &local.pat {
            self.declare(&id.ident.to_string(), id.ident.span().byte_range().start);
            let value = local.init.as_ref().and_then(|i| {
                send(&i.expr)
                    .map(crate::flow_index::Binding::Call)
                    .or_else(|| super::control_flow::field(self, &i.expr))
            });
            self.bind_value(id.ident.to_string(), value);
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
        self.visit_block(&branch.then_branch);
        self.pop();
        if let Some((_, other)) = &branch.else_branch {
            self.visit_expr(other);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        let outer = self.current;
        let depth = self.labels.len();
        match expr {
            Expr::Loop(_) | Expr::While(_) | Expr::ForLoop(_) => {
                let key = expr.span().byte_range().start;
                self.current = Some(key);
                super::control_flow::register_label(self, expr, key);
                let scope = self.loops.entry(key).or_default();
                match expr {
                    Expr::ForLoop(f) => {
                        scope.retry = matches!(&*f.pat, Pat::Ident(id) if id.ident == "attempt");
                        scope.bounded = matches!(&*f.expr, Expr::Range(r) if r.end.is_some())
                            || matches!(&*f.expr, Expr::MethodCall(m) if m.method == "take")
                    }
                    Expr::While(w) => {
                        scope.bounded = cap(&w.cond, false);
                    }
                    _ => {}
                }
            }
            Expr::Continue(c) => {
                self.carry_pending(c.label.as_ref().map(|id| id.ident.to_string()).as_deref())
            }
            Expr::Closure(_) => self.current = None,
            Expr::If(i) => {
                if let Some(scope) = self.active() {
                    scope.bounded |= cap(&i.cond, true)
                        && matches!(
                            i.then_branch.stmts.last(),
                            Some(Stmt::Expr(Expr::Break(_) | Expr::Return(_), _))
                        );
                }
            }
            Expr::MethodCall(m) => super::control_flow::method(self, expr, m),
            Expr::Field(f) => {
                if let (Some(id), syn::Member::Named(field)) = (name(&f.base), &f.member) {
                    self.observe(&id, &field.to_string());
                }
            }
            Expr::Assign(a) => {
                visit::visit_expr_assign(self, a);
                if let Some(target) = name(&a.left) {
                    self.write(&target);
                    let value = send(&a.right)
                        .map(crate::flow_index::Binding::Call)
                        .or_else(|| super::control_flow::field(self, &a.right));
                    if let Some(source) = value {
                        self.copy_field(&target, source);
                    }
                    self.bind_value(target, value);
                }
                return;
            }
            Expr::Call(c) => {
                if let (Some(scope), Expr::Path(path)) = (self.active(), &*c.func) {
                    scope.backoff |= path.path.segments.last().is_some_and(|s| {
                        matches!(
                            s.ident.to_string().as_str(),
                            "sleep" | "delay" | "backoff" | "jitter"
                        )
                    });
                }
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
                }
            }
            _ => {}
        }
        visit::visit_expr(self, expr);
        self.labels.truncate(depth);
        self.current = outer;
    }
}

impl FlowIndex {
    fn returned(&mut self, expr: &Expr) {
        let value = match expr {
            Expr::Call(c) if name(&c.func).as_deref() == Some("Ok") => {
                c.args.first().and_then(name)
            }
            _ => name(expr),
        };
        if let Some(response) = value.and_then(|id| self.response(&id)) {
            response.returned = true;
        }
    }
}
