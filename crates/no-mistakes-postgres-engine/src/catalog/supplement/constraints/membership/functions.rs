use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Function, FunctionArg, FunctionArgExpr, FunctionArguments};

pub(super) fn is_builtin_text_function(func: &Function) -> bool {
    let Some(name) = builtin_fn_name(func) else {
        return false;
    };
    matches!(
        name.as_str(),
        "lower"
            | "upper"
            | "initcap"
            | "btrim"
            | "ltrim"
            | "rtrim"
            | "trim"
            | "substring"
            | "substr"
            | "left"
            | "right"
            | "replace"
            | "regexp_replace"
            | "coalesce"
            | "nullif"
            | "concat"
            | "length"
            | "char_length"
            | "character_length"
            | "octet_length"
            | "bit_length"
            | "strpos"
            | "position"
    )
}

pub(super) fn is_string_function<'a>(
    func: &Function,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    let Some(name) = builtin_fn_name(func) else {
        return false;
    };
    let returns_string = matches!(
        name.as_str(),
        "lower"
            | "upper"
            | "initcap"
            | "btrim"
            | "ltrim"
            | "rtrim"
            | "trim"
            | "substring"
            | "substr"
            | "left"
            | "right"
            | "replace"
            | "regexp_replace"
            | "coalesce"
            | "nullif"
            | "concat"
    );
    if !returns_string {
        return false;
    }
    let FunctionArguments::List(list) = &func.args else {
        return false;
    };
    list.args.iter().any(|arg| match arg {
        FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) => {
            super::casts::is_matching_string_expr(e, column_type)
        }
        _ => false,
    })
}

fn builtin_fn_name(func: &Function) -> Option<String> {
    match func.name.0.as_slice() {
        [part] => part
            .as_ident()
            .map(|ident| ident.value.to_ascii_lowercase()),
        [schema, part]
            if schema
                .as_ident()
                .is_some_and(|ident| ident_key(ident) == "pg_catalog") =>
        {
            part.as_ident()
                .map(|ident| ident.value.to_ascii_lowercase())
        }
        _ => None,
    }
}
