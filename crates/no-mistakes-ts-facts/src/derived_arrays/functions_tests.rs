use super::{Function, Functions};
use crate::derived_arrays::{expression_values, Ctx, Val, Vals};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

/// Runs `['id', 'label'].map(name => CALL)` with `f` from the first statement.
fn mapped(function: &str, call: &str) -> Result<Vec<Val>, String> {
    let source = format!("{function};\n['id', 'label'].map(name => {call});");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let [first, .., Statement::ExpressionStatement(chain)] = parsed.program.body.as_slice() else {
        panic!("expected a function and a chain");
    };
    let read = match first {
        Statement::FunctionDeclaration(function) => Function::declared(function),
        Statement::VariableDeclaration(constant) => match &constant.declarations[0].init {
            Some(Expression::ArrowFunctionExpression(arrow)) => Function::arrow(arrow),
            _ => panic!("expected an arrow function"),
        },
        _ => panic!("expected a function"),
    };
    let functions: Functions<'_> = read.map(|read| ("f", read)).into_iter().collect();
    let vals = Vals::default();
    let ctx = Ctx::new(&vals, &source).with_functions(Some(&functions));
    expression_values(&chain.expression, &ctx)
}

fn texts(values: [&str; 2]) -> Result<Vec<Val>, String> {
    Ok(values.map(|text| Val::Str(text.to_string())).to_vec())
}

#[test]
fn a_function_that_reads_only_its_parameters_is_run() {
    for (function, call, expected) in [
        (
            "function f(n: string) { return `w.${n}` }",
            "f(name)",
            ["w.id", "w.label"],
        ),
        (
            "const f = (n: string) => `w.${n}`",
            "f(name)",
            ["w.id", "w.label"],
        ),
        (
            "const f = (n: string) => { return n }",
            "f(name)",
            ["id", "label"],
        ),
        (
            "const f = (a, n) => `${a}.${n}`",
            "f('w', name)",
            ["w.id", "w.label"],
        ),
        (
            "const f = n => `(${n})`",
            "f(f(name))",
            ["((id))", "((label))"],
        ),
        (
            "const f = n => n === 'id' ? 'x' : n",
            "f(name)",
            ["x", "label"],
        ),
        (
            "const f = n => !(n !== 'id') && true ? 'x' : n",
            "f(name)",
            ["x", "label"],
        ),
        (
            "const f = row => row.key",
            "f({ key: name })",
            ["id", "label"],
        ),
    ] {
        assert_eq!(mapped(function, call), texts(expected), "{function} {call}");
    }
}

#[test]
fn any_other_function_is_not_run() {
    for function in [
        "async function f(n) { return n }",
        "function* f(n) { return n }",
        "const f = async n => n",
        "function f(n) { return }",
        "function f(n) { log(n); return n }",
        "const f = n => g(n)",
        "const f = n => n.trim()",
        "const f = n => n + suffix",
        "const f = n => (n = 'x')",
        "const f = n => typeof n",
        "const f = n => n < 'x'",
        "const f = (n = 'x') => n",
        "const f = (...n) => n",
        "const f = ({ n }) => n",
    ] {
        let why = mapped(function, "f(name)").expect_err(function);
        assert!(why.contains("it calls a function"), "{function}: {why}");
    }
}

#[test]
fn a_call_that_does_not_fit_the_function_stays_open() {
    for (call, reason) in [
        ("f()", "other arguments than it declares"),
        ("f(name, name)", "other arguments than it declares"),
        ("f?.(name)", "not a closed value"),
        ("f(...name)", "it spreads an argument"),
        ("f(unknown)", "it reads `unknown`"),
    ] {
        let why = mapped("const f = n => `w.${n}`", call).expect_err(call);
        assert!(why.contains(reason), "{call}: {why}");
    }
}

#[test]
fn nested_calls_cannot_grow_a_text_without_a_limit() {
    let call = format!("{}name{}", "f(".repeat(13), ")".repeat(13));
    let why = mapped("const f = n => `${n}${n}`", &call).expect_err("too long");
    assert!(why.contains("longer than 256 bytes"), "{why}");
}
