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
        "interpolated-name-log.config.ts",
        "assign-stmt-log.config.ts",
        "direct-call-log.config.ts",
        "array-spread-elem-log.config.ts",
        "object-spread-log.config.ts",
        "computed-key-log.config.ts",
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}

#[test]
fn local_function_names_collects_nested_declarations() {
    use super::local_function_names;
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
}
