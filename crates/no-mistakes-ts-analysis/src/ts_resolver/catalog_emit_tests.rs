use super::*;

fn fixture_root(rel: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/emitted-test-sources")
            .join(rel),
    )
}

#[test]
fn emitted_output_maps_root_dir_and_out_dir_including_extends_and_extensions() {
    let root = fixture_root("built-and-dist");
    let visible = [
        "tsconfig.base.json",
        "packages/base-ext/tsconfig.json",
        "packages/base-ext/src/helper.ts",
        "packages/base-ext/src/entry.ts",
        "packages/base-ext/src/mod.mts",
        "packages/base-ext/src/mod.cts",
        "packages/base-ext/src/view.tsx",
        "packages/base-ext/src/types.d.ts",
        "packages/base-ext/outside.ts",
    ]
    .into_iter()
    .map(|rel| root.join(rel))
    .collect::<Vec<_>>();
    let catalog = TsConfigCatalog::from_visible_covering(&root, &[root.join("packages/base-ext")], &visible);
    assert!(catalog.has_emit_layouts());
    assert_eq!(
        catalog.emitted_output_for(&root.join("packages/base-ext/src/entry.ts")),
        Some(root.join("packages/base-ext/dist/entry.js"))
    );
    assert_eq!(
        catalog.emitted_output_for(&root.join("packages/base-ext/src/mod.mts")),
        Some(root.join("packages/base-ext/dist/mod.mjs"))
    );
    assert_eq!(
        catalog.emitted_output_for(&root.join("packages/base-ext/src/mod.cts")),
        Some(root.join("packages/base-ext/dist/mod.cjs"))
    );
    assert_eq!(
        catalog.emitted_output_for(&root.join("packages/base-ext/src/view.tsx")),
        Some(root.join("packages/base-ext/dist/view.js"))
    );
    assert_eq!(
        catalog.emitted_output_for(&root.join("packages/base-ext/src/types.d.ts")),
        None
    );
    assert_eq!(
        catalog.emitted_output_for(&root.join("packages/base-ext/outside.ts")),
        None
    );
}

#[test]
fn emitted_output_handles_outdir_dot_and_jsx_preserve_and_negative_controls() {
    let outdir_dot = fixture_root("catalog-layouts/outdir-dot");
    let visible = [outdir_dot.join("tsconfig.json"), outdir_dot.join("src/tone.ts")];
    let catalog = TsConfigCatalog::from_visible_covering(&outdir_dot, std::slice::from_ref(&outdir_dot), &visible);
    assert!(catalog.has_emit_layouts());
    assert_eq!(
        catalog.emitted_output_for(&outdir_dot.join("src/tone.ts")),
        Some(outdir_dot.join("tone.js"))
    );
    assert_eq!(
        catalog.emitted_output_for(&outdir_dot.join("tone.js")),
        None
    );

    let jsx_preserve = fixture_root("catalog-layouts/jsx-preserve");
    let visible = [jsx_preserve.join("tsconfig.json"), jsx_preserve.join("src/view.tsx")];
    let catalog = TsConfigCatalog::from_visible_covering(&jsx_preserve, std::slice::from_ref(&jsx_preserve), &visible);
    assert_eq!(
        catalog.emitted_output_for(&jsx_preserve.join("src/view.tsx")),
        Some(jsx_preserve.join("dist/view.jsx"))
    );

    for (case, file) in [
        ("catalog-layouts/only-outdir", "src/a.ts"),
        ("catalog-layouts/only-rootdir", "src/a.ts"),
        ("catalog-layouts/no-emit", "src/a.ts"),
        ("catalog-layouts/declaration-only", "src/a.ts"),
    ] {
        let dir = fixture_root(case);
        let visible = [dir.join("tsconfig.json"), dir.join(file)];
        let catalog = TsConfigCatalog::from_visible_covering(&dir, std::slice::from_ref(&dir), &visible);
        assert!(!catalog.has_emit_layouts(), "{case} should not have emit layout");
        assert_eq!(catalog.emitted_output_for(&dir.join(file)), None, "{case}");
    }
}
