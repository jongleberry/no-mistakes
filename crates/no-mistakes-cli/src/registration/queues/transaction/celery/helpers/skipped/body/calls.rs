use super::consumers::{self, Consumption};
use super::{Body, Expr};

impl<'ast> Body<'ast> {
    pub(super) fn call(&mut self, call: &'ast ruff_python_ast::ExprCall) {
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
                self.capture(&a.value);
            }
        }
        if matches!(call.func.as_ref(), Expr::Name(n) if consumers::adapter_inputs(&n.id, call).is_some())
        {
            return;
        }
        let known = matches!(
            consumers::consumption(call, &Default::default()),
            Some(Consumption::Full | Consumption::Partial)
        );
        // Unknown calls can iterate a positional or keyword argument. A
        // reference to an ordinary task, however, does not rebind it.
        for (index, arg) in call
            .arguments
            .args
            .iter()
            .chain(call.arguments.keywords.iter().map(|kw| &kw.value))
            .enumerate()
        {
            match arg {
                Expr::Name(n) if !known || index != 0 => {
                    self.arguments.insert(n.id.to_string());
                }
                _ => self.capture(arg),
            }
        }
    }
}
