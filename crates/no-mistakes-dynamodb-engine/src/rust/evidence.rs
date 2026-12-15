use crate::control_flow_shared::Response;
use rustc_hash::FxHashMap;
use syn::visit::{self, Visit};
use syn::{Expr, Pat, Stmt};

type Site = (usize, usize);

// Associate member reads with the binding initialized by this exact send.
#[derive(Default)]
pub(super) struct Evidence {
    bindings: FxHashMap<String, Site>,
    pub responses: FxHashMap<Site, Response>,
}

fn send_site(expr: &Expr) -> Option<Site> {
    match expr {
        Expr::Await(a) => send_site(&a.base),
        Expr::Try(t) => send_site(&t.expr),
        Expr::MethodCall(m) if m.method == "send" => Some(site(&m.method)),
        Expr::MethodCall(m) if m.method == "unwrap" || m.method == "expect" => {
            send_site(&m.receiver)
        }
        _ => None,
    }
}

pub(super) fn site(id: &syn::Ident) -> Site {
    let start = id.span().start();
    (start.line, start.column)
}

impl Evidence {
    fn response(&mut self, e: &Expr) -> Option<&mut Response> {
        let Expr::Path(p) = e else { return None };
        self.responses
            .get_mut(self.bindings.get(&p.path.get_ident()?.to_string())?)
    }
    fn returned(&mut self, e: &Expr) {
        if let Expr::Call(c) = e {
            if matches!(&*c.func,Expr::Path(p) if p.path.is_ident("Ok")) {
                if let Some(arg) = c.args.first() {
                    self.returned(arg)
                }
            }
        }
        if let Some(r) = self.response(e) {
            r.returned = true;
        }
    }
}

impl<'ast> Visit<'ast> for Evidence {
    fn visit_block(&mut self, b: &'ast syn::Block) {
        let prev = self.bindings.clone();
        visit::visit_block(self, b);
        if let Some(Stmt::Expr(e, None)) = b.stmts.last() {
            self.returned(e)
        }
        self.bindings = prev;
    }
    fn visit_local(&mut self, l: &'ast syn::Local) {
        visit::visit_local(self, l);
        let Pat::Ident(id) = &l.pat else { return };
        let name = id.ident.to_string();
        self.bindings.remove(&name);
        if let Some(key) = l.init.as_ref().and_then(|i| send_site(&i.expr)) {
            self.bindings.insert(name, key);
            self.responses.entry(key).or_default();
        }
    }
    fn visit_expr_return(&mut self, r: &'ast syn::ExprReturn) {
        if let Some(e) = &r.expr {
            self.returned(e)
        }
        visit::visit_expr_return(self, r);
    }
    fn visit_expr_method_call(&mut self, m: &'ast syn::ExprMethodCall) {
        if let Some(r) = self.response(&m.receiver) {
            match m.method.to_string().as_str() {
                "items" => r.items = true,
                "last_evaluated_key" => r.token = true,
                "unprocessed_items" | "unprocessed_keys" => r.unprocessed = true,
                _ => {}
            }
        }
        visit::visit_expr_method_call(self, m);
    }
}
