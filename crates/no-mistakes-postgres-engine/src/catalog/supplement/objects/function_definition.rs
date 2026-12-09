use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{
    ArgMode, ArrayElemTypeDef, CreateFunctionBody, DataType, Expr, FunctionBehavior,
    FunctionReturnType, Ident, ObjectName, ObjectNamePart, Statement, Value,
};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

pub(super) struct FunctionDefinition<'a>(pub(super) &'a str, pub(super) &'a str);

impl PartialEq for FunctionDefinition<'_> {
    fn eq(&self, other: &Self) -> bool {
        canonical_definition(self.0, self.1) == canonical_definition(other.0, other.1)
    }
}

impl serde::Serialize for FunctionDefinition<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

fn canonical_definition(definition: &str, schema: &str) -> String {
    let dialect = PostgreSqlDialect {};
    let Ok(mut statements) = Parser::parse_sql(&dialect, definition) else {
        return definition.trim().to_string();
    };
    if statements.len() != 1 {
        return definition.trim().to_string();
    }
    let Some(Statement::CreateFunction(function)) = statements.first_mut() else {
        return definition.trim().to_string();
    };
    function.name = ObjectName(vec![]);
    if let Some(language) = function.language.as_mut() {
        normalize_ident(language);
    }
    normalize_signature_types(function, schema);
    if function.behavior == Some(FunctionBehavior::Volatile) {
        function.behavior = None;
    }
    normalize_body(function.function_body.as_mut());
    function.or_replace = false;
    function.if_not_exists = false;
    function.to_string()
}

fn normalize_signature_types(function: &mut sqlparser::ast::CreateFunction, schema: &str) {
    if let Some(args) = function.args.as_mut() {
        for arg in args {
            if arg.mode == Some(ArgMode::In) {
                arg.mode = None;
            }
            if let Some(name) = arg.name.as_mut() {
                normalize_ident(name);
            }
            normalize_type(&mut arg.data_type, schema);
        }
    }
    match function.return_type.as_mut() {
        Some(FunctionReturnType::DataType(data_type))
        | Some(FunctionReturnType::SetOf(data_type)) => normalize_type(data_type, schema),
        _ => {}
    }
}

fn normalize_type(data_type: &mut DataType, schema: &str) {
    match data_type {
        DataType::Int2(length) => *data_type = DataType::SmallInt(*length),
        DataType::Int(length) | DataType::Int4(length) => *data_type = DataType::Integer(*length),
        DataType::Int8(length) => *data_type = DataType::BigInt(*length),
        DataType::Bool => *data_type = DataType::Boolean,
        _ => {}
    }
    match data_type {
        DataType::Custom(name, _) => {
            normalize_object_name(name);
            strip_schema(name, schema);
        }
        DataType::Array(ArrayElemTypeDef::AngleBracket(inner))
        | DataType::Array(ArrayElemTypeDef::SquareBracket(inner, _))
        | DataType::Array(ArrayElemTypeDef::Parenthesis(inner))
        | DataType::Array(ArrayElemTypeDef::ParenthesisNotNull(inner))
        | DataType::Array(ArrayElemTypeDef::Qualified(inner, _)) => normalize_type(inner, schema),
        DataType::Table(Some(columns)) => {
            for column in columns {
                normalize_type(&mut column.data_type, schema);
            }
        }
        _ => {}
    }
}

fn normalize_object_name(name: &mut ObjectName) {
    for part in &mut name.0 {
        if let ObjectNamePart::Identifier(ident) = part {
            normalize_ident(ident);
        }
    }
}

fn normalize_ident(ident: &mut Ident) {
    if ident.quote_style.is_none() {
        ident.value = ident.value.to_ascii_lowercase();
    }
}

fn strip_schema(name: &mut ObjectName, schema: &str) {
    if name.0.len() > 1
        && name
            .0
            .first()
            .and_then(|part| part.as_ident())
            .is_some_and(|part| ident_key(part) == schema)
    {
        name.0.remove(0);
    }
}

fn normalize_body(body: Option<&mut CreateFunctionBody>) {
    let Some(body) = body else { return };
    let expression = match body {
        CreateFunctionBody::AsBeforeOptions { body, .. } => Some(body),
        CreateFunctionBody::AsAfterOptions(body)
        | CreateFunctionBody::Return(body)
        | CreateFunctionBody::AsReturnExpr(body) => Some(body),
        _ => None,
    };
    if let Some(Expr::Value(value)) = expression {
        if let Value::DollarQuotedString(quoted) = &mut value.value {
            value.value = Value::SingleQuotedString(std::mem::take(&mut quoted.value));
        }
    }
}
