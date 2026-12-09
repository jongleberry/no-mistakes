use super::type_identity::object_type_identity;
use no_mistakes_postgres_sql::{idents::ident_key, SchemaState};
use sqlparser::ast::{
    ArgMode, ArrayElemTypeDef, CreateFunctionBody, DataType, Expr, FunctionBehavior,
    FunctionReturnType, Ident, ObjectName, ObjectNamePart, Statement, Value,
};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

pub(super) struct FunctionDefinition<'a> {
    definition: &'a str,
    schema: &'a str,
    state: &'a SchemaState,
    observed: bool,
}

impl<'a> FunctionDefinition<'a> {
    pub(super) fn migration(definition: &'a str, schema: &'a str, state: &'a SchemaState) -> Self {
        Self {
            definition,
            schema,
            state,
            observed: false,
        }
    }

    pub(super) fn observed(definition: &'a str, schema: &'a str, state: &'a SchemaState) -> Self {
        Self {
            definition,
            schema,
            state,
            observed: true,
        }
    }
}

impl PartialEq for FunctionDefinition<'_> {
    fn eq(&self, other: &Self) -> bool {
        canonical_definition(self) == canonical_definition(other)
    }
}

impl serde::Serialize for FunctionDefinition<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.definition)
    }
}

fn canonical_definition(input: &FunctionDefinition) -> String {
    let definition = input.definition;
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
    normalize_signature_types(function, input);
    if function.behavior == Some(FunctionBehavior::Volatile) {
        function.behavior = None;
    }
    normalize_body(function.function_body.as_mut());
    function.or_replace = false;
    function.if_not_exists = false;
    function.to_string()
}

fn normalize_signature_types(
    function: &mut sqlparser::ast::CreateFunction,
    input: &FunctionDefinition,
) {
    let observed_path;
    let search_path = if input.observed {
        observed_path = vec!["pg_catalog".to_string(), input.schema.to_string()];
        &observed_path
    } else {
        &input.state.search_path
    };
    if let Some(args) = function.args.as_mut() {
        for arg in args {
            if arg.mode == Some(ArgMode::In) {
                arg.mode = None;
            }
            if let Some(name) = arg.name.as_mut() {
                normalize_ident(name);
            }
            normalize_type(&mut arg.data_type, input.schema, input.state, search_path);
        }
    }
    match function.return_type.as_mut() {
        Some(FunctionReturnType::DataType(data_type))
        | Some(FunctionReturnType::SetOf(data_type)) => {
            normalize_type(data_type, input.schema, input.state, search_path)
        }
        _ => {}
    }
}

fn normalize_type(
    data_type: &mut DataType,
    schema: &str,
    state: &SchemaState,
    search_path: &[String],
) {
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
            let parts = name
                .0
                .iter()
                .filter_map(|part| part.as_ident().map(ident_key))
                .collect::<Vec<_>>();
            if let Some((owner, type_name)) = object_type_identity(&parts, state, search_path) {
                *name = ObjectName(vec![
                    ObjectNamePart::Identifier(Ident::new(owner)),
                    ObjectNamePart::Identifier(Ident::new(type_name)),
                ]);
            } else {
                strip_schema(name, schema);
            }
        }
        DataType::Array(ArrayElemTypeDef::AngleBracket(inner))
        | DataType::Array(ArrayElemTypeDef::SquareBracket(inner, _))
        | DataType::Array(ArrayElemTypeDef::Parenthesis(inner))
        | DataType::Array(ArrayElemTypeDef::ParenthesisNotNull(inner))
        | DataType::Array(ArrayElemTypeDef::Qualified(inner, _)) => {
            normalize_type(inner, schema, state, search_path)
        }
        DataType::Table(Some(columns)) => {
            for column in columns {
                normalize_type(&mut column.data_type, schema, state, search_path);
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
