use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, FunctionArguments};

pub(super) fn has_expanded_wildcard(expression: &Expr) -> bool {
    match expression {
        Expr::Tuple(items) => items
            .iter()
            .any(|item| matches!(item, Expr::QualifiedWildcard(..))),
        Expr::Function(function) => {
            let [name] = function.name.0.as_slice() else {
                return false;
            };
            let FunctionArguments::List(arguments) = &function.args else {
                return false;
            };
            name.as_ident().is_some_and(|name| {
                name.quote_style.is_none() && name.value.eq_ignore_ascii_case("row")
            }) && arguments.args.iter().any(|arg| {
                matches!(
                    arg,
                    FunctionArg::Unnamed(FunctionArgExpr::QualifiedWildcard(_))
                )
            })
        }
        _ => false,
    }
}
