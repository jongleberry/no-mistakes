use super::chain_root;
use crate::embedded::walk::closed_values::domains::derived::effects::{
    chain_has_effects, chain_reaches_receiver,
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{ArrayExpressionElement, Expression, Statement};
use oxc_span::SourceType;
use std::path::Path;

fn with_spread<T>(source: &str, inspect: impl FnOnce(&Expression<'_>) -> T) -> T {
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(
        Path::new("chains.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("expected declaration");
    };
    let Some(Expression::ArrayExpression(array)) = &declaration.declarations[0].init else {
        panic!("expected array initializer");
    };
    let ArrayExpressionElement::SpreadElement(spread) = &array.elements[0] else {
        panic!("expected spread");
    };
    inspect(&spread.argument)
}

fn root(source: &str) -> Option<String> {
    with_spread(source, |spread| {
        chain_root(spread).map(|root| root.name.to_string())
    })
}

fn effects(source: &str) -> (bool, bool) {
    with_spread(source, |spread| {
        (chain_has_effects(spread), chain_reaches_receiver(spread))
    })
}

fn spread_source(chain: &str) -> String {
    format!("const OUT = [...{chain}];")
}

#[test]
fn chain_root_accepts_copying_chains_and_in_place_links_on_copies() {
    for chain in [
        "ROWS.map((row) => row)",
        "ROWS.filter((row) => row.live).flatMap((row) => [row]).slice(0, 10)",
        "ROWS.map((row) => row).reverse()",
        "ROWS.map((row) => row).sort().filter((row) => row.live)",
        "ROWS.slice().concat(OTHER).sort().reverse()",
    ] {
        assert_eq!(
            root(&spread_source(chain)).as_deref(),
            Some("ROWS"),
            "{chain}"
        );
    }
}

#[test]
fn chain_root_rejects_writes_to_the_root_and_non_chains() {
    for chain in [
        "ROWS.reverse()",
        "ROWS.sort()",
        "ROWS.fill('x')",
        "ROWS.map((row) => row).sort((a, b) => 1)",
        "ROWS.values.map((row) => row)",
        "make()()",
        "ROWS",
    ] {
        assert_eq!(root(&spread_source(chain)), None, "{chain}");
    }
}

#[test]
fn pure_copying_callbacks_have_no_effects_or_receiver_access() {
    assert_eq!(
        effects(&spread_source(
            "ROWS.map((row) => row.table).filter((row) => row.live).slice(0, 2).concat(OTHER).reverse()",
        )),
        (false, false)
    );
}

#[test]
fn effectful_callbacks_are_detected() {
    for chain in [
        "ROWS.map(function (row) { return row; })",
        "ROWS.map(async (row) => row)",
        "ROWS.map((row) => row, 1)",
        "ROWS.map((row) => (row.table = 'x'))",
        "ROWS.map((row) => row.count++)",
        "ROWS.map((row) => save(row))",
        "ROWS.map((row) => new Thing(row))",
        "ROWS.map((row) => tag`${row}`)",
        "ROWS.map((row) => delete row.table)",
    ] {
        assert!(effects(&spread_source(chain)).0, "{chain}");
    }
}

#[test]
fn callbacks_with_receiver_parameters_or_non_arrows_reach_the_receiver() {
    for chain in [
        "ROWS.map((row, index, receiver) => row)",
        "ROWS.map((row, ...rest) => row)",
        "ROWS.map(function (row) { return row; })",
        "make()()",
    ] {
        assert!(effects(&spread_source(chain)).1, "{chain}");
    }
}
