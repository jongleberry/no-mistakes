use super::{array_values_by_element, expression_values, Ctx, Val, Vals};
use crate::fx::fx_map;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

fn text(value: &str) -> Val {
    Val::Str(value.to_string())
}

fn object(fields: &[(&str, Val)]) -> Val {
    Val::Obj(
        fields
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    )
}

fn deps(entries: &[(&str, Vec<Val>)]) -> Vals {
    let mut vals = fx_map();
    for (name, values) in entries {
        vals.insert((*name).to_string(), values.clone());
    }
    vals
}

fn row(table: &str) -> Val {
    object(&[
        ("table", text(table)),
        ("kind", text("public")),
        ("live", Val::Bool(true)),
        ("pages", Val::Num(2.0)),
    ])
}

fn evaluate(source: &str, vals: &Vals) -> Result<Vec<Val>, String> {
    evaluate_parse(source, vals, true)
}

fn evaluate_lenient(source: &str, vals: &Vals) -> Result<Vec<Val>, String> {
    evaluate_parse(source, vals, false)
}

fn evaluate_parse(source: &str, vals: &Vals, valid: bool) -> Result<Vec<Val>, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs().with_typescript(true)).parse();
    if valid {
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    }
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("expected declaration");
    };
    let initializer = declaration.declarations[0]
        .init
        .as_ref()
        .expect("expected initializer");
    expression_values(initializer, &Ctx::new(vals, source))
}

fn element_shares(source: &str, vals: &Vals) -> (Result<Vec<Val>, String>, Vec<bool>) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs().with_typescript(true)).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("expected declaration");
    };
    let initializer = declaration.declarations[0]
        .init
        .as_ref()
        .expect("expected initializer");
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(initializer) else {
        panic!("expected array initializer");
    };
    let mut shares = Vec::new();
    let values = array_values_by_element(array, &Ctx::new(vals, source), &mut shares);
    (values, shares)
}

fn error(source: &str, vals: &Vals) -> String {
    evaluate(source, vals).expect_err("derivation should fail")
}

#[path = "derived_arrays_tests/errors_tests.rs"]
mod errors;
#[path = "derived_arrays_tests/operators_tests.rs"]
mod operators;
#[path = "derived_arrays_tests/positive_tests.rs"]
mod positive;
#[path = "derived_arrays_tests/shapes_tests.rs"]
mod shapes;
