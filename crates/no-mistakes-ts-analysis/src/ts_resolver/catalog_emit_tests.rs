use super::*;

fn fixture_root(rel: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/emitted-test-sources")
            .join(rel),
    )
}

fn first_emitted(catalog: &TsConfigCatalog, source: PathBuf) -> Option<PathBuf> {
    catalog
        .emitted_outputs(std::slice::from_ref(&source))
        .into_iter()
        .map(|(_, out)| out)
        .next()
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
        first_emitted(&catalog, root.join("packages/base-ext/src/entry.ts")),
        Some(root.join("packages/base-ext/dist/entry.js"))
    );
    assert_eq!(
        first_emitted(&catalog, root.join("packages/base-ext/src/mod.mts")),
        Some(root.join("packages/base-ext/dist/mod.mjs"))
    );
    assert_eq!(
        first_emitted(&catalog, root.join("packages/base-ext/src/mod.cts")),
        Some(root.join("packages/base-ext/dist/mod.cjs"))
    );
    assert_eq!(
        first_emitted(&catalog, root.join("packages/base-ext/src/view.tsx")),
        Some(root.join("packages/base-ext/dist/view.js"))
    );
    assert_eq!(
        first_emitted(&catalog, root.join("packages/base-ext/src/types.d.ts")),
        None
    );
    assert_eq!(
        first_emitted(&catalog, root.join("packages/base-ext/outside.ts")),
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
        first_emitted(&catalog, outdir_dot.join("src/tone.ts")),
        Some(outdir_dot.join("tone.js"))
    );
    assert_eq!(first_emitted(&catalog, outdir_dot.join("tone.js")), None);

    let jsx_preserve = fixture_root("catalog-layouts/jsx-preserve");
    let visible = [jsx_preserve.join("tsconfig.json"), jsx_preserve.join("src/view.tsx")];
    let catalog = TsConfigCatalog::from_visible_covering(&jsx_preserve, std::slice::from_ref(&jsx_preserve), &visible);
    assert_eq!(
        first_emitted(&catalog, jsx_preserve.join("src/view.tsx")),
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
        assert_eq!(first_emitted(&catalog, dir.join(file)), None, "{case}");
    }
}

#[test]
fn rootdir_null_clears_inherited_rootdir_without_diagnostics() {
    let dir = fixture_root("catalog-layouts/rootdir-null");
    let visible = [
        dir.join("tsconfig.base.json"),
        dir.join("tsconfig.json"),
        dir.join("src/a.ts"),
    ];
    let catalog = TsConfigCatalog::from_visible_covering(&dir, std::slice::from_ref(&dir), &visible);
    assert!(
        catalog.request_diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        catalog.request_diagnostics()
    );
    assert!(!catalog.has_emit_layouts());
    assert_eq!(first_emitted(&catalog, dir.join("src/a.ts")), None);
    let child_cfg = catalog.config_for(&dir.join("src/a.ts"));
    assert_eq!(child_cfg.paths.len(), 1, "child paths should be preserved");
}

#[test]
fn dual_emit_configs_link_both_outputs_for_same_source() {
    let dir = fixture_root("dual-emit");
    let visible = [
        dir.join("tsconfig.json"),
        dir.join("tsconfig.esm.json"),
        dir.join("tsconfig.cjs.json"),
        dir.join("src/calc.ts"),
    ];
    let catalog = TsConfigCatalog::from_visible_covering(&dir, std::slice::from_ref(&dir), &visible);
    assert!(catalog.has_emit_layouts());
    let mut outputs: Vec<PathBuf> = catalog
        .emitted_outputs(&[dir.join("src/calc.ts")])
        .into_iter()
        .map(|(_, out)| out)
        .collect();
    outputs.sort();
    assert_eq!(
        outputs,
        vec![dir.join("dist/cjs/calc.js"), dir.join("dist/esm/calc.js")]
    );
}

#[test]
fn mistyped_emit_options_are_treated_as_unset_for_auto_and_forced_catalogs() {
    let dir = fixture_root("catalog-layouts/mistyped-emit-options");
    let tsconfig_path = dir.join("tsconfig.json");
    let src = dir.join("src/a.ts");
    let visible = [tsconfig_path.clone(), src.clone()];
    let auto = TsConfigCatalog::from_visible_covering(&dir, std::slice::from_ref(&dir), &visible);
    assert!(auto.request_diagnostics().is_empty(), "{:?}", auto.request_diagnostics());
    assert_eq!(auto.config_for(&src).paths.len(), 1);
    assert_eq!(first_emitted(&auto, src.clone()), Some(dir.join("dist/a.js")));

    let forced_cfg = load_tsconfig(&tsconfig_path).unwrap();
    let forced = TsConfigCatalog::forced(&dir, forced_cfg, Some(tsconfig_path));
    assert!(forced.request_diagnostics().is_empty(), "{:?}", forced.request_diagnostics());
    assert_eq!(first_emitted(&forced, src), Some(dir.join("dist/a.js")));
}

#[test]
fn rootdir_equal_to_outdir_links_ts_sources_and_skips_js_siblings() {
    let dir = fixture_root("catalog-layouts/rootdir-eq-outdir");
    let visible = [dir.join("tsconfig.json"), dir.join("src/calc.ts")];
    let catalog = TsConfigCatalog::from_visible_covering(&dir, std::slice::from_ref(&dir), &visible);
    assert!(catalog.has_emit_layouts());
    assert_eq!(first_emitted(&catalog, dir.join("src/calc.ts")), Some(dir.join("src/calc.js")));
    assert_eq!(first_emitted(&catalog, dir.join("src/calc.js")), None);
}

#[test]
fn forced_catalog_maps_sources_outside_the_config_directory() {
    let dir = fixture_root("forced-tsconfig-subdir");
    let tsconfig_path = dir.join("config/tsconfig.json");
    let source = dir.join("src/pure.ts");
    let forced_cfg = load_tsconfig(&tsconfig_path).unwrap();
    let forced = TsConfigCatalog::forced(&dir, forced_cfg, Some(tsconfig_path));
    assert_eq!(
        first_emitted(&forced, source),
        Some(dir.join("dist/pure.js"))
    );
}

#[test]
fn forced_catalog_reports_mistyped_outdir_instead_of_dropping_links_silently() {
    let dir = fixture_root("catalog-layouts/mistyped-outdir");
    let tsconfig_path = dir.join("tsconfig.json");
    let src = dir.join("src/a.ts");
    let forced_cfg = load_tsconfig(&tsconfig_path).unwrap();
    let forced = TsConfigCatalog::forced(&dir, forced_cfg, Some(tsconfig_path));
    assert_eq!(first_emitted(&forced, src), None);
    let diagnostics = forced.request_diagnostics();
    assert!(
        diagnostics.iter().any(|d| {
            d.kind == TsConfigDiagnosticKind::InvalidConfig
                && d.detail.contains("compilerOptions.outDir")
        }),
        "expected InvalidConfig diagnostic for compilerOptions.outDir, got: {diagnostics:?}"
    );
}
