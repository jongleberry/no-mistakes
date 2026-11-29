use super::{expr_callee, unwrap_parens, Expr, RustVisitor};
use syn::visit::Visit;

impl RustVisitor {
    pub(super) fn visit_method_call(&mut self, node: &syn::ExprMethodCall) {
        let method = node.method.to_string();
        let line = node.method.span().start().line as u32;
        if let Some(base) = expr_callee(&node.receiver) {
            self.record_call(&format!("{base}.{method}"), line);
        } else {
            self.visit_expr(&node.receiver);
            self.record_call(&format!("<expr>.{method}"), line);
        }
        let callback = super::super::iterators::rust_callback(&method);
        for (index, arg) in node.args.iter().enumerate() {
            if let (true, Expr::Closure(closure)) = (callback == Some(index), unwrap_parens(arg)) {
                self.record_closure_shadows(&closure.inputs);
                self.loop_stack.push("each");
                self.visit_expr(&closure.body);
                self.loop_stack.pop();
            } else {
                self.visit_expr(arg);
            }
        }
    }
}
