use super::names::Names;
use ruff_python_ast::Expr;

pub(super) fn patch_fixture(name: &str) -> bool {
    matches!(
        name,
        "monkeypatch"
            | "mocker"
            | "class_mocker"
            | "module_mocker"
            | "package_mocker"
            | "session_mocker"
    )
}

impl Names {
    pub(super) fn direct_params(&self, expr: &Expr) -> std::collections::BTreeSet<String> {
        let mut direct = std::collections::BTreeSet::new();
        for mark in elements(expr) {
            let Some(call) = self.mark(".parametrize", mark) else {
                continue;
            };
            let args = &call.arguments;
            let Some(names) = args.find_argument_value("argnames", 0) else {
                continue;
            };
            for name in strings(names).filter(|name| patch_fixture(name)) {
                if !args
                    .find_argument_value("indirect", 2)
                    .is_some_and(|arg| match arg {
                        Expr::BooleanLiteral(flag) => flag.value,
                        other => strings(other).any(|item| item == name),
                    })
                {
                    direct.insert(name.to_owned());
                }
            }
        }
        direct
    }
}

fn strings(expr: &Expr) -> impl Iterator<Item = &str> {
    elements(expr)
        .iter()
        .filter_map(|item| match item {
            Expr::StringLiteral(s) => Some(s.value.to_str()),
            _ => None,
        })
        .flat_map(|s| s.split(',').map(str::trim))
}

fn elements(expr: &Expr) -> &[Expr] {
    match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => std::slice::from_ref(expr),
    }
}
