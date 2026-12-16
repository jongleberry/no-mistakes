use crate::flow_index::FlowIndex;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{BinOp, Block, Expr, Local, Pat, Stmt};

fn name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(path) => path.path.get_ident().map(ToString::to_string),
        Expr::MethodCall(m) if m.method == "clone" => name(&m.receiver),
        Expr::Reference(r) => name(&r.expr),
        _ => None,
    }
}

fn send(mut expr: &Expr) -> Option<usize> {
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
        visit::visit_block(self, block);
        if let Some(Stmt::Expr(expr, None)) = block.stmts.last() {
            self.returned(expr);
        }
        self.pop();
    }

    fn visit_local(&mut self, local: &'a Local) {
        visit::visit_local(self, local);
        if let Pat::Ident(id) = &local.pat {
            self.write(&id.ident.to_string());
            self.bind(
                id.ident.to_string(),
                local.init.as_ref().and_then(|i| send(&i.expr)),
            );
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        let outer = self.current;
        match expr {
            Expr::Loop(_) | Expr::While(_) | Expr::ForLoop(_) => {
                let key = expr.span().byte_range().start;
                self.current = Some(key);
                let scope = self.loops.entry(key).or_default();
                match expr {
                    Expr::ForLoop(f) => {
                        scope.retry = matches!(&*f.pat, Pat::Ident(id) if id.ident == "attempt");
                        scope.bounded = matches!(&*f.expr, Expr::Range(r) if r.end.is_some())
                            || matches!(&*f.expr, Expr::MethodCall(m) if m.method == "take")
                    }
                    Expr::While(w) => {
                        scope.bounded = cap(&w.cond, false);
                        scope.cursor = matches!(&*w.cond, Expr::MethodCall(m) if matches!(name(&m.receiver).as_deref(), Some("cursor" | "exclusive_start_key" | "last_evaluated_key")));
                    }
                    _ => {}
                }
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
            Expr::MethodCall(m) => self.method(expr, m),
            Expr::Field(f) => {
                if let (Some(id), syn::Member::Named(field)) = (name(&f.base), &f.member) {
                    self.observe(&id, &field.to_string());
                }
            }
            Expr::Assign(a) => {
                if let Some(id) = name(&a.left) {
                    self.write(&id);
                }
                let mut rhs = &*a.right;
                if let Expr::MethodCall(m) = rhs {
                    if m.method == "cloned" || m.method == "clone" {
                        rhs = &m.receiver;
                    }
                }
                if let Expr::MethodCall(m) = rhs {
                    if m.method == "unprocessed_items" || m.method == "unprocessed_keys" {
                        if let Some(response) = name(&m.receiver).and_then(|id| self.response(&id))
                        {
                            response.subset = name(&a.left);
                        }
                    }
                }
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
        self.current = outer;
    }
}

impl FlowIndex {
    fn method(&mut self, expr: &Expr, m: &syn::ExprMethodCall) {
        if let Some(id) = name(&m.receiver) {
            self.observe(&id, &m.method.to_string());
        }
        if m.method == "send" {
            let key = m.method.span().byte_range().start;
            let (_, chain) = super::builder::unwind_method_chain(expr);
            for (method, args, _) in chain {
                if method == "set_request_items" || method == "request_items" {
                    self.calls.entry(key).or_default().request =
                        args.first().and_then(|arg| name(arg));
                }
            }
        }
    }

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
