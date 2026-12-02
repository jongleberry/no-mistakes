use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArguments};

pub(crate) fn named_argument_labels(function: &Function) -> impl Iterator<Item = &Expr> {
    [&function.parameters, &function.args]
        .into_iter()
        .filter_map(|args| match args {
            FunctionArguments::List(list) => Some(&list.args),
            _ => None,
        })
        .flatten()
        .filter_map(|arg| match arg {
            FunctionArg::ExprNamed {
                name: name @ Expr::Identifier(_),
                ..
            } => Some(name),
            _ => None,
        })
}
