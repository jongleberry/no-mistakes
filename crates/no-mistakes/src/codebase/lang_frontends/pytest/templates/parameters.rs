use super::{Loader, Paths};
use ruff_python_ast::Expr;

impl Loader<'_> {
    pub(super) fn parametrize(
        &mut self,
        decorators: &[ruff_python_ast::Decorator],
        parameters: &mut Paths,
    ) {
        for decorator in decorators {
            let Expr::Call(call) = &decorator.expression else {
                continue;
            };
            if !self.named(&call.func, "pytest.mark.parametrize") {
                continue;
            }
            let (Some(names), Some(values)) = (
                call.arguments.find_argument("argnames", 0),
                call.arguments.find_argument("argvalues", 1),
            ) else {
                continue;
            };
            let names: Vec<_> = match names.value() {
                Expr::StringLiteral(s) => s.value.to_str().split(',').map(str::trim).collect(),
                value => elements(value)
                    .iter()
                    .filter_map(|item| match item {
                        Expr::StringLiteral(s) => Some(s.value.to_str()),
                        _ => None,
                    })
                    .collect(),
            };
            for row in elements(values.value()) {
                let fields = match row {
                    Expr::Call(param) if self.named(&param.func, "pytest.param") => {
                        param.arguments.args.as_ref()
                    }
                    _ if names.len() == 1 => std::slice::from_ref(row),
                    _ => elements(row),
                };
                for (name, field) in names.iter().zip(fields) {
                    let indirect = call.arguments.find_keyword("indirect").is_some_and(|keyword| match &keyword.value {
                        Expr::BooleanLiteral(flag) => flag.value,
                        values => elements(values).iter().any(|value| matches!(value, Expr::StringLiteral(s) if s.value.to_str() == *name)),
                    });
                    let paths = self.paths_for(field);
                    let destination = if indirect {
                        &mut self.indirect
                    } else {
                        &mut *parameters
                    };
                    destination
                        .entry((*name).to_owned())
                        .or_default()
                        .extend(paths);
                }
            }
        }
    }
}

fn elements(expr: &Expr) -> &[Expr] {
    match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => std::slice::from_ref(expr),
    }
}
