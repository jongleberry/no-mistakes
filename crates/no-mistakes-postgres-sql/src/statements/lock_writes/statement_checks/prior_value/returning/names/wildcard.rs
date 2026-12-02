use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName, ObjectNamePart, SelectItem,
    SelectItemQualifiedWildcardKind,
};

pub(in super::super) fn item(item: &SelectItem, alias: &str) -> bool {
    matches!(item, SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::ObjectName(name), _)
        if owner(name, alias))
}

pub(in super::super) fn expression(expr: &Expr, alias: &str) -> bool {
    match unwrap_expr(expr) {
        Expr::QualifiedWildcard(name, _) => owner(name, alias),
        Expr::Function(function) => {
            [&function.parameters, &function.args]
                .into_iter()
                .any(|args| {
                    let FunctionArguments::List(args) = args else {
                        return false;
                    };
                    args.args.iter().any(|arg| {
                let arg = match arg {
                    FunctionArg::Named { arg, .. } | FunctionArg::ExprNamed { arg, .. }
                    | FunctionArg::Unnamed(arg) => arg,
                };
                matches!(arg, FunctionArgExpr::QualifiedWildcard(name) if owner(name, alias))
            })
                })
        }
        _ => false,
    }
}

fn owner(name: &ObjectName, alias: &str) -> bool {
    matches!(name.0.as_slice(), [ObjectNamePart::Identifier(name)] if ident_key(name) == alias)
}
