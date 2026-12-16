use super::branches::Bindings;
use super::RustCollector;
use syn::Expr;

pub(super) fn operand(mut expr: &Expr) -> &Expr {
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

#[derive(Clone)]
pub(in crate::rust) struct Effects {
    pub(in crate::rust) success: Option<Bindings>,
    pub(in crate::rust) errors: Vec<Bindings>,
}

#[derive(Clone, Copy, PartialEq)]
enum Completion {
    Success,
    Error,
    Either,
}

fn completion(expr: Option<&Expr>) -> Completion {
    let Some(expr) = expr else {
        return Completion::Success;
    };
    let value = operand(expr);
    let func = match value {
        Expr::Call(call) => &*call.func,
        other => other,
    };
    if let Expr::Path(path) = func {
        if let Some(last) = path.path.segments.last() {
            if last.ident == "None" || last.ident == "Err" {
                return Completion::Error;
            }
            if matches!(value, Expr::Call(_)) && (last.ident == "Ok" || last.ident == "Some") {
                return Completion::Success;
            }
        }
    }
    // An opaque Result or Option may complete through either channel.
    Completion::Either
}

impl RustCollector<'_> {
    pub(in crate::rust) fn record_return(&mut self, expr: Option<&Expr>) {
        if self.stopped() {
            return;
        }
        let kind = completion(expr);
        if kind != Completion::Success {
            self.record_exit(None, true);
        }
        if kind != Completion::Error {
            self.record_exit(None, false);
        }
    }

    fn join_writes(&mut self, first: Option<Bindings>, path: Bindings) -> Bindings {
        let Some(first) = first else { return path };
        self.push_block_scopes();
        self.join_builder_branches(first, path);
        self.take_branch()
    }

    pub(in crate::rust) fn start_return_scope(&mut self) {
        self.push_block_scopes();
        self.local_builder_scopes
            .last_mut()
            .expect("return scope")
            .returns = Some(Vec::new());
    }

    // Visit the body once for findings. Captured assignments take effect
    // at the await site, inside whichever branch actually polls the future.
    pub(in crate::rust) fn future_writes(&mut self, init: &Expr) -> Option<Effects> {
        match operand(init) {
            Expr::Async(body) => {
                self.start_return_scope();
                self.visit_completion_block(&body.block);
                let scope = self.local_builder_scopes.last_mut().expect("async scope");
                let returns = scope.returns.take().expect("async returns");
                self.take_branch();
                let mut success = None;
                let mut errors = Vec::new();
                for (residual, path) in returns {
                    if residual {
                        errors.push(path);
                    } else {
                        success = Some(self.join_writes(success, path));
                    }
                }
                Some(Effects { success, errors })
            }
            Expr::Path(path) => {
                let name = path.path.get_ident()?.to_string();
                self.value_at(self.builder_key(&name)?).future
            }
            _ => None,
        }
    }

    pub(in crate::rust) fn apply_await(&mut self, expr: &Expr, propagate: bool) -> bool {
        let Expr::Await(node) = operand(expr) else {
            return false;
        };
        let Some(Effects {
            mut success,
            errors,
        }) = self.future_writes(&node.base)
        else {
            return false;
        };
        for path in errors {
            if propagate {
                self.push_block_scopes();
                for (name, entry) in path {
                    self.write_value(name, entry);
                }
                self.record_exit(None, true);
                self.take_branch();
            } else {
                success = Some(self.join_writes(success, path));
            }
        }
        if success.is_none() {
            self.stop_path();
        }
        for (name, entry) in success.into_iter().flatten() {
            self.write_value(name, entry);
        }
        true
    }

    pub(in crate::rust) fn bind_future(&mut self, name: String, writes: Effects) {
        if let Some(key) = self.builder_key(&name) {
            self.write_value(
                key,
                super::branches::Value {
                    builder: None,
                    future: Some(writes),
                },
            );
        }
    }

    pub(super) fn join_futures(
        &mut self,
        a: Option<Effects>,
        b: Option<Effects>,
    ) -> Option<Effects> {
        let (mut a, mut b) = match (a, b) {
            (None, None) => return None,
            (Some(a), Some(b)) => (a, b),
            (Some(one), None) | (None, Some(one)) => (
                one,
                Effects {
                    success: Some(Bindings::default()),
                    // An opaque future can also propagate an error before later writes.
                    errors: vec![Bindings::default()],
                },
            ),
        };
        if let Some(path) = b.success {
            a.success = Some(self.join_writes(a.success, path));
        }
        a.errors.append(&mut b.errors);
        Some(a)
    }
}
