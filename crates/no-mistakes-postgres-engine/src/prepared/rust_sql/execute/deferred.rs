//! A callback may run unless its only use is disposal.
use super::{place, scope, Flow};
use syn::{visit::Visit, Expr, Stmt};

pub(super) fn unused<'a>(flow: &Flow, stmt: &'a Stmt, rest: &[Stmt]) -> Option<&'a syn::Local> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let init = local.init.as_ref()?;
    if !matches!(
        place::peel_paren(&init.expr),
        Expr::Async(_) | Expr::Closure(_)
    ) {
        return None;
    }
    let name = scope::pat_ident(&local.pat)?;
    let mut usage = Usage { name, used: false };
    for next in rest {
        if discarded(flow, next, name) {
            break;
        }
        usage.visit_stmt(next);
        if usage.used {
            return None;
        }
    }
    Some(local)
}

fn discarded(flow: &Flow, stmt: &Stmt, name: &syn::Ident) -> bool {
    let Stmt::Expr(Expr::Call(call), _) = stmt else {
        return false;
    };
    is_drop(flow, call)
        && call.args.len() == 1
        && matches!(place::peel_paren(&call.args[0]), Expr::Path(path) if path.path.is_ident(name))
}

struct Usage<'a> {
    name: &'a syn::Ident,
    used: bool,
}

impl<'ast> Visit<'ast> for Usage<'_> {
    fn visit_expr_path(&mut self, path: &'ast syn::ExprPath) {
        self.used |= path.path.is_ident(self.name);
    }

    fn visit_macro(&mut self, _: &'ast syn::Macro) {
        // Expansion can invoke or forward the binding.
        self.used = true;
    }
}

pub(super) fn is_drop(flow: &Flow<'_>, call: &syn::ExprCall) -> bool {
    let Some(path) = crate::prepared::rust_sql::callee::path(&call.func) else {
        return false;
    };
    let Some(name) = path.get_ident() else {
        return false;
    };
    name == "drop"
        && !flow.locals.iter().any(|scope| scope.shadows("drop"))
        && crate::prepared::rust_sql::resolve(&flow.bindings, &flow.locals, path, false).is_none()
}

pub(super) fn drops_future(statement: &Stmt) -> bool {
    let Stmt::Expr(Expr::Call(call), _) = statement else {
        return false;
    };
    crate::prepared::rust_sql::callee::path(&call.func).is_some_and(|path| path.is_ident("drop"))
        && call.args.len() == 1
        && matches!(place::peel_paren(&call.args[0]), Expr::Async(_))
}
