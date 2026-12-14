use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::playwright_config::{load_selected, GraphProjects, UnresolvedProjects};
use std::path::Path;

fn fixture_root() -> std::path::PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-fresh-factory-literals/fixture"),
    )
}

#[test]
fn fresh_factory_literals_succeed_after_logging_while_refs_branches_and_mutations_stay_uncertain() {
    let root = fixture_root();
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let load = |file: &str| {
        load_selected(
            &root,
            &[file.into()],
            None,
            Some(&graph.sources),
            Some(&graph),
        )
    };

    for file in [
        "array-fresh-log.config.ts",
        "spread-fresh-log.config.ts",
        "spread-fresh-details.config.ts",
        "local-shadow-module-callee.config.ts",
        "same-name-local-binding.config.ts",
        "module-alias-local-shadow.config.ts",
    ] {
        let config = load(file).unwrap();
        assert_eq!(config.projects.len(), 1, "{file}");
        assert_eq!(config.projects[0].test_dir, "fresh", "{file}");
    }
    assert_eq!(
        load("spread-fresh-details.config.ts").unwrap().projects[0]
            .name
            .as_deref(),
        Some("fresh-1")
    );

    for file in [
        "array-ref-log.config.ts",
        "spread-ref-log.config.ts",
        "array-branch.config.ts",
        "spread-branch.config.ts",
        "array-mutation.config.ts",
        "spread-mutation.config.ts",
        "spread-absent-log.config.ts",
        "sibling-mutation.config.ts",
        "nested-shadow.config.ts",
        "recursive-nested-fn.config.ts",
        "interpolated-name-log.config.ts",
        "assign-stmt-log.config.ts",
        "direct-call-log.config.ts",
        "array-spread-elem-log.config.ts",
        "object-spread-log.config.ts",
        "computed-key-log.config.ts",
        "shadowed-recursive-param-arrow.config.ts",
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}

#[test]
fn local_function_names_collects_nested_declarations() {
    use super::{fresh_literal::references_local_name, local_function_names};
    use crate::integration_tests::test_config::shared;
    use oxc_allocator::Allocator;
    use oxc_ast::ast::Statement;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    let allocator = Allocator::default();
    let parsed = Parser::new(
        &allocator,
        "function factory() { function console() {} return []; }",
        SourceType::ts(),
    )
    .parse();
    let Statement::FunctionDeclaration(outer) = &parsed.program.body[0] else {
        panic!("expected outer function");
    };
    let names = local_function_names(outer.body.as_deref().unwrap());
    assert!(names.contains("console"));

    let hit_cases = [
        "const a = hidden(); return a;",
        "return [1, ...hidden];",
        "return [{ a: 1, [hidden()]: 2, ...hidden, m() {} }];",
        "return hidden?.();",
        "return obj?.[hidden];",
        "return flag ? hidden : 0;",
        "return flag && hidden;",
        "return 1 + hidden;",
        "return !hidden;",
        "return `${hidden}`;",
        "return (1, hidden);",
        "return new Box(hidden);",
        "return tag`${hidden}`;",
        "return await hidden;",
        "return obj?.nested.x;",
    ];
    for body_src in hit_cases {
        let full = format!("async function f() {{ function hidden() {{}} {body_src} }}");
        let parsed = Parser::new(&allocator, &full, SourceType::ts()).parse();
        let Statement::FunctionDeclaration(func) = &parsed.program.body[0] else {
            panic!("expected function");
        };
        let body = func.body.as_deref().unwrap();
        let local_fns = local_function_names(body);
        let body_bindings = shared::function_body_bindings(body);
        let Some(Statement::ReturnStatement(ret)) = body.statements.last() else {
            panic!("expected return");
        };
        let expected = !body_src.contains("obj?.nested.x");
        assert_eq!(
            references_local_name(ret.argument.as_ref().unwrap(), &body_bindings, &local_fns),
            expected,
            "{body_src}"
        );
    }
}

#[test]
fn nested_static_literal_closure_recovers_playwright_project() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-implicit-coercion/fixture"),
    );
    let snapshot = VisiblePathSnapshot::new(&root);
    let tsconfig = TsConfig::default();
    let graph = GraphProjects::new(&tsconfig, snapshot.source_store_for(&root));
    let config = load_selected(
        &root,
        &["nested-static-literal-closure.config.ts".into()],
        None,
        Some(&graph.sources),
        Some(&graph),
    )
    .unwrap();
    assert_eq!(config.projects.len(), 1);
    assert_eq!(config.projects[0].name.as_deref(), Some("browser"));
    assert_eq!(config.projects[0].test_dir, "browser");
}
