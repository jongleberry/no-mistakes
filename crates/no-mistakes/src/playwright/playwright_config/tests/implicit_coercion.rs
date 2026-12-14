use super::super::{load_selected, GraphProjects, UnresolvedProjects};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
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

    let static_ok = load("static-controls.config.ts").unwrap();
    assert_eq!(static_ok.projects.len(), 1);
    assert_eq!(static_ok.projects[0].test_dir, "browser");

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
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}
