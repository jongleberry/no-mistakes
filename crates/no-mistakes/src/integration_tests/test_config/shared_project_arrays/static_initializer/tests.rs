use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::playwright_config::{load_selected, GraphProjects, UnresolvedProjects};
use std::path::Path;

fn fixture_root() -> std::path::PathBuf {
    normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-implicit-coercion/fixture"),
    )
}

#[test]
fn getters_and_implicit_coercions_are_uncertain_while_primitive_controls_stay_static() {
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

    for file in ["static-controls.config.ts", "node-process-import.config.ts"] {
        let static_ok = load(file).unwrap();
        assert_eq!(static_ok.projects.len(), 1, "{file}");
        assert_eq!(static_ok.projects[0].test_dir, "browser", "{file}");
    }

    for file in [
        "template-coercion.config.ts",
        "getter-in-guard.config.ts",
        "getter-in-option.config.ts",
        "getter-in-initializer.config.ts",
        "concat-coercion.config.ts",
        "arithmetic-coercion.config.ts",
        "unary-coercion.config.ts",
        "comparison-coercion.config.ts",
        "loose-equality-coercion.config.ts",
        "in-operator.config.ts",
        "instanceof-operator.config.ts",
        "template-in-guard.config.ts",
        "getter-spread-conditional.config.ts",
        "shadowed-process.config.ts",
        "outer-scope-shadow.config.ts",
        "self-referential-coercion.config.ts",
        "member-object-side-effect.config.ts",
        "imported-process-shim.config.ts",
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}

#[test]
fn is_static_initializer_handles_builtins_and_rejects_coercion() {
    use super::{is_static_initializer, ExprMap, Scope};
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    let allocator = Allocator::default();
    let static_expr = Parser::new(
        &allocator,
        "`${process.env.CI ?? 'local'}`",
        SourceType::ts(),
    )
    .parse_expression()
    .unwrap();
    let coercion_expr = Parser::new(
        &allocator,
        "`${{ valueOf() { return 1; } }}`",
        SourceType::ts(),
    )
    .parse_expression()
    .unwrap();
    let empty = ExprMap::new();
    let scope = Scope::new(&empty, &empty);
    assert!(is_static_initializer(&static_expr, scope));
    assert!(!is_static_initializer(&coercion_expr, scope));
}
