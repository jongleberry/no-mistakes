use super::*;

fn check_declaration_fallback(
    importer: &str,
    config: &str,
    specifiers: &[&str],
    conditions: &[&str],
) {
    use crate::ts_resolver::CatalogBuilder;
    use no_mistakes_invocation::RepoPath;
    let root = crate::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/codebase-analysis/declared-box/fixture",
    ));
    let importer = RepoPath::resolve_os_path(&root, importer);
    let target = RepoPath::resolve_os_path(&root, "missing.d.ts");
    let owner = RepoPath::resolve_os_path(&root, config);
    let paths = [
        importer.clone(),
        target.clone(),
        RepoPath::resolve_os_path(&owner, "tsconfig.json"),
        RepoPath::resolve_os_path(&root, "package.json"),
    ];
    let files = visible(&paths);
    let workspace = IndexedWorkspaceMap::default();
    let catalog = CatalogBuilder::new(&root, &[owner], &paths, None, Some(&workspace)).build();
    let resolver = ScopedImportResolver::from_visible(&catalog, &files);
    assert_eq!(resolver.custom_conditions(&importer), conditions);
    for specifier in specifiers {
        let result =
            resolver.classify_import(specifier, &importer, &workspace, &files, ImportKind::Static);
        assert_eq!(
            result.resolver_path(),
            Some(target.as_path()),
            "{specifier}"
        );
    }
}

#[test]
fn review_workspace_declaration_static_import_falls_back_for_ts_specifiers() {
    check_declaration_fallback(
        "fallback.d.ts",
        "",
        &["./missing.ts", "@local/missing.ts"],
        &[],
    );
}

#[test]
fn review_workspace_custom_condition_declaration_alias_fallback() {
    check_declaration_fallback(
        "custom/alias.d.ts",
        "custom",
        &["@local/missing.ts"],
        &["browser"],
    );
}
