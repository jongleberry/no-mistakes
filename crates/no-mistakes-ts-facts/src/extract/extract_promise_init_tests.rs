use super::*;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn promise_resolve_writes_are_extracted() {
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
