use super::tests::route_fixture_source;
use super::*;
use oxc_parser::Parser;

#[test]
fn helper_env_merge_and_replace_dedupe_candidates() {
    let mut env = HashMap::from([("slug".to_string(), vec!["/a".to_string(), "/b".to_string()])]);
    merge_helper_env(
        &mut env,
        HashMap::from([("slug".to_string(), vec!["/b".to_string(), "/c".to_string()])]),
    );
    assert_eq!(
        env.get("slug").unwrap(),
        &vec!["/a".to_string(), "/b".to_string(), "/c".to_string()]
    );

    replace_helper_env_with_branches(
        &mut env,
        vec![
            HashMap::from([("id".to_string(), vec!["1".to_string()])]),
            HashMap::from([("id".to_string(), vec!["1".to_string(), "2".to_string()])]),
        ],
    );
    assert_eq!(
        env.get("id").unwrap(),
        &vec!["1".to_string(), "2".to_string()]
    );
    assert!(!env.contains_key("slug"));
}

fn with_route_fixture_var_init<T>(
    name: &str,
    index: usize,
    analyze: impl for<'a> FnOnce(&'a Expression<'a>, &'a Program<'a>) -> T,
) -> T {
    let allocator = Allocator::default();
    let source = route_fixture_source(name);
    let ret = Parser::new(&allocator, &source, SourceType::ts()).parse();
    let Statement::VariableDeclaration(var_decl) = &ret.program.body[index] else {
        panic!("expected variable declaration");
    };
    let expr = var_decl.declarations[0]
        .init
        .as_ref()
        .expect("expected initializer");
    analyze(expr, &ret.program)
}

#[test]
fn recognizes_optional_member_expressions_as_route_contexts() {
    with_route_fixture_var_init(
        "route-helper-optional-route-context.ts",
        1,
        |expr, program| {
            let mut bindings = collect_import_bindings(&program.body);
            collect_router_bindings_for_scope(&program.body, &mut bindings);
            assert!(callee_route_context_kind(expr, &bindings).is_some());
        },
    );
}

#[test]
fn recognizes_optional_call_expressions_as_route_contexts() {
    with_route_fixture_var_init(
        "route-helper-optional-route-context.ts",
        2,
        |expr, program| {
            let mut bindings = collect_import_bindings(&program.body);
            collect_router_bindings_for_scope(&program.body, &mut bindings);
            assert!(callee_route_context_kind(expr, &bindings).is_some());
        },
    );
}

#[test]
fn recognizes_optional_member_expressions_as_helper_callees() {
    with_route_fixture_var_init("route-helper-optional-helper-callee.ts", 0, |expr, _| {
        assert_eq!(
            route_helper_callee_name_from_callee(expr),
            Some("links.entityHref".to_string())
        );
    });
}

#[test]
fn recognizes_optional_call_expressions_as_helper_callees() {
    with_route_fixture_var_init("route-helper-optional-helper-callee.ts", 1, |expr, _| {
        assert_eq!(
            route_helper_callee_name_from_callee(expr),
            Some("links.entityHref".to_string())
        );
    });
}

#[test]
fn extracts_route_refs_from_existing_program() {
    let allocator = Allocator::default();
    let source = route_fixture_source("route-helper-program-route.ts");
    let ret = Parser::new(&allocator, &source, SourceType::ts()).parse();
    let refs = extract_route_refs_from_program(&ret.program, &source, "program.ts");

    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].pattern, "/program-route");
}
