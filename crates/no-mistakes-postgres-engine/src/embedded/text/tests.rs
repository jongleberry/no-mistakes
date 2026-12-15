use super::{executed_query_text, sql_text};
use oxc_allocator::Allocator;
use oxc_ast::ast::Expression;
use oxc_span::SourceType;
use std::collections::HashMap;
use std::path::Path;

fn parse_expr(source: &str) -> (Allocator, String) {
    (Allocator::default(), format!("const value = {source};"))
}

fn first_init<'a>(program: &'a oxc_ast::ast::Program<'a>) -> &'a Expression<'a> {
    match &program.body[0] {
        oxc_ast::ast::Statement::VariableDeclaration(declaration) => {
            declaration.declarations[0].init.as_ref().expect("init")
        }
        _ => panic!("expected variable"),
    }
}

#[test]
fn sql_text_and_executed_query_text_helpers() {
    let allocator = Allocator::default();
    let source = "const a = 'SELECT 1'; const b = `x${y}`; const c = n;";
    let parsed = no_mistakes_ts_facts::ast::parse(
        Path::new("helpers.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    let mut inits = Vec::new();
    for statement in &parsed.program.body {
        if let oxc_ast::ast::Statement::VariableDeclaration(declaration) = statement {
            inits.push(declaration.declarations[0].init.as_ref().unwrap());
        }
    }
    assert_eq!(sql_text(inits[0]).as_deref(), Some("SELECT 1"));
    assert_eq!(sql_text(inits[1]).as_deref(), Some("xsql_placeholder_1"));
    assert!(sql_text(inits[2]).is_none());
    let mut bindings = HashMap::new();
    bindings.insert("n".to_string(), "SELECT bound".to_string());
    assert_eq!(
        executed_query_text(inits[2], &bindings).as_deref(),
        Some("SELECT bound")
    );
    assert_eq!(
        executed_query_text(inits[0], &bindings).as_deref(),
        Some("SELECT 1")
    );
    assert!(executed_query_text(inits[2], &HashMap::new()).is_none());
}

#[test]
fn query_text_lookup_does_not_certify_calls_properties_or_non_string_values() {
    let path = super::super::tests::fixture("query-text-unknown-expression.ts");
    let source = super::super::tests::read_fixture("query-text-unknown-expression.ts");
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, SourceType::ts());
    let mut bindings = HashMap::new();
    bindings.insert("buildSql".into(), "SELECT 1".into());
    bindings.insert("object".into(), "SELECT 2".into());
    for statement in &parsed.program.body {
        if let oxc_ast::ast::Statement::VariableDeclaration(declaration) = statement {
            let expression = declaration.declarations[0].init.as_ref().unwrap();
            assert!(executed_query_text(expression, &bindings).is_none());
        }
    }
}

#[test]
fn parse_expr_helper_keeps_allocator_alive() {
    let (allocator, source) = parse_expr("'x'");
    let parsed =
        no_mistakes_ts_facts::ast::parse(Path::new("e.ts"), &allocator, &source, SourceType::ts());
    assert!(sql_text(first_init(&parsed.program)).is_some());
}
