use no_mistakes_postgres_sql::{SchemaFunction, SchemaState};
use sqlparser::ast::{
    CreateFunctionBody, Expr, FunctionBehavior, Ident, ObjectName, ObjectNamePart, Statement, Value,
};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

mod signature;

pub(super) struct FunctionDefinition<'a> {
    definition: &'a str,
    schema: &'a str,
    state: &'a SchemaState,
    signature_type_identities: Option<&'a [Option<(String, String)>]>,
    observed: bool,
}

impl<'a> FunctionDefinition<'a> {
    pub(super) fn migration(
        definition: &'a str,
        schema: &'a str,
        function: &'a SchemaFunction,
        state: &'a SchemaState,
    ) -> Self {
        Self {
            definition,
            schema,
            state,
            signature_type_identities: Some(function.signature_type_identities()),
            observed: false,
        }
    }

    pub(super) fn observed(definition: &'a str, schema: &'a str, state: &'a SchemaState) -> Self {
        Self {
            definition,
            schema,
            state,
            signature_type_identities: None,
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
    signature::normalize_signature_types(function, input);
    if function.behavior == Some(FunctionBehavior::Volatile) {
        function.behavior = None;
    }
    normalize_body(function.function_body.as_mut());
    function.or_replace = false;
    function.if_not_exists = false;
    function.to_string()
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

#[cfg(test)]
mod coverage_tests;
