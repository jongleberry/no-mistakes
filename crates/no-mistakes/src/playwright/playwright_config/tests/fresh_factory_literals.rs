use super::super::{load_selected, GraphProjects, UnresolvedProjects};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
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

    for file in [
        "array-ref-log.config.ts",
        "spread-ref-log.config.ts",
        "array-branch.config.ts",
        "spread-branch.config.ts",
        "array-mutation.config.ts",
        "spread-mutation.config.ts",
        "spread-absent-log.config.ts",
    ] {
        let err = load(file).err().expect(file);
        assert!(err.is::<UnresolvedProjects>(), "{file}: {err}");
    }
}
