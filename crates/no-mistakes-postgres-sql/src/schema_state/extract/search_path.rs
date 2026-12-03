use super::{ident_parts, qualified_name};
use crate::idents::ident_key;
use crate::order_by_ascending;
use crate::schema::index_column_name;
use crate::schema_state::events::{SqlSchemaCreateIndex, SqlSchemaEventKind, SqlSchemaIndexKeyDef};
use sqlparser::ast::{
    ContextModifier, CreateIndex, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, IndexType,
    Reset, SelectItem, Set, SetExpr, Statement, Value,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

pub(super) fn extract(statement: &Statement) -> Option<SqlSchemaEventKind> {
    match statement {
        Statement::Set(Set::SingleAssignment {
            variable,
            scope,
            values,
            ..
        }) if is_search_path(variable) => {
            if matches!(values.as_slice(), [Expr::Identifier(ident)]
                if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("default"))
            {
                return Some(SqlSchemaEventKind::SearchPath {
                    schemas: Vec::new(),
                    default: true,
                    local: *scope == Some(ContextModifier::Local),
                });
            }
            let schemas = values.iter().flat_map(extract_schema_expr).collect();
            Some(SqlSchemaEventKind::SearchPath {
                schemas,
                default: false,
                local: *scope == Some(ContextModifier::Local),
            })
        }
        Statement::Reset(reset)
            if matches!(&reset.reset, Reset::ALL)
                || matches!(&reset.reset, Reset::ConfigurationParameter(name) if is_search_path(name)) =>
        {
            Some(SqlSchemaEventKind::SearchPath {
                schemas: Vec::new(),
                default: true,
                local: false,
            })
        }
        Statement::Query(query) => extract_set_config_search_path(query),
        _ => None,
    }
}

fn is_search_path(name: &sqlparser::ast::ObjectName) -> bool {
    let parts = ident_parts(name);
    matches!(parts.as_slice(), [name] if name.eq_ignore_ascii_case("search_path"))
}

fn extract_schema_expr(expr: &Expr) -> Vec<String> {
    match expr {
        Expr::Identifier(ident) => vec![ident_key(ident)],
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(text) | Value::DoubleQuotedString(text) => {
                parse_search_path_list(text)
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn extract_set_config_search_path(query: &sqlparser::ast::Query) -> Option<SqlSchemaEventKind> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }] =
        select.projection.as_slice()
    else {
        return None;
    };
    let Expr::Function(function) = crate::idents::unwrap_expr(expr) else {
        return None;
    };
    let fn_parts = ident_parts(&function.name);
    let is_set_config = match fn_parts.as_slice() {
        [name] => name == "set_config",
        [schema, name] => schema == "pg_catalog" && name == "set_config",
        _ => false,
    };
    if !is_set_config {
        return None;
    }
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    let setting = string_arg(list.args.first()?)?;
    if !setting.eq_ignore_ascii_case("search_path") {
        return None;
    }
    let value = string_arg(list.args.get(1)?)?;
    let local = list.args.get(2).and_then(bool_arg).unwrap_or(false);
    Some(SqlSchemaEventKind::SearchPath {
        schemas: parse_search_path_list(&value),
        default: false,
        local,
    })
}

fn string_arg(arg: &FunctionArg) -> Option<String> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match &value.value {
            Value::SingleQuotedString(s)
            | Value::DollarQuotedString(sqlparser::ast::DollarQuotedString { value: s, .. }) => {
                Some(s.clone())
            }
            _ => None,
        },
        _ => None,
    }
}

fn bool_arg(arg: &FunctionArg) -> Option<bool> {
    let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
        return None;
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Value(value) => match value.value {
            Value::Boolean(b) => Some(b),
            _ => None,
        },
        _ => None,
    }
}

fn parse_search_path_list(value: &str) -> Vec<String> {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, value).tokenize() else {
        return Vec::new();
    };
    tokens
        .into_iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(if word.quote_style.is_some() {
                word.value
            } else {
                word.value.to_ascii_lowercase()
            }),
            _ => None,
        })
        .collect()
}

pub(super) fn extract_create_index(index: &CreateIndex) -> Option<SqlSchemaCreateIndex> {
    let table = qualified_name(&index.table_name)?;
    let keys = index
        .columns
        .iter()
        .map(|col| SqlSchemaIndexKeyDef {
            column: index_column_name(col),
            expression: col.column.expr.to_string(),
            opclass: col
                .operator_class
                .as_ref()
                .map(|op| ident_parts(op).join(".")),
            descending: order_by_ascending(&col.column.options) == Some(false),
            nulls_first: col.column.options.nulls_first.unwrap_or(false),
        })
        .collect();
    let access_method = match index.using.as_ref() {
        None | Some(IndexType::BTree) => "btree".to_string(),
        Some(IndexType::Hash) => "hash".to_string(),
        Some(other) => other.to_string().to_ascii_lowercase(),
    };
    Some(SqlSchemaCreateIndex {
        name: index.name.as_ref().and_then(qualified_name),
        table,
        unique: index.unique,
        access_method,
        keys,
        include_columns: index.include.iter().map(ident_key).collect(),
        predicate: index.predicate.as_ref().map(ToString::to_string),
        definition: index.to_string(),
        if_not_exists: index.if_not_exists,
    })
}
