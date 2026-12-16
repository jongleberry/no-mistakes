use super::RustCollector;
use syn::{visit::Visit, Expr};

impl RustCollector<'_> {
    pub(super) fn assign_future(&mut self, node: &syn::ExprAssign) -> bool {
        let Expr::Path(path) = &*node.left else {
            return false;
        };
        let Some(id) = path.path.get_ident() else {
            return false;
        };
        let Some(effects) = self.future_writes(&node.right) else {
            return false;
        };
        self.bind_future(id.to_string(), effects);
        true
    }

    pub(super) fn visit_control_boundary(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Try(node) => {
                if !self.apply_await(&node.expr, true) {
                    syn::visit::visit_expr_try(self, node);
                    self.record_exit(None, true);
                }
            }
            Expr::Break(node) => {
                syn::visit::visit_expr_break(self, node);
                self.record_exit(Some(node.label.as_ref()), false);
                self.stop_path();
            }
            Expr::Block(node) if node.label.is_some() => {
                self.begin_loop(node.label.as_ref(), true);
                self.visit_block(&node.block);
                self.finish_loop(false);
            }
            Expr::Continue(node) => {
                self.record_exit(Some(node.label.as_ref()), true);
                self.stop_path();
            }
            Expr::Async(node) => {
                // Creating a future does not guarantee it will be polled.
                self.start_return_scope();
                self.visit_block(&node.block);
                self.take_branch();
            }
            Expr::Await(_) => return self.apply_await(expr, false),
            _ => return false,
        }
        true
    }
}

// These standard macros cannot transfer control when their arguments
// contain only literals. Expressions may themselves break the loop.
pub(super) fn literal_output(node: &syn::Macro) -> bool {
    let mut segments = node.path.segments.iter();
    if !segments
        .next()
        .is_some_and(|s| s.ident == "std" || s.ident == "core")
    {
        return false;
    }
    let Some(name) = segments.next() else {
        return false;
    };
    segments.next().is_none()
        && matches!(
            name.ident.to_string().as_str(),
            "println" | "print" | "eprint" | "eprintln" | "dbg" | "format" | "format_args"
        )
        && node
            .parse_body_with(
                syn::punctuated::Punctuated::<syn::Lit, syn::Token![,]>::parse_terminated,
            )
            .is_ok()
}
