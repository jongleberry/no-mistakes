use super::super::super::super::consumers;
use super::{Body, Expr};
use ruff_python_ast::ExprCall;

impl<'ast> Body<'ast> {
    pub(super) fn adapter_inputs(&self, call: &'ast ExprCall, name: &str) -> Option<&'ast [Expr]> {
        if self.assigned.contains(name) {
            return None;
        }
        consumers::adapter_inputs(name, call)
    }

    pub(super) fn call(&mut self, call: &'ast ExprCall) {
        if let Expr::Name(n) = call.func.as_ref() {
            self.calls.insert(n.id.to_string());
        }
        if let Expr::Attribute(a) = call.func.as_ref() {
            if matches!(
                a.attr.as_str(),
                "append"
                    | "extend"
                    | "insert"
                    | "remove"
                    | "clear"
                    | "pop"
                    | "reverse"
                    | "sort"
                    | "update"
                    | "__setitem__"
                    | "__delitem__"
                    | "__next__"
            ) {
                self.process(&a.value, true);
            }
        }
        if matches!(call.func.as_ref(), Expr::Name(n) if self.adapter_inputs(call, &n.id).is_some())
        {
            return;
        }
        for arg in call
            .arguments
            .args
            .iter()
            .chain(call.arguments.keywords.iter().map(|kw| &kw.value))
        {
            self.read(arg);
        }
    }
}
