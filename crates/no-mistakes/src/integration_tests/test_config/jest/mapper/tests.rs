use super::*;
use crate::codebase::ts_resolver::{
    normalize_path, ScopedImportResolver, TsConfigCatalog, WorkspaceFallbackResolver,
};

#[test]
fn jest_mapper_preserves_the_load_for_mapped_and_unmatched_setup_imports() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/workspace-node-module-mode/fixture"),
    );
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    let workspace = crate::codebase::workspaces::load_indexed_from_files(&root, &files).unwrap();
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &files);
    let visible = files.into_iter().collect::<crate::fx::PathSet>();
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible);
    let resolver = WorkspaceFallbackResolver::new(&scoped, &workspace, &visible);
    let mapped = ModuleNameMapperResolver::new(
        &resolver,
        &[ModuleNameMapping {
            pattern: "^alias$".into(),
            replacements: vec!["reef".into()],
            require_from: None,
            resource_site: None,
        }],
    )
    .unwrap();
    let setup = root.join("setup.cts");
    for specifier in ["alias", "reef"] {
        for (kind, expected, other) in [
            (ImportKind::Dynamic, "esm.mjs", "common.cjs"),
            (ImportKind::Static, "common.cjs", "esm.mjs"),
        ] {
            let target = mapped.resolve_for_load(specifier, &setup, kind);
            assert_eq!(target, Some(root.join(expected)));
            let candidates = mapped.resolution_candidates_for_load(specifier, &setup, kind);
            assert!(candidates.contains(&root.join(expected)), "{candidates:?}");
            assert!(!candidates.contains(&root.join(other)), "{candidates:?}");
        }
    }
}
