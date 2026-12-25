use super::flow::name;
use syn::{Block, Expr, Pat, Stmt};

fn simple(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(_) | Expr::Path(_) => true,
        Expr::Field(field) => simple(&field.base),
        Expr::MethodCall(call) => {
            call.args.is_empty()
                && matches!(
                    call.method.to_string().as_str(),
                    "clone"
                        | "cloned"
                        | "unprocessed_items"
                        | "unprocessed_keys"
                        | "last_evaluated_key"
                )
                && simple(&call.receiver)
        }
        _ => false,
    }
}

pub(super) fn untyped(pat: &Pat) -> &Pat {
    match pat {
        Pat::Type(typed) => &typed.pat,
        pat => pat,
    }
}

// In particular, let-else can break before the request is assigned.
pub(super) fn direct_target(body: &Block) -> Option<String> {
    for stmt in &body.stmts {
        match stmt {
            Stmt::Local(local)
                if matches!(untyped(&local.pat), Pat::Ident(_))
                    && local
                        .init
                        .as_ref()
                        .is_some_and(|init| init.diverge.is_none() && simple(&init.expr)) => {}
            Stmt::Expr(Expr::Assign(assign), _) => return name(&assign.left),
            _ => return None,
        }
    }
    None
}

pub(super) fn nonempty(expr: &Expr) -> Option<bool> {
    let integer = |e: &Expr| {
        let Expr::Lit(l) = e else { return None };
        let syn::Lit::Int(value) = &l.lit else {
            return None;
        };
        value.base10_parse::<u64>().ok()
    };
    match expr {
        Expr::Array(a) => Some(!a.elems.is_empty()),
        Expr::Range(r) => {
            let lo = integer(r.start.as_deref()?)?;
            let hi = integer(r.end.as_deref()?)?;
            Some(if matches!(r.limits, syn::RangeLimits::Closed(_)) {
                lo <= hi
            } else {
                lo < hi
            })
        }
        _ => None,
    }
}

impl super::RustCollector<'_> {
    pub(super) fn with_loop(&mut self, span: proc_macro2::Span, walk_fn: impl FnOnce(&mut Self)) {
        self.loop_depth += 1;
        let prev = self.loop_key;
        let prev_ret = self.in_return_position;
        self.in_return_position = false;
        self.loop_key = Some(span.byte_range().start);
        self.fn_bodies.push((span.start().line, span.end().line));
        walk_fn(self);
        self.fn_bodies.pop();
        self.loop_depth -= 1;
        self.loop_key = prev;
        self.in_return_position = prev_ret;
    }
}
