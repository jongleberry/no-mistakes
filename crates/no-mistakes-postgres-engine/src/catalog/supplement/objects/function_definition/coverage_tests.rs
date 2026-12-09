use super::{
    canonical_definition, normalize_body, normalize_ident, normalize_object_name,
    FunctionDefinition,
};
use no_mistakes_postgres_sql::SchemaState;
use sqlparser::ast::{
    ArrayElemTypeDef, CreateFunctionBody, DataType, DollarQuotedString, Expr, Ident, ObjectName,
    ObjectNamePart, SetExpr, Statement, Value,
};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

fn custom_type(parts: &[&str]) -> DataType {
    DataType::Custom(
        ObjectName(
            parts
                .iter()
                .map(|part| ObjectNamePart::Identifier(Ident::new(*part)))
                .collect(),
        ),
        Vec::new(),
    )
}

fn create_function(sql: &str) -> sqlparser::ast::CreateFunction {
    let mut statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let Statement::CreateFunction(function) = statements.remove(0) else {
        panic!("expected CREATE FUNCTION");
    };
    function
}

fn dollar_expression() -> Expr {
    Expr::Value(
        Value::DollarQuotedString(DollarQuotedString {
            value: "SELECT 1".to_string(),
            tag: Some("function".to_string()),
        })
        .with_empty_span(),
    )
}

#[test]
fn unparsed_multiple_and_nonfunction_definitions_compare_as_trimmed_text() {
    let state = SchemaState::default();
    for definition in ["CREATE FUNCTION broken (", "SELECT 1; SELECT 2", "SELECT 1"] {
        let input = FunctionDefinition::observed(definition, "public", &state);
        assert_eq!(canonical_definition(&input), definition.trim());
    }
}

#[test]
fn valid_definitions_normalize_language_names_before_comparison() {
    let state = SchemaState::default();
    let input = FunctionDefinition::observed(
        "CREATE FUNCTION public.named_language() RETURNS integer LANGUAGE SQL AS $$ SELECT 1 $$;",
        "public",
        &state,
    );
    let normalized = canonical_definition(&input);
    assert!(normalized.contains("LANGUAGE sql"), "{normalized}");
}

#[test]
fn identifier_normalization_lowercases_only_unquoted_parts() {
    let mut name = ObjectName(vec![
        ObjectNamePart::Identifier(Ident::new("MiXeD")),
        ObjectNamePart::Identifier(Ident::with_quote('"', "KeepCase")),
    ]);
    normalize_object_name(&mut name);
    let mut parts = name.0.iter().filter_map(|part| part.as_ident());
    assert_eq!(parts.next().unwrap().value, "mixed");
    assert_eq!(parts.next().unwrap().value, "KeepCase");

    let mut ident = Ident::new("LANGUAGE");
    normalize_ident(&mut ident);
    assert_eq!(ident.value, "language");
}

#[test]
fn dollar_quoted_bodies_normalize_in_every_expression_body_position() {
    let expression = dollar_expression();
    let mut bodies = [
        CreateFunctionBody::AsBeforeOptions {
            body: expression.clone(),
            link_symbol: None,
        },
        CreateFunctionBody::AsAfterOptions(expression.clone()),
        CreateFunctionBody::Return(expression.clone()),
        CreateFunctionBody::AsReturnExpr(expression),
    ];
    for body in &mut bodies {
        normalize_body(Some(body));
    }
    for body in bodies {
        let expression = match body {
            CreateFunctionBody::AsBeforeOptions { body, .. }
            | CreateFunctionBody::AsAfterOptions(body)
            | CreateFunctionBody::Return(body)
            | CreateFunctionBody::AsReturnExpr(body) => body,
            _ => panic!("unexpected body variant"),
        };
        let Expr::Value(value) = expression else {
            panic!("expected value body");
        };
        assert!(matches!(value.value, Value::SingleQuotedString(_)));
    }

    let mut parsed = Parser::parse_sql(&PostgreSqlDialect {}, "SELECT 1").unwrap();
    let Statement::Query(query) = parsed.remove(0) else {
        panic!("expected query");
    };
    let SetExpr::Select(select) = *query.body else {
        panic!("expected select");
    };
    let mut select_body = CreateFunctionBody::AsReturnSelect(*select);
    normalize_body(Some(&mut select_body));
    assert!(matches!(select_body, CreateFunctionBody::AsReturnSelect(_)));
}

#[test]
fn unresolved_signature_types_strip_the_function_schema_recursively() {
    let state = SchemaState::default();
    let input = FunctionDefinition::observed("", "public", &state);
    let mut function = create_function(
        "CREATE FUNCTION public.unknown_types(MIXED public.missing_type) RETURNS TABLE(state public.missing_type, rows bigint) LANGUAGE sql AS $$ SELECT 1 $$;",
    );
    super::signature::normalize_signature_types(&mut function, &input);
    let normalized = function.to_string();
    assert!(normalized.contains("mixed missing_type"), "{normalized}");
    assert!(normalized.contains("state missing_type"), "{normalized}");

    let mut array_function =
        create_function("CREATE FUNCTION public.array_type(values integer) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;");
    let argument = &mut array_function.args.as_mut().unwrap()[0];
    argument.data_type = DataType::Array(ArrayElemTypeDef::SquareBracket(
        Box::new(custom_type(&["public", "missing_type"])),
        None,
    ));
    super::signature::normalize_signature_types(&mut array_function, &input);
    let normalized = array_function.to_string();
    assert!(normalized.contains("missing_type[]"), "{normalized}");

    let mut without_return = create_function(
        "CREATE FUNCTION public.no_return() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;",
    );
    without_return.return_type = None;
    super::signature::normalize_signature_types(&mut without_return, &input);
    assert!(without_return.return_type.is_none());
}
