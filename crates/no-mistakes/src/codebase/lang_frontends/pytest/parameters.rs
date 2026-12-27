use super::names::Names;
use ruff_python_ast::Expr;

impl Names {
    pub(super) fn direct_monkeypatch(&self, expr: &Expr) -> bool {
        elements(expr).iter().any(|mark| {
            let Some(call) = self.mark(".parametrize", mark) else {
                return false;
            };
            let args = &call.arguments;
            args.find_argument_value("argnames", 0)
                .is_some_and(names_monkeypatch)
                && !args
                    .find_argument_value("indirect", 2)
                    .is_some_and(|arg| match arg {
                        Expr::BooleanLiteral(flag) => flag.value,
                        other => names_monkeypatch(other),
                    })
        })
    }
}

fn names_monkeypatch(expr: &Expr) -> bool {
    elements(expr).iter().any(|item| {
        matches!(item, Expr::StringLiteral(s)
        if s.value.to_str().split(',').any(|name| name.trim() == "monkeypatch"))
    })
}

fn elements(expr: &Expr) -> &[Expr] {
    match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => std::slice::from_ref(expr),
    }
}
