use crate::idents::{function_arg_expr, ident_key, object_name_ident, unwrap_expr};
use sqlparser::ast::{
    ArrayElemTypeDef, DataType, Expr, FunctionArg, ObjectName, ObjectNamePart, TableAlias,
    TableFactor, Value,
};

pub(super) fn scalar_factor_columns(factor: &TableFactor) -> Option<Vec<String>> {
    let (column, ordinality, alias) = match factor {
        TableFactor::Table {
            name,
            args: Some(args),
            with_ordinality,
            alias,
            ..
        } => (
            scalar_call_column(name, &args.args, alias.as_ref())?,
            *with_ordinality,
            alias.as_ref(),
        ),
        TableFactor::Function {
            name,
            args,
            with_ordinality,
            alias,
            ..
        } => (
            scalar_call_column(name, args, alias.as_ref())?,
            *with_ordinality,
            alias.as_ref(),
        ),
        TableFactor::UNNEST {
            array_exprs,
            with_offset: false,
            with_ordinality,
            alias,
            ..
        } => {
            let [array] = array_exprs.as_slice() else {
                return None;
            };
            if !scalar_array(array) {
                return None;
            }
            (
                alias
                    .as_ref()
                    .map_or_else(|| "unnest".into(), |alias| ident_key(&alias.name)),
                *with_ordinality,
                alias.as_ref(),
            )
        }
        _ => return None,
    };
    let mut columns = vec![column];
    if ordinality {
        columns.push("ordinality".into());
    }
    if let Some(alias) = alias {
        for (column, alias) in columns.iter_mut().zip(&alias.columns) {
            *column = ident_key(&alias.name);
        }
    }
    Some(columns)
}

pub(super) fn could_expose_unnest_alias(factor: &TableFactor) -> bool {
    let is_builtin = |name: &ObjectName| {
        object_name_ident(name).is_some_and(|name| ident_key(name) == "unnest")
            && scalar_column(name, None).is_some()
    };
    match factor {
        TableFactor::Table {
            name,
            args: Some(args),
            ..
        } => args.args.len() == 1 && is_builtin(name),
        TableFactor::Function { name, args, .. } => args.len() == 1 && is_builtin(name),
        TableFactor::UNNEST { array_exprs, .. } => array_exprs.len() == 1,
        _ => false,
    }
}

fn scalar_call_column(
    name: &ObjectName,
    args: &[FunctionArg],
    alias: Option<&TableAlias>,
) -> Option<String> {
    let function = object_name_ident(name)?;
    if ident_key(function) == "unnest"
        && !matches!(args, [arg] if function_arg_expr(arg).is_some_and(scalar_array))
    {
        return None;
    }
    scalar_column(name, alias)
}

/// Scalar built-ins use their declared OUT name, or otherwise the alias/function name.
/// Functions with unspecified record layouts remain unknown.
pub(super) fn scalar_column(name: &ObjectName, alias: Option<&TableAlias>) -> Option<String> {
    let function = match name.0.as_slice() {
        [ObjectNamePart::Identifier(function)] => function,
        [ObjectNamePart::Identifier(schema), ObjectNamePart::Identifier(function)]
            if ident_key(schema) == "pg_catalog" =>
        {
            function
        }
        _ => return None,
    };
    let function = ident_key(function);
    if ![
        "generate_series",
        "generate_subscripts",
        "unnest",
        "json_array_elements",
        "json_array_elements_text",
        "jsonb_array_elements",
        "jsonb_array_elements_text",
        "json_object_keys",
        "jsonb_object_keys",
        "jsonb_path_query",
        "jsonb_path_query_tz",
        "string_to_table",
        "regexp_split_to_table",
        "regexp_matches",
    ]
    .contains(&function.as_str())
    {
        return None;
    }
    let declared = matches!(
        function.as_str(),
        "json_array_elements"
            | "json_array_elements_text"
            | "jsonb_array_elements"
            | "jsonb_array_elements_text"
    );
    Some(if declared {
        "value".to_string()
    } else {
        alias
            .map(|alias| ident_key(&alias.name))
            .unwrap_or(function)
    })
}

pub(super) fn scalar_array(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Cast {
            data_type: DataType::Array(array),
            ..
        } => scalar_type(array),
        Expr::Array(array) => array.elem.iter().all(|expr| match unwrap_expr(expr) {
            Expr::Value(value) => !matches!(value.value, Value::Placeholder(_)),
            Expr::Array(_) => scalar_array(expr),
            _ => false,
        }),
        _ => false,
    }
}
fn scalar_type(array: &ArrayElemTypeDef) -> bool {
    match array {
        ArrayElemTypeDef::SquareBracket(data_type, _)
        | ArrayElemTypeDef::Qualified(data_type, _) => match &**data_type {
            DataType::Array(array) => scalar_type(array),
            DataType::Custom(_, _) | DataType::Struct(_, _) | DataType::Tuple(_) => false,
            _ => true,
        },
        _ => false,
    }
}
