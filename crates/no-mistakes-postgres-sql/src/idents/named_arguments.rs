use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArguments, TableFactor};

pub(crate) fn named_argument_labels(function: &Function) -> impl Iterator<Item = &Expr> {
    [&function.parameters, &function.args]
        .into_iter()
        .filter_map(|args| match args {
            FunctionArguments::List(list) => Some(list.args.as_slice()),
            _ => None,
        })
        .flatten()
        .filter_map(expr_named_label)
}

pub(crate) fn table_factor_named_argument_labels(
    factor: &TableFactor,
) -> impl Iterator<Item = &Expr> {
    let args = match factor {
        TableFactor::Table {
            args: Some(args), ..
        } => Some(args.args.as_slice()),
        TableFactor::Function { args, .. } => Some(args.as_slice()),
        _ => None,
    };
    args.into_iter().flatten().filter_map(expr_named_label)
}

fn expr_named_label(arg: &FunctionArg) -> Option<&Expr> {
    match arg {
        FunctionArg::ExprNamed {
            name: name @ Expr::Identifier(_),
            ..
        } => Some(name),
        _ => None,
    }
}
