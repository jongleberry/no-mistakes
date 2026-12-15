use sqlparser::ast::{
    CastKind, DataType, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Ident, ObjectName,
    ObjectNamePart, SelectItemQualifiedWildcardKind,
};

pub enum QualifiedWildcardTarget<'a> {
    ObjectName(&'a ObjectName),
    ParenthesizedIdent(&'a Ident),
    StaticCast {
        expr: &'a Expr,
        type_name: &'a ObjectName,
    },
    FixedRow(&'a Expr),
    OtherExpr(&'a Expr),
}

pub fn classify_qualified_wildcard(
    kind: &SelectItemQualifiedWildcardKind,
) -> QualifiedWildcardTarget<'_> {
    match kind {
        SelectItemQualifiedWildcardKind::ObjectName(name) => {
            QualifiedWildcardTarget::ObjectName(name)
        }
        SelectItemQualifiedWildcardKind::Expr(expr) => {
            let (inner, nested) = unwrap_nested(expr);
            if nested {
                if let Expr::Identifier(ident) = inner {
                    return QualifiedWildcardTarget::ParenthesizedIdent(ident);
                }
            }
            if is_fixed_width_row_constructor(inner) {
                return QualifiedWildcardTarget::FixedRow(expr);
            }
            if let Expr::Cast {
                kind: CastKind::Cast | CastKind::DoubleColon,
                expr: cast_inner,
                data_type: DataType::Custom(type_name, modifiers),
                format: None,
                ..
            } = inner
            {
                if modifiers.is_empty() {
                    return QualifiedWildcardTarget::StaticCast {
                        expr: cast_inner,
                        type_name,
                    };
                }
            }
            QualifiedWildcardTarget::OtherExpr(expr)
        }
    }
}

fn unwrap_nested(mut expr: &Expr) -> (&Expr, bool) {
    let mut nested = false;
    while let Expr::Nested(inner) = expr {
        nested = true;
        expr = inner;
    }
    (expr, nested)
}

fn is_fixed_width_row_constructor(expr: &Expr) -> bool {
    match expr {
        Expr::Tuple(items) => !items.iter().any(has_wildcard_expr),
        Expr::Function(func) => {
            let is_row_name = func.name.0.len() == 1
                && matches!(
                    &func.name.0[0],
                    ObjectNamePart::Identifier(id)
                        if id.quote_style.is_none() && id.value.eq_ignore_ascii_case("row")
                );
            if !is_row_name
                || func.over.is_some()
                || func.filter.is_some()
                || !func.within_group.is_empty()
            {
                return false;
            }
            let FunctionArguments::List(list) = &func.args else {
                return false;
            };
            list.duplicate_treatment.is_none()
                && list.clauses.is_empty()
                && list.args.iter().all(|arg| {
                    matches!(
                        arg,
                        FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) if !has_wildcard_expr(e)
                    )
                })
        }
        _ => false,
    }
}

fn has_wildcard_expr(expr: &Expr) -> bool {
    let (inner, _) = unwrap_nested(expr);
    matches!(inner, Expr::Wildcard(_) | Expr::QualifiedWildcard(..))
}

#[cfg(test)]
mod tests;
