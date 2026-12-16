use super::branches::Bindings;
use super::RustCollector;
use syn::{visit::Visit, Expr};

fn operand(mut expr: &Expr) -> &Expr {
    loop {
        expr = match expr {
            Expr::Paren(p) => &p.expr,
            Expr::Group(g) => &g.expr,
            _ => return expr,
        };
    }
}

impl RustCollector<'_> {
    // Visit the body once for findings. Captured assignments take effect
    // at the await site, inside whichever branch actually polls the future.
    pub(in crate::rust) fn future_writes(&mut self, init: &Expr) -> Option<Bindings> {
        match operand(init) {
            Expr::Async(body) => {
                self.push_block_scopes();
                self.visit_block(&body.block);
                Some(self.take_branch())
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
