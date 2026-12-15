use super::super::*;
use super::has_dynamic_member;
use crate::extract::extract_import_facts_from_program_with_source_and_demands;
use crate::extract::ImportKind;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn static_member_alternatives_and_top_level_runtime_loads_are_extracted() {
    let source = r#"
await import("./eager.mjs");
require("./cjs.cjs");
declare const cond: boolean;
if (cond) { await import("./cond.mjs"); }
try { await import("./try.mjs"); } catch {}
void import("./unawaited.mjs");
function use(value: unknown) { void value; }
declare function make(): { cb: () => void };
const fallback = { cb: () => {} };
use((cond ? make() : fallback).cb);
use((cond ? make() : fallback)["cb"]);
const bound = cond ? make() : fallback;
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs().with_typescript(true)).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert!(!parsed.program.body.iter().any(|stmt| matches!(
        stmt,
        Statement::ExpressionStatement(expr) if has_dynamic_member(&expr.expression, Projection::Escape)
    )));
    let dyn_parsed = Parser::new(&allocator, "obj[key]", SourceType::mjs()).parse();
    let Statement::ExpressionStatement(dyn_stmt) = &dyn_parsed.program.body[0] else {
        panic!("expected expression statement");
    };
    assert!(matches!(
        dyn_stmt.expression,
        Expression::ComputedMemberExpression(_)
    ));
    assert!(has_dynamic_member(
        &dyn_stmt.expression,
        Projection::Invocation
    ));
    let facts = extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    );
    let loads: Vec<(&str, ImportKind)> = facts
        .value_flow
        .callbacks
        .top_level_runtime_loads
        .iter()
        .map(|(spec, kind, _)| (spec.as_str(), *kind))
        .collect();
    assert_eq!(
        loads,
        vec![
            ("./eager.mjs", ImportKind::Dynamic),
            ("./cjs.cjs", ImportKind::Require),
        ]
    );
    for needle in [
        "use((cond ? make() : fallback).cb)",
        r#"use((cond ? make() : fallback)["cb"])"#,
    ] {
        let start = source.find(needle).unwrap() as u32;
        let expr = facts
            .value_flow
            .callbacks
            .arguments
            .iter()
            .find(|((call_start, _, slot), _)| *call_start == start && *slot == 0)
            .unwrap_or_else(|| panic!("missing callback projection for {needle}"))
            .1;
        let ValueExpression::Member(base, prop) = expr else {
            panic!("{needle} should keep member projection");
        };
        assert_eq!(prop, "cb");
        assert!(matches!(base.as_ref(), ValueExpression::Either(..)));
    }
    assert!(facts
        .value_flow
        .callbacks
        .bindings
        .values()
        .any(|map| map.contains_key("bound")));
}
