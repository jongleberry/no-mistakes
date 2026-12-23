use super::*;
fn solution_fixture(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery")
            .join(name),
    )
}

fn solution_catalog(root: &PathBuf) -> TsConfigCatalog {
    let visible = vec![
        root.join("tsconfig.json"),
        root.join("vitest.config.mts"),
        root.join("src/root.ts"),
        root.join("web/tsconfig.json"),
        root.join("web/tsconfig.app.json"),
        root.join("web/tsconfig.node.json"),
        root.join("web/src/a.ts"),
        root.join("web/src/a.test.ts"),
    ];
    TsConfigCatalog::from_visible_covering(root, std::slice::from_ref(root), &visible)
}

#[test]
fn solution_fallback_prefers_a_primary_declaring_aliases() {
    let root = solution_fixture("solution-aliases-in-primary");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("web/tsconfig.json")),
        "the primary solution config declares the aliases, so it wins"
    );
}

#[test]
fn solution_fallback_uses_the_projection_every_referenced_sibling_shares() {
    let root = solution_fixture("solution-aliases-shared-siblings");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("web/tsconfig.app.json")),
        "both siblings share one alias projection; the first in catalog order wins"
    );
}

#[test]
fn solution_fallback_continues_to_an_ancestor_when_siblings_disagree() {
    let root = solution_fixture("solution-aliases-different-siblings");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("tsconfig.json")),
        "different aliases per sibling are ambiguous, so the ancestor config applies"
    );
}

#[test]
fn solution_fallback_continues_to_an_ancestor_without_directory_aliases() {
    let root = solution_fixture("solution-no-aliases-in-directory");
    let catalog = solution_catalog(&root);
    let importer = root.join("web/src/a.test.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("tsconfig.json")),
        "an empty shared projection keeps no aliases, so the ancestor config applies"
    );
}

#[test]
fn solution_covering_still_uses_the_covering_config() {
    let root = solution_fixture("solution-aliases-in-primary");
    let catalog = solution_catalog(&root);
    let importer = root.join("src/root.ts");

    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(root.join("tsconfig.json")),
        "a covered importer keeps its covering config"
    );
}
