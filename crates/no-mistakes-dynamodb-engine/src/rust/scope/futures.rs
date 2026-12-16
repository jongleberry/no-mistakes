use super::branches::Bindings;
use super::RustCollector;
use syn::{visit::Visit, Expr};

fn operand(mut expr: &Expr) -> &Expr {
    loop {
        expr = match expr {
            Expr::Call(call) if call.args.len() == 1 && is_box_pin(&call.func) => &call.args[0],
            Expr::Paren(p) => &p.expr,
            Expr::Group(g) => &g.expr,
            _ => return expr,
        };
    }
}

fn is_box_pin(func: &Expr) -> bool {
    let Expr::Path(path) = func else { return false };
    let mut parts = path.path.segments.iter().rev().map(|s| &s.ident);
    parts.next().is_some_and(|id| id == "pin")
        && parts.next().is_some_and(|id| id == "Box")
        && match parts.next() {
            None => true,
            Some(id) => {
                id == "boxed"
                    && parts
                        .next()
                        .is_some_and(|root| root == "std" || root == "alloc")
                    && parts.next().is_none()
            }
        }
}

impl RustCollector<'_> {
    pub(in crate::rust) fn start_return_scope(&mut self) {
        self.push_block_scopes();
        self.local_builder_scopes
            .last_mut()
            .expect("return scope")
            .returns = Some(Vec::new());
    }

    // Visit the body once for findings. Captured assignments take effect
    // at the await site, inside whichever branch actually polls the future.
    pub(in crate::rust) fn future_writes(&mut self, init: &Expr) -> Option<Bindings> {
        match operand(init) {
            Expr::Async(body) => {
                self.start_return_scope();
                self.visit_block(&body.block);
                let scope = self.local_builder_scopes.last_mut().expect("async scope");
                let returns = scope.returns.take().expect("async returns");
                let mut joined = self.take_branch();
                for path in returns {
                    self.push_block_scopes();
                    self.join_builder_branches(joined, path);
                    joined = self.take_branch();
                }
                Some(joined)
            }
            Expr::Path(path) => {
                let name = path.path.get_ident()?.to_string();
                let scope = self
                    .local_builder_scopes
                    .iter()
                    .rev()
                    .find(|s| s.locals.contains_key(&name))?;
                scope.futures.get(&name).cloned()
            }
            _ => None,
        }
    }

    pub(in crate::rust) fn bind_future(&mut self, name: String, writes: Bindings) {
        self.local_builder_scopes
            .last_mut()
            .expect("binding scope")
            .futures
            .insert(name, writes);
    }
}
