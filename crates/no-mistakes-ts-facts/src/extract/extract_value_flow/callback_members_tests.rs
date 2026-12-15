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

#[test]
fn literal_ternary_member_folding_and_promise_resolve_writes_are_extracted() {
    let source = r#"
function use(value: unknown) { void value; }
declare function make(): { cb: () => void };
declare const dynamicMap: Record<string, { cb: () => void }>;
declare const cond: boolean;
declare const key: string;
const clean = { cb: () => {} };
use((false ? make() : clean).cb);
use((true ? clean : make()).cb);
use((0 ? make() : clean)["cb"]);
use((0x0n ? make() : clean).cb);
use((1n ? clean : make()).cb);
use(("ok" ? clean : make()).cb);
use((null ? make() : clean).cb);
use((cond ? make() : clean).cb);
use((false ? dynamicMap[key] : clean).cb);
use((true ? dynamicMap[key] : clean).cb);
"#;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs().with_typescript(true)).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    );
    for needle in [
        "use((false ? make() : clean).cb)",
        "use((true ? clean : make()).cb)",
        r#"use((0 ? make() : clean)["cb"])"#,
        "use((0x0n ? make() : clean).cb)",
        "use((1n ? clean : make()).cb)",
        r#"use(("ok" ? clean : make()).cb)"#,
        "use((null ? make() : clean).cb)",
        "use((false ? dynamicMap[key] : clean).cb)",
    ] {
        let start = source.find(needle).unwrap() as u32;
        let expr = facts
            .value_flow
            .callbacks
            .arguments
            .iter()
            .find(|((call_start, _, slot), _)| *call_start == start && *slot == 0)
            .unwrap_or_else(|| panic!("missing folded member for {needle}"))
            .1;
        let ValueExpression::Member(base, prop) = expr else {
            panic!("{needle} should fold to Member(clean, cb): {expr:?}");
        };
        assert_eq!(prop, "cb");
        assert!(matches!(base.as_ref(), ValueExpression::Named { name, .. } if name == "clean"));
        assert!(!facts
            .value_flow
            .callbacks
            .dynamic_member_arguments
            .iter()
            .any(|(call_start, _, _)| *call_start == start));
    }
    let cond_start = source.find("use((cond ? make() : clean).cb)").unwrap() as u32;
    let cond_expr = facts
        .value_flow
        .callbacks
        .arguments
        .iter()
        .find(|((call_start, _, slot), _)| *call_start == cond_start && *slot == 0)
        .unwrap()
        .1;
    assert!(
        matches!(cond_expr, ValueExpression::Member(base, _) if matches!(base.as_ref(), ValueExpression::Either(..)))
    );
    let dyn_start = source
        .find("use((true ? dynamicMap[key] : clean).cb)")
        .unwrap() as u32;
    assert!(facts
        .value_flow
        .callbacks
        .invocation_arguments
        .iter()
        .any(|((call_start, _, slot), _)| *call_start == dyn_start && *slot == 0));

    let extract = |src: &str| {
        let alloc = Allocator::default();
        let p = Parser::new(&alloc, src, SourceType::mjs().with_typescript(true)).parse();
        assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
        extract_import_facts_from_program_with_source_and_demands(
            &p.program, src, false, false, true,
        )
        .value_flow
        .callbacks
        .promise_resolve
    };
    let pure_fn = extract(
        "import './x'; export type T = number; export const obj = { a: 1, b: [true, `ok`], m() {} }; export default class C { x = 1; static y = 's'; f() {} }; export function install() { Promise.resolve = () => null; }",
    );
    assert!(
        pure_fn.any
            && pure_fn.in_callable
            && !pure_fn.sync_top_level
            && !pure_fn.has_top_level_exec
    );

    let post_await = extract("await Promise.resolve(); Promise.resolve = () => null;");
    assert!(
        post_await.post_await_top_level
            && !post_await.sync_top_level
            && post_await.first_top_level_await.is_some()
    );

    let operand_sync = extract("await (Promise.resolve = () => null, Promise.resolve());");
    assert!(operand_sync.sync_top_level && !operand_sync.post_await_top_level);

    let for_await = extract("for await (const x of items) {} Promise.resolve = () => null;");
    assert!(for_await.post_await_top_level || for_await.first_top_level_await.is_some());

    let await_using = extract("await using h = getHandle(); export {};");
    assert!(await_using.has_top_level_exec && await_using.first_top_level_await.is_some());

    let impure_static = extract("class D { static { Promise.resolve = () => null; } }");
    assert!(impure_static.has_top_level_exec);
}
